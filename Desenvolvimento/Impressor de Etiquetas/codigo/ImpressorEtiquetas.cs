// Impressor de Etiquetas - Consult P&D
// App original para imprimir etiquetas em folhas A4/Carta (formatos padrao de mercado).
// Compila com o csc do .NET Framework 4.x que ja vem no Windows (ver build.bat). C# 5.

using System;
using System.Collections.Generic;
using System.Data;
using System.Drawing;
using System.Drawing.Drawing2D;
using System.Drawing.Printing;
using System.Globalization;
using System.IO;
using System.IO.Compression;
using System.Linq;
using System.Text;
using System.Text.RegularExpressions;
using System.Windows.Forms;
using System.Xml;

namespace ConsultEtiquetas
{
    // ---------------------------------------------------------------- Modelo de folha
    public class SheetModel
    {
        public string Name;
        public float PageW, PageH;   // mm
        public float Top, Left;      // margens ate a 1a etiqueta (mm)
        public float W, H;           // tamanho da etiqueta (mm)
        public float GapX, GapY;     // espaco entre etiquetas (mm)
        public int Cols, Rows;

        public int PerPage { get { return Cols * Rows; } }

        public SheetModel(string name, float pw, float ph, float top, float left, float w, float h,
                          float gx, float gy, int cols, int rows)
        {
            Name = name; PageW = pw; PageH = ph; Top = top; Left = left; W = w; H = h;
            GapX = gx; GapY = gy; Cols = cols; Rows = rows;
        }

        public RectangleF Slot(int index)
        {
            int r = index / Cols, c = index % Cols;
            return new RectangleF(Left + c * (W + GapX), Top + r * (H + GapY), W, H);
        }

        public override string ToString() { return Name; }

        public const string Custom = "Personalizado";

        // Medidas padrao publicas dos formatos A4 mais comuns. Confira com a pagina de teste.
        public static List<SheetModel> Presets()
        {
            return new List<SheetModel> {
                new SheetModel("CA4363 / A4363 - 38,1 x 99,0 mm (14 por folha)", 210, 297, 15.15f, 4.7f, 99.0f, 38.1f, 2.6f, 0f, 2, 7),
                new SheetModel("CA4360 / A4360 - 38,1 x 63,5 mm (21 por folha)", 210, 297, 15.15f, 7.25f, 63.5f, 38.1f, 2.5f, 0f, 3, 7),
                new SheetModel("CA4361 / A4361 - 46,6 x 63,5 mm (18 por folha)", 210, 297, 8.7f, 7.25f, 63.5f, 46.6f, 2.5f, 0f, 3, 6),
                new SheetModel("CA4362 / A4362 - 33,9 x 99,0 mm (16 por folha)", 210, 297, 12.9f, 4.7f, 99.0f, 33.9f, 2.6f, 0f, 2, 8),
                new SheetModel("CA4365 / A4365 - 67,7 x 99,0 mm (8 por folha)", 210, 297, 13.1f, 4.7f, 99.0f, 67.7f, 2.6f, 0f, 2, 4),
                new SheetModel("A4 inteira - 297 x 210 mm (1 por folha)", 210, 297, 0f, 0f, 210f, 297f, 0f, 0f, 1, 1),
            };
        }
    }

    // ---------------------------------------------------------------- Leitura de planilhas
    public static class TableReader
    {
        public static List<string> XlsxSheetNames(string path)
        {
            using (var zip = ZipFile.OpenRead(path))
                return XlsxSheets(zip).Select(s => s.Key).ToList();
        }

        // nome da aba -> caminho do xml dentro do zip
        static List<KeyValuePair<string, string>> XlsxSheets(ZipArchive zip)
        {
            var rels = new Dictionary<string, string>();
            var relDoc = LoadXml(zip, "xl/_rels/workbook.xml.rels");
            if (relDoc != null)
                foreach (XmlElement r in relDoc.GetElementsByTagName("Relationship"))
                {
                    string target = r.GetAttribute("Target");
                    if (target.StartsWith("/")) target = target.Substring(1);
                    else if (!target.StartsWith("xl/")) target = "xl/" + target;
                    rels[r.GetAttribute("Id")] = target;
                }
            var list = new List<KeyValuePair<string, string>>();
            var wb = LoadXml(zip, "xl/workbook.xml");
            if (wb == null) throw new Exception("Arquivo Excel invalido (workbook.xml nao encontrado).");
            const string relNs = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
            foreach (XmlElement s in wb.GetElementsByTagName("sheet"))
            {
                string id = s.GetAttribute("id", relNs);
                string target;
                if (rels.TryGetValue(id, out target))
                    list.Add(new KeyValuePair<string, string>(s.GetAttribute("name"), target));
            }
            return list;
        }

        static XmlDocument LoadXml(ZipArchive zip, string name)
        {
            var e = zip.GetEntry(name);
            if (e == null) return null;
            var doc = new XmlDocument();
            using (var st = e.Open()) doc.Load(st);
            return doc;
        }

        static int ColIndex(string cellRef)
        {
            int n = 0;
            foreach (char ch in cellRef)
            {
                if (ch >= 'A' && ch <= 'Z') n = n * 26 + (ch - 'A' + 1);
                else break;
            }
            return n - 1;
        }

        static string InnerText(XmlElement el, string tag)
        {
            var sb = new StringBuilder();
            foreach (XmlElement t in el.GetElementsByTagName(tag)) sb.Append(t.InnerText);
            return sb.ToString();
        }

        public static DataTable ReadXlsx(string path, string sheetName)
        {
            using (var zip = ZipFile.OpenRead(path))
            {
                var sheets = XlsxSheets(zip);
                var sheet = sheets.FirstOrDefault(s => s.Key == sheetName);
                if (sheet.Value == null) sheet = sheets.First();

                var shared = new List<string>();
                var ss = LoadXml(zip, "xl/sharedStrings.xml");
                if (ss != null)
                    foreach (XmlElement si in ss.GetElementsByTagName("si"))
                        shared.Add(InnerText(si, "t"));

                var doc = LoadXml(zip, sheet.Value);
                var rows = new List<string[]>();
                foreach (XmlElement row in doc.GetElementsByTagName("row"))
                {
                    var cells = new SortedDictionary<int, string>();
                    int next = 0;
                    foreach (XmlElement c in row.GetElementsByTagName("c"))
                    {
                        string r = c.GetAttribute("r");
                        int col = string.IsNullOrEmpty(r) ? next : ColIndex(r);
                        next = col + 1;
                        string t = c.GetAttribute("t");
                        string val;
                        if (t == "inlineStr") val = InnerText(c, "t");
                        else
                        {
                            var v = c.GetElementsByTagName("v");
                            val = v.Count > 0 ? v[0].InnerText : "";
                            if (t == "s" && val.Length > 0) val = shared[int.Parse(val, CultureInfo.InvariantCulture)];
                            else if (t == "b") val = val == "1" ? "VERDADEIRO" : "FALSO";
                            else if (t == "" || t == "n")
                            {
                                double d;
                                if (double.TryParse(val, NumberStyles.Float, CultureInfo.InvariantCulture, out d))
                                    val = d.ToString(CultureInfo.GetCultureInfo("pt-BR"));
                            }
                        }
                        cells[col] = val;
                    }
                    if (cells.Count == 0) continue;
                    var arr = new string[cells.Keys.Max() + 1];
                    foreach (var kv in cells) arr[kv.Key] = kv.Value;
                    rows.Add(arr);
                }
                return Build(rows);
            }
        }

        public static DataTable ReadCsv(string path)
        {
            byte[] bytes = File.ReadAllBytes(path);
            string text;
            try { text = new UTF8Encoding(false, true).GetString(bytes); }
            catch (DecoderFallbackException) { text = Encoding.GetEncoding(1252).GetString(bytes); }
            if (text.Length > 0 && text[0] == '﻿') text = text.Substring(1);

            string firstLine = text.Split('\n')[0];
            char sep = firstLine.Count(ch => ch == ';') >= firstLine.Count(ch => ch == ',') ? ';' : ',';
            if (firstLine.Count(ch => ch == '\t') > firstLine.Count(ch => ch == sep)) sep = '\t';

            var rows = new List<string[]>();
            var cur = new List<string>();
            var field = new StringBuilder();
            bool quoted = false;
            for (int i = 0; i < text.Length; i++)
            {
                char ch = text[i];
                if (quoted)
                {
                    if (ch == '"')
                    {
                        if (i + 1 < text.Length && text[i + 1] == '"') { field.Append('"'); i++; }
                        else quoted = false;
                    }
                    else field.Append(ch);
                }
                else if (ch == '"') quoted = true;
                else if (ch == sep) { cur.Add(field.ToString()); field.Clear(); }
                else if (ch == '\r') { }
                else if (ch == '\n') { cur.Add(field.ToString()); field.Clear(); rows.Add(cur.ToArray()); cur = new List<string>(); }
                else field.Append(ch);
            }
            if (field.Length > 0 || cur.Count > 0) { cur.Add(field.ToString()); rows.Add(cur.ToArray()); }
            return Build(rows);
        }

        // 1a linha = cabecalho
        static DataTable Build(List<string[]> rows)
        {
            rows = rows.Where(r => r.Any(v => !string.IsNullOrWhiteSpace(v))).ToList();
            var dt = new DataTable();
            dt.Columns.Add(MainForm.PrintCol, typeof(bool));
            if (rows.Count == 0) return dt;
            int ncols = rows.Max(r => r.Length);
            var header = rows[0];
            for (int i = 0; i < ncols; i++)
            {
                string name = i < header.Length && !string.IsNullOrWhiteSpace(header[i]) ? header[i].Trim() : "Coluna" + (i + 1);
                string unique = name; int k = 2;
                while (dt.Columns.Contains(unique)) unique = name + k++;
                dt.Columns.Add(unique, typeof(string));
            }
            foreach (var r in rows.Skip(1))
            {
                var dr = dt.NewRow();
                dr[0] = true;
                for (int i = 0; i < ncols; i++) dr[i + 1] = i < r.Length && r[i] != null ? r[i].Trim() : "";
                dt.Rows.Add(dr);
            }
            return dt;
        }
    }

    // ---------------------------------------------------------------- Configuracao salva
    public static class Config
    {
        static string FilePath
        {
            get
            {
                string dir = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.ApplicationData), "ConsultEtiquetas");
                Directory.CreateDirectory(dir);
                return Path.Combine(dir, "config.txt");
            }
        }

        public static Dictionary<string, string> Load()
        {
            var d = new Dictionary<string, string>();
            try
            {
                if (!File.Exists(FilePath)) return d;
                foreach (var line in File.ReadAllLines(FilePath, Encoding.UTF8))
                {
                    int i = line.IndexOf('=');
                    if (i > 0) d[line.Substring(0, i)] = line.Substring(i + 1).Replace("\\n", "\n").Replace("\\\\", "\\");
                }
            }
            catch { }
            return d;
        }

        public static void Save(Dictionary<string, string> d)
        {
            try
            {
                File.WriteAllLines(FilePath, d.Select(kv => kv.Key + "=" +
                    kv.Value.Replace("\\", "\\\\").Replace("\r", "").Replace("\n", "\\n")), Encoding.UTF8);
            }
            catch { }
        }
    }

    // ---------------------------------------------------------------- Janela principal
    public class MainForm : Form
    {
        public const string PrintCol = "Imprimir";
        const string DefaultTemplate = "{Empresa}\n{Rua}, {Número} {Complemento}\n{Bairro}\n{Cidade} - {UF}\nCEP {CEP}";

        readonly List<SheetModel> presets = SheetModel.Presets();
        ComboBox cmbModel, cmbPaper, cmbFields, cmbSheet, cmbAlign;
        NumericUpDown nW, nH, nTop, nLeft, nGapX, nGapY, nCols, nRows;
        NumericUpDown nCopies, nStart, nOffX, nOffY, nPad;
        RadioButton rbList, rbFixed;
        TextBox txtTemplate;
        Label lblFile, lblFont, lblPage, lblCount;
        CheckBox chkBorders, chkBoldFirst, chkVCenter;
        Button btnFont;
        DataGridView grid;
        Panel preview;
        DataTable table;
        DataView view;
        ComboBox cmbCat;
        TextBox txtSearch;
        string currentFile;
        Font baseFont = new Font("Arial", 11f);
        int previewPage;
        bool loading;

        // estado da impressao
        PrintDocument doc;
        int printPage;
        bool printTestGrid;

        public MainForm()
        {
            Text = "Consult Etiquetas";
            Width = 1280; Height = 860;
            MinimumSize = new Size(1000, 700);
            StartPosition = FormStartPosition.CenterScreen;
            Font = new Font("Segoe UI", 9f);
            BuildUi();
            LoadSettings();
            FormClosing += (s, e) => SaveSettings();
            RefreshAll();
        }

        // ---------- UI
        NumericUpDown Num(Control parent, string label, int x, int y, decimal min, decimal max, int decimals, int labelW)
        {
            var l = new Label { Text = label, Left = x, Top = y + 3, Width = labelW, AutoSize = false };
            var n = new NumericUpDown { Left = x + labelW, Top = y, Width = 70, Minimum = min, Maximum = max, DecimalPlaces = decimals, Increment = decimals > 0 ? 0.1m : 1m };
            n.ValueChanged += (s, e) => { if (!loading) RefreshAll(); };
            parent.Controls.Add(l); parent.Controls.Add(n);
            return n;
        }

        GroupBox Group(Control parent, string title, int y, int h)
        {
            var g = new GroupBox { Text = title, Left = 8, Top = y, Width = 352, Height = h };
            parent.Controls.Add(g);
            return g;
        }

        void BuildUi()
        {
            var left = new Panel { Dock = DockStyle.Left, Width = 380, AutoScroll = true, Padding = new Padding(0, 0, 0, 10) };

            // 1. Folha
            var g1 = Group(left, "1. Folha de etiquetas", 6, 210);
            cmbModel = new ComboBox { Left = 10, Top = 22, Width = 330, DropDownStyle = ComboBoxStyle.DropDownList };
            foreach (var p in presets) cmbModel.Items.Add(p);
            cmbModel.Items.Add(SheetModel.Custom);
            cmbModel.SelectedIndexChanged += (s, e) => OnModelChanged();
            g1.Controls.Add(cmbModel);
            nH = Num(g1, "Altura (mm)", 10, 54, 5, 300, 2, 95);
            nW = Num(g1, "Largura (mm)", 180, 54, 5, 300, 2, 90);
            nTop = Num(g1, "Margem sup.", 10, 84, 0, 100, 2, 95);
            nLeft = Num(g1, "Margem esq.", 180, 84, 0, 100, 2, 90);
            nGapY = Num(g1, "Espaço vert.", 10, 114, 0, 50, 2, 95);
            nGapX = Num(g1, "Espaço horiz.", 180, 114, 0, 50, 2, 90);
            nRows = Num(g1, "Linhas", 10, 144, 1, 40, 0, 95);
            nCols = Num(g1, "Colunas", 180, 144, 1, 20, 0, 90);
            g1.Controls.Add(new Label { Text = "Papel", Left = 10, Top = 177, Width = 95 });
            cmbPaper = new ComboBox { Left = 105, Top = 174, Width = 120, DropDownStyle = ComboBoxStyle.DropDownList };
            cmbPaper.Items.AddRange(new object[] { "A4 (210 x 297)", "Carta (216 x 279)" });
            cmbPaper.SelectedIndexChanged += (s, e) => { if (!loading) RefreshAll(); };
            g1.Controls.Add(cmbPaper);

            // 2. Dados
            var g2 = Group(left, "2. O que imprimir", 222, 160);
            rbList = new RadioButton { Text = "Lista de uma planilha (uma etiqueta por linha)", Left = 10, Top = 20, Width = 330, Checked = true };
            rbFixed = new RadioButton { Text = "Texto fixo (mesma etiqueta repetida)", Left = 10, Top = 42, Width = 330 };
            rbList.CheckedChanged += (s, e) => { if (!loading) RefreshAll(); };
            g2.Controls.Add(rbList); g2.Controls.Add(rbFixed);
            var btnImport = new Button { Text = "Importar arquivo...", Left = 10, Top = 68, Width = 160, Height = 28 };
            var btnPaste = new Button { Text = "Colar endereços...", Left = 176, Top = 68, Width = 164, Height = 28, Font = new Font("Segoe UI", 9f, FontStyle.Bold) };
            btnPaste.Click += (s, e) => PasteAddresses();
            g2.Controls.Add(btnPaste);
            btnImport.Click += (s, e) => ImportFile();
            g2.Controls.Add(btnImport);
            cmbSheet = new ComboBox { Left = 220, Top = 100, Width = 120, DropDownStyle = ComboBoxStyle.DropDownList, Visible = false };
            cmbSheet.SelectedIndexChanged += (s, e) => { if (!loading && currentFile != null) LoadTable(currentFile, (string)cmbSheet.SelectedItem); };
            g2.Controls.Add(cmbSheet);
            lblFile = new Label { Text = "Nenhuma lista carregada", Left = 10, Top = 104, Width = 205, ForeColor = Color.DimGray };
            g2.Controls.Add(lblFile);
            nCopies = Num(g2, "Cópias de cada", 10, 128, 1, 999, 0, 95);

            // 3. Texto
            var g3 = Group(left, "3. Texto da etiqueta", 388, 262);
            g3.Controls.Add(new Label { Text = "Use {Coluna} para puxar o valor da planilha. Linhas vazias somem.", Left = 10, Top = 18, Width = 335, Height = 30, ForeColor = Color.DimGray });
            txtTemplate = new TextBox { Left = 10, Top = 48, Width = 330, Height = 100, Multiline = true, ScrollBars = ScrollBars.Vertical, AcceptsReturn = true, Font = new Font("Consolas", 9.5f) };
            txtTemplate.TextChanged += (s, e) => { if (!loading) RefreshAll(); };
            g3.Controls.Add(txtTemplate);
            cmbFields = new ComboBox { Left = 10, Top = 154, Width = 200, DropDownStyle = ComboBoxStyle.DropDownList };
            g3.Controls.Add(cmbFields);
            var btnField = new Button { Text = "Inserir campo", Left = 218, Top = 153, Width = 122, Height = 25 };
            btnField.Click += (s, e) => InsertField();
            g3.Controls.Add(btnField);
            btnFont = new Button { Text = "Fonte...", Left = 10, Top = 185, Width = 80, Height = 25 };
            btnFont.Click += (s, e) => ChooseFont();
            g3.Controls.Add(btnFont);
            lblFont = new Label { Left = 96, Top = 190, Width = 140 };
            g3.Controls.Add(lblFont);
            cmbAlign = new ComboBox { Left = 240, Top = 186, Width = 100, DropDownStyle = ComboBoxStyle.DropDownList };
            cmbAlign.Items.AddRange(new object[] { "Esquerda", "Centro", "Direita" });
            cmbAlign.SelectedIndexChanged += (s, e) => { if (!loading) RefreshAll(); };
            g3.Controls.Add(cmbAlign);
            chkBoldFirst = new CheckBox { Text = "1ª linha em negrito", Left = 10, Top = 216, Width = 140 };
            chkVCenter = new CheckBox { Text = "Centralizar na altura", Left = 160, Top = 216, Width = 180 };
            chkBoldFirst.CheckedChanged += (s, e) => { if (!loading) RefreshAll(); };
            chkVCenter.CheckedChanged += (s, e) => { if (!loading) RefreshAll(); };
            g3.Controls.Add(chkBoldFirst); g3.Controls.Add(chkVCenter);
            nPad = Num(g3, "Margem interna", 10, 236, 0, 20, 1, 95);

            // 4. Impressao
            var g4 = Group(left, "4. Impressão", 656, 210);
            nStart = Num(g4, "Começar na etiq.", 10, 22, 1, 400, 0, 105);
            g4.Controls.Add(new Label { Text = "(pula as já usadas)", Left = 190, Top = 25, Width = 150, ForeColor = Color.DimGray });
            nOffX = Num(g4, "Ajuste horiz.", 10, 52, -30, 30, 2, 105);
            nOffY = Num(g4, "Ajuste vert.", 190, 52, -30, 30, 2, 80);
            g4.Controls.Add(new Label { Text = "Ajuste em mm: + empurra para direita / para baixo.", Left = 10, Top = 80, Width = 335, ForeColor = Color.DimGray });
            chkBorders = new CheckBox { Text = "Mostrar contorno das etiquetas na tela", Left = 10, Top = 100, Width = 330, Checked = true };
            chkBorders.CheckedChanged += (s, e) => preview.Invalidate();
            g4.Controls.Add(chkBorders);
            var btnTest = new Button { Text = "Imprimir página de teste (grade)", Left = 10, Top = 126, Width = 330, Height = 26 };
            btnTest.Click += (s, e) => Print(true, false);
            var btnPrev = new Button { Text = "Visualizar", Left = 10, Top = 158, Width = 120, Height = 32 };
            btnPrev.Click += (s, e) => Print(false, true);
            var btnPrint = new Button { Text = "Imprimir", Left = 140, Top = 158, Width = 200, Height = 32, Font = new Font("Segoe UI", 10f, FontStyle.Bold) };
            btnPrint.Click += (s, e) => Print(false, false);
            g4.Controls.Add(btnTest); g4.Controls.Add(btnPrev); g4.Controls.Add(btnPrint);

            // Direita: previa + grade
            var split = new SplitContainer { Dock = DockStyle.Fill, Orientation = Orientation.Horizontal };
            var bar = new Panel { Dock = DockStyle.Top, Height = 34 };
            var bPrev = new Button { Text = "<", Left = 8, Top = 4, Width = 32, Height = 26 };
            var bNext = new Button { Text = ">", Left = 44, Top = 4, Width = 32, Height = 26 };
            bPrev.Click += (s, e) => { if (previewPage > 0) { previewPage--; RefreshAll(); } };
            bNext.Click += (s, e) => { if (previewPage < PageCount() - 1) { previewPage++; RefreshAll(); } };
            lblPage = new Label { Left = 84, Top = 9, Width = 160 };
            lblCount = new Label { Left = 250, Top = 9, Width = 500, ForeColor = Color.DimGray };
            bar.Controls.Add(bPrev); bar.Controls.Add(bNext); bar.Controls.Add(lblPage); bar.Controls.Add(lblCount);
            preview = new DoubleBufferedPanel { Dock = DockStyle.Fill, BackColor = Color.FromArgb(225, 228, 232) };
            preview.Paint += PaintPreview;
            preview.Resize += (s, e) => preview.Invalidate();
            preview.MouseClick += PreviewClick;
            split.Panel1.Controls.Add(preview);
            split.Panel1.Controls.Add(bar);

            var gridBar = new Panel { Dock = DockStyle.Top, Height = 32 };
            var bAll = new Button { Text = "Marcar todas", Left = 8, Top = 3, Width = 110, Height = 26 };
            var bNone = new Button { Text = "Desmarcar todas", Left = 122, Top = 3, Width = 120, Height = 26 };
            bAll.Click += (s, e) => SetAllChecked(true);
            bNone.Click += (s, e) => SetAllChecked(false);
            gridBar.Controls.Add(bAll); gridBar.Controls.Add(bNone);
            gridBar.Controls.Add(new Label { Text = "Categoria:", Left = 254, Top = 8, Width = 64 });
            cmbCat = new ComboBox { Left = 318, Top = 4, Width = 230, DropDownStyle = ComboBoxStyle.DropDownList };
            cmbCat.SelectedIndexChanged += (s, e) => ApplyFilter();
            gridBar.Controls.Add(cmbCat);
            gridBar.Controls.Add(new Label { Text = "Buscar:", Left = 558, Top = 8, Width = 50 });
            txtSearch = new TextBox { Left = 608, Top = 5, Width = 180 };
            txtSearch.TextChanged += (s, e) => ApplyFilter();
            gridBar.Controls.Add(txtSearch);
            gridBar.Controls.Add(new Label { Text = "Só imprime as linhas marcadas e visíveis no filtro.", Left = 798, Top = 8, Width = 360, ForeColor = Color.DimGray });
            grid = new DataGridView { Dock = DockStyle.Fill, AllowUserToAddRows = false, AllowUserToDeleteRows = true, RowHeadersWidth = 30, AutoSizeColumnsMode = DataGridViewAutoSizeColumnsMode.AllCells, BackgroundColor = Color.White };
            grid.CurrentCellDirtyStateChanged += (s, e) => { if (grid.IsCurrentCellDirty) grid.CommitEdit(DataGridViewDataErrorContexts.Commit); };
            grid.CellValueChanged += (s, e) => RefreshAll();
            grid.UserDeletedRow += (s, e) => RefreshAll();
            split.Panel2.Controls.Add(grid);
            split.Panel2.Controls.Add(gridBar);

            Controls.Add(split);
            Controls.Add(left);
            Shown += (s, e) => { split.SplitterDistance = (int)(split.Height * 0.62); };
        }

        class DoubleBufferedPanel : Panel
        {
            public DoubleBufferedPanel() { DoubleBuffered = true; ResizeRedraw = true; }
        }

        // ---------- Modelo
        SheetModel CurrentModel()
        {
            bool carta = cmbPaper.SelectedIndex == 1;
            return new SheetModel(SheetModel.Custom, carta ? 215.9f : 210f, carta ? 279.4f : 297f,
                (float)nTop.Value, (float)nLeft.Value, (float)nW.Value, (float)nH.Value,
                (float)nGapX.Value, (float)nGapY.Value, (int)nCols.Value, (int)nRows.Value);
        }

        void OnModelChanged()
        {
            var m = cmbModel.SelectedItem as SheetModel;
            bool custom = m == null;
            foreach (var n in new[] { nW, nH, nTop, nLeft, nGapX, nGapY, nCols, nRows }) n.Enabled = custom;
            cmbPaper.Enabled = custom;
            if (m != null)
            {
                bool old = loading; loading = true;
                nW.Value = (decimal)m.W; nH.Value = (decimal)m.H; nTop.Value = (decimal)m.Top; nLeft.Value = (decimal)m.Left;
                nGapX.Value = (decimal)m.GapX; nGapY.Value = (decimal)m.GapY; nCols.Value = m.Cols; nRows.Value = m.Rows;
                cmbPaper.SelectedIndex = m.PageH > 290 ? 0 : 1;
                loading = old;
            }
            if (!loading) RefreshAll();
        }

        // ---------- Dados
        void ImportFile()
        {
            using (var dlg = new OpenFileDialog { Filter = "Listas (*.xlsx;*.csv;*.txt;*.md)|*.xlsx;*.csv;*.txt;*.md|Todos os arquivos|*.*", Title = "Escolha a lista de endereços (Excel, CSV ou texto)" })
            {
                if (dlg.ShowDialog(this) != DialogResult.OK) return;
                OpenTableFile(dlg.FileName, null);
            }
        }

        void OpenTableFile(string path, string sheet)
        {
            try
            {
                loading = true;
                cmbSheet.Items.Clear();
                cmbSheet.Visible = false;
                if (path.EndsWith(".xlsx", StringComparison.OrdinalIgnoreCase))
                {
                    var names = TableReader.XlsxSheetNames(path);
                    foreach (var n in names) cmbSheet.Items.Add(n);
                    cmbSheet.Visible = names.Count > 1;
                    if (sheet == null || !names.Contains(sheet)) sheet = names.FirstOrDefault();
                    cmbSheet.SelectedItem = sheet;
                }
                loading = false;
                LoadTable(path, sheet);
            }
            catch (Exception ex)
            {
                loading = false;
                MessageBox.Show(this, "Não consegui abrir o arquivo:\n" + ex.Message + "\n\nSe a planilha estiver aberta no Excel, feche e tente de novo. Arquivos .xls antigos: salve como .xlsx ou .csv.",
                    "Importar", MessageBoxButtons.OK, MessageBoxIcon.Warning);
            }
        }

        void LoadTable(string path, string sheet)
        {
            try
            {
                DataTable t;
                string ext = Path.GetExtension(path).ToLowerInvariant();
                if (ext == ".xlsx") t = TableReader.ReadXlsx(path, sheet);
                else if (ext == ".md" || (ext == ".txt" && !LooksDelimited(path)))
                {
                    int ign;
                    var recs = AddressParser.Parse(File.ReadAllText(path, Encoding.UTF8), out ign);
                    t = AddressParser.ToTable(recs);
                }
                else t = TableReader.ReadCsv(path);
                currentFile = path;
                SetTable(t, Path.GetFileName(path));
            }
            catch (Exception ex)
            {
                MessageBox.Show(this, "Não consegui ler a planilha:\n" + ex.Message, "Importar", MessageBoxButtons.OK, MessageBoxIcon.Warning);
            }
        }

        static bool LooksDelimited(string path)
        {
            string first = File.ReadLines(path).FirstOrDefault() ?? "";
            return first.Contains(";") || first.Contains("\t");
        }

        void SetTable(DataTable t, string source)
        {
            table = t;
            view = new DataView(table);
            loading = true;
            txtSearch.Text = "";
            cmbCat.Items.Clear();
            cmbCat.Items.Add("(todas)");
            if (table.Columns.Contains("Categoria"))
                foreach (var c in table.AsEnumerable().Select(r => Convert.ToString(r["Categoria"])).Where(c => c.Length > 0).Distinct())
                    cmbCat.Items.Add(c);
            cmbCat.SelectedIndex = 0;
            cmbCat.Enabled = cmbCat.Items.Count > 1;
            loading = false;
            grid.DataSource = view;
            if (grid.Columns.Contains(PrintCol)) grid.Columns[PrintCol].Width = 60;
            cmbFields.Items.Clear();
            foreach (DataColumn c in table.Columns) if (c.ColumnName != PrintCol) cmbFields.Items.Add(c.ColumnName);
            if (cmbFields.Items.Count > 0) cmbFields.SelectedIndex = 0;
            lblFile.Text = source + " - " + table.Rows.Count + " linhas";
            rbList.Checked = true;
            previewPage = 0;
            CheckTemplateFields();
            RefreshAll();
        }

        // Se o texto usa campos que a lista nao tem, oferece o texto padrao de endereco.
        void CheckTemplateFields()
        {
            if (table == null) return;
            var missing = FieldRx.Matches(txtTemplate.Text).Cast<Match>().Select(m => m.Groups[1].Value.Trim())
                .Where(f => !table.Columns.Cast<DataColumn>().Any(c => string.Equals(c.ColumnName, f, StringComparison.OrdinalIgnoreCase))).Distinct().ToList();
            if (missing.Count == 0) return;
            bool hasDefault = FieldRx.Matches(DefaultTemplate).Cast<Match>().All(m => table.Columns.Contains(m.Groups[1].Value));
            if (hasDefault && MessageBox.Show(this, "O texto da etiqueta usa campos que esta lista não tem: {" + string.Join("}, {", missing) +
                "}.\n\nUsar o texto padrão de endereço (Empresa, Rua, Número, Bairro, Cidade/UF, CEP)?", "Texto da etiqueta",
                MessageBoxButtons.YesNo, MessageBoxIcon.Question) == DialogResult.Yes)
                txtTemplate.Text = DefaultTemplate.Replace("\n", "\r\n");
        }

        static string EscapeFilter(string s) { return s.Replace("'", "''").Replace("[", "[[]").Replace("*", "[*]").Replace("%", "[%]"); }

        void ApplyFilter()
        {
            if (loading || view == null) return;
            var parts = new List<string>();
            if (cmbCat.SelectedIndex > 0 && table.Columns.Contains("Categoria"))
                parts.Add("[Categoria] = '" + ((string)cmbCat.SelectedItem).Replace("'", "''") + "'");
            string q = txtSearch.Text.Trim();
            if (q.Length > 0)
            {
                var ors = table.Columns.Cast<DataColumn>().Where(c => c.DataType == typeof(string))
                    .Select(c => "[" + c.ColumnName.Replace("]", "\\]") + "] LIKE '%" + EscapeFilter(q) + "%'");
                parts.Add("(" + string.Join(" OR ", ors) + ")");
            }
            try { view.RowFilter = string.Join(" AND ", parts); } catch { view.RowFilter = ""; }
            previewPage = 0;
            RefreshAll();
        }

        void PasteAddresses()
        {
            using (var f = new PasteForm(table != null && table.Columns.Contains("Endereço original")))
            {
                if (f.ShowDialog(this) != DialogResult.OK || f.Result == null) return;
                DataTable t = f.Result;
                if (f.Append && table != null && table.Columns.Contains("Endereço original"))
                {
                    var merged = table.Copy();
                    foreach (DataRow r in t.Rows) merged.ImportRow(r);
                    t = merged;
                }
                currentFile = null;
                SetTable(t, "Endereços colados");
            }
        }

        void SetAllChecked(bool v)
        {
            if (view == null) return;
            foreach (DataRowView r in view) r[PrintCol] = v;
            RefreshAll();
        }

        void InsertField()
        {
            if (cmbFields.SelectedItem == null) return;
            string tag = "{" + cmbFields.SelectedItem + "}";
            int pos = txtTemplate.SelectionStart;
            txtTemplate.Text = txtTemplate.Text.Insert(pos, tag);
            txtTemplate.SelectionStart = pos + tag.Length;
            txtTemplate.Focus();
        }

        void ChooseFont()
        {
            using (var dlg = new FontDialog { Font = baseFont, ShowEffects = false })
            {
                if (dlg.ShowDialog(this) != DialogResult.OK) return;
                baseFont = dlg.Font;
                RefreshAll();
            }
        }

        static readonly Regex FieldRx = new Regex(@"\{([^{}]+)\}");

        // Monta o texto de uma etiqueta: troca {Campos}, limpa espacos e remove linhas vazias.
        static string Fill(string template, DataRow row)
        {
            string text = template.Replace("\r", "");
            if (row != null)
            {
                // linha cujos campos estao todos vazios some inteira (ex.: "CEP {CEP}" sem CEP)
                var kept = new List<string>();
                foreach (var line in text.Split('\n'))
                {
                    var ms = FieldRx.Matches(line);
                    bool anyValue = ms.Count == 0;
                    foreach (Match fm in ms)
                    {
                        string k = fm.Groups[1].Value.Trim();
                        bool known = false;
                        foreach (DataColumn c in row.Table.Columns)
                            if (string.Equals(c.ColumnName, k, StringComparison.OrdinalIgnoreCase))
                            {
                                known = true;
                                if (Convert.ToString(row[c]).Trim().Length > 0) anyValue = true;
                            }
                        if (!known) anyValue = true;
                    }
                    if (anyValue) kept.Add(line);
                }
                text = string.Join("\n", kept);
            }
            if (row != null)
                text = FieldRx.Replace(text, m =>
                {
                    string key = m.Groups[1].Value.Trim();
                    foreach (DataColumn c in row.Table.Columns)
                        if (string.Equals(c.ColumnName, key, StringComparison.OrdinalIgnoreCase))
                            return Convert.ToString(row[c]).Trim();
                    return m.Value;
                });
            var lines = new List<string>();
            foreach (var raw in text.Split('\n'))
            {
                string l = Regex.Replace(raw, @"[ \t]+", " ").Trim();
                l = Regex.Replace(l, @"\s+,", ",");
                l = l.Trim(' ', ',', '-', '/', '|');
                if (l.Length > 0) lines.Add(l);
            }
            return string.Join("\n", lines);
        }

        List<string> LabelTexts()
        {
            var list = new List<string>();
            int copies = (int)nCopies.Value;
            if (rbFixed.Checked || table == null)
            {
                if (rbFixed.Checked)
                {
                    string t = Fill(txtTemplate.Text, null);
                    for (int i = 0; i < copies; i++) list.Add(t);
                }
                return list;
            }
            foreach (DataRowView rv in view)
            {
                DataRow r = rv.Row;
                if (r.RowState == DataRowState.Deleted) continue;
                if (!(r[PrintCol] is bool) || !(bool)r[PrintCol]) continue;
                string t = Fill(txtTemplate.Text, r);
                for (int i = 0; i < copies; i++) list.Add(t);
            }
            return list;
        }

        int PageCount()
        {
            var m = CurrentModel();
            int total = (int)nStart.Value - 1 + LabelTexts().Count;
            return Math.Max(1, (total + m.PerPage - 1) / m.PerPage);
        }

        void RefreshAll()
        {
            if (loading) return;
            var m = CurrentModel();
            if (nStart.Value > m.PerPage) { loading = true; nStart.Value = m.PerPage; loading = false; }
            nStart.Maximum = m.PerPage;
            int pages = PageCount();
            if (previewPage >= pages) previewPage = pages - 1;
            int n = LabelTexts().Count;
            lblPage.Text = "Página " + (previewPage + 1) + " de " + pages;
            lblCount.Text = n + " etiqueta(s), " + m.PerPage + " por folha, " + pages + " folha(s)";
            lblFont.Text = baseFont.Name + " " + baseFont.SizeInPoints.ToString("0.#") + " pt";
            preview.Invalidate();
        }

        // ---------- Desenho (unidade de mundo = mm)
        static Font MmFont(FontFamily fam, float pt, FontStyle st)
        {
            return new Font(fam, pt * 25.4f / 72f, st, GraphicsUnit.World);
        }

        void DrawLabelText(Graphics g, RectangleF slot, string text)
        {
            if (string.IsNullOrEmpty(text)) return;
            float pad = (float)nPad.Value;
            var box = new RectangleF(slot.X + pad, slot.Y + pad, Math.Max(1, slot.Width - 2 * pad), Math.Max(1, slot.Height - 2 * pad));
            string[] lines = text.Split('\n');
            var sf = new StringFormat(StringFormat.GenericTypographic);
            sf.Alignment = cmbAlign.SelectedIndex == 1 ? StringAlignment.Center : cmbAlign.SelectedIndex == 2 ? StringAlignment.Far : StringAlignment.Near;
            sf.FormatFlags |= StringFormatFlags.MeasureTrailingSpaces;
            sf.Trimming = StringTrimming.Word;

            // reduz a fonte ate caber
            float pt = baseFont.SizeInPoints;
            Font reg = null, bold = null;
            float[] heights = new float[lines.Length];
            while (true)
            {
                if (reg != null) { reg.Dispose(); bold.Dispose(); }
                reg = MmFont(baseFont.FontFamily, pt, baseFont.Style);
                bold = MmFont(baseFont.FontFamily, pt, baseFont.Style | FontStyle.Bold);
                float total = 0;
                for (int i = 0; i < lines.Length; i++)
                {
                    var f = i == 0 && chkBoldFirst.Checked ? bold : reg;
                    var sz = g.MeasureString(lines[i], f, new SizeF(box.Width, 10000f), sf);
                    heights[i] = Math.Max(sz.Height, f.GetHeight(g));
                    total += heights[i];
                }
                if (total <= box.Height || pt <= 5f)
                {
                    float y = chkVCenter.Checked ? box.Y + Math.Max(0, (box.Height - total) / 2) : box.Y;
                    var oldClip = g.Clip;
                    g.SetClip(slot, CombineMode.Intersect);
                    for (int i = 0; i < lines.Length; i++)
                    {
                        var f = i == 0 && chkBoldFirst.Checked ? bold : reg;
                        g.DrawString(lines[i], f, Brushes.Black, new RectangleF(box.X, y, box.Width, heights[i] + 0.5f), sf);
                        y += heights[i];
                    }
                    g.Clip = oldClip;
                    break;
                }
                pt -= 0.5f;
            }
            reg.Dispose(); bold.Dispose();
        }

        // Desenha uma pagina. preview=true desenha fundo de papel e etiquetas puladas.
        void RenderPage(Graphics g, int page, bool screen, bool testGrid)
        {
            var m = CurrentModel();
            var texts = LabelTexts();
            int skip = (int)nStart.Value - 1;
            g.SmoothingMode = SmoothingMode.AntiAlias;
            g.TextRenderingHint = System.Drawing.Text.TextRenderingHint.AntiAliasGridFit;

            if (screen) g.FillRectangle(Brushes.White, 0, 0, m.PageW, m.PageH);

            var state = g.Save();
            g.TranslateTransform((float)nOffX.Value, (float)nOffY.Value);
            using (var pen = new Pen(Color.FromArgb(150, 160, 175), screen ? 0.3f : 0.2f))
            using (var skipBrush = new HatchBrush(HatchStyle.BackwardDiagonal, Color.FromArgb(205, 205, 205), Color.White))
            using (var numFont = MmFont(FontFamily.GenericSansSerif, 7f, FontStyle.Regular))
            using (var thin = new Pen(Color.Black, 0.2f))
            {
                for (int i = 0; i < m.PerPage; i++)
                {
                    var slot = m.Slot(i);
                    int global = page * m.PerPage + i;
                    int idx = global - skip;
                    if (testGrid)
                    {
                        g.DrawRectangle(thin, slot.X, slot.Y, slot.Width, slot.Height);
                        g.DrawLine(thin, slot.X + slot.Width / 2 - 3, slot.Y + slot.Height / 2, slot.X + slot.Width / 2 + 3, slot.Y + slot.Height / 2);
                        g.DrawLine(thin, slot.X + slot.Width / 2, slot.Y + slot.Height / 2 - 3, slot.X + slot.Width / 2, slot.Y + slot.Height / 2 + 3);
                        g.DrawString((i + 1).ToString(), numFont, Brushes.Black, slot.X + 1.5f, slot.Y + 1.5f);
                        continue;
                    }
                    if (screen)
                    {
                        if (global < skip) g.FillRectangle(skipBrush, slot.X, slot.Y, slot.Width, slot.Height);
                        if (chkBorders.Checked) DrawRounded(g, pen, slot, 2.5f);
                    }
                    if (idx >= 0 && idx < texts.Count) DrawLabelText(g, slot, texts[idx]);
                }
            }
            g.Restore(state);
        }

        static void DrawRounded(Graphics g, Pen pen, RectangleF r, float rad)
        {
            using (var p = new GraphicsPath())
            {
                float d = rad * 2;
                p.AddArc(r.X, r.Y, d, d, 180, 90);
                p.AddArc(r.Right - d, r.Y, d, d, 270, 90);
                p.AddArc(r.Right - d, r.Bottom - d, d, d, 0, 90);
                p.AddArc(r.X, r.Bottom - d, d, d, 90, 90);
                p.CloseFigure();
                g.DrawPath(pen, p);
            }
        }

        float previewScale; PointF previewOrigin;

        void PaintPreview(object sender, PaintEventArgs e)
        {
            var m = CurrentModel();
            float margin = 16;
            float sc = Math.Min((preview.Width - 2 * margin) / m.PageW, (preview.Height - 2 * margin) / m.PageH);
            if (sc <= 0) return;
            float ox = (preview.Width - m.PageW * sc) / 2, oy = (preview.Height - m.PageH * sc) / 2;
            previewScale = sc; previewOrigin = new PointF(ox, oy);
            var g = e.Graphics;
            using (var sh = new SolidBrush(Color.FromArgb(60, 0, 0, 0)))
                g.FillRectangle(sh, ox + 3, oy + 3, m.PageW * sc, m.PageH * sc);
            g.TranslateTransform(ox, oy);
            g.ScaleTransform(sc, sc);
            RenderPage(g, previewPage, true, false);
        }

        void PreviewClick(object sender, MouseEventArgs e)
        {
            if (previewScale <= 0 || previewPage != 0) return;
            var m = CurrentModel();
            float x = (e.X - previewOrigin.X) / previewScale - (float)nOffX.Value;
            float y = (e.Y - previewOrigin.Y) / previewScale - (float)nOffY.Value;
            for (int i = 0; i < m.PerPage; i++)
                if (m.Slot(i).Contains(x, y)) { nStart.Value = i + 1; return; }
        }

        // ---------- Impressao
        void Print(bool testGrid, bool previewOnly)
        {
            if (!testGrid && LabelTexts().Count == 0)
            {
                MessageBox.Show(this, rbList.Checked ? "Importe uma planilha (ou marque alguma linha) primeiro." : "Escreva o texto da etiqueta primeiro.",
                    "Nada para imprimir", MessageBoxButtons.OK, MessageBoxIcon.Information);
                return;
            }
            var m = CurrentModel();
            doc = new PrintDocument { DocumentName = testGrid ? "Etiquetas - teste" : "Etiquetas", OriginAtMargins = false };
            doc.PrintPage += OnPrintPage;
            doc.BeginPrint += (s, e) => { printPage = 0; };
            printTestGrid = testGrid;

            if (previewOnly)
            {
                SetPaper(doc, m);
                using (var dlg = new PrintPreviewDialog { Document = doc, Width = 900, Height = 1000, UseAntiAlias = true })
                    dlg.ShowDialog(this);
                return;
            }
            using (var pd = new PrintDialog { Document = doc, UseEXDialog = true, AllowSomePages = false })
            {
                if (pd.ShowDialog(this) != DialogResult.OK) return;
                SetPaper(doc, m);
                try { doc.Print(); }
                catch (Exception ex) { MessageBox.Show(this, "Erro ao imprimir:\n" + ex.Message, "Imprimir", MessageBoxButtons.OK, MessageBoxIcon.Error); }
            }
        }

        static void SetPaper(PrintDocument d, SheetModel m)
        {
            var want = m.PageH > 290 ? PaperKind.A4 : PaperKind.Letter;
            PaperSize found = null;
            try
            {
                foreach (PaperSize ps in d.PrinterSettings.PaperSizes)
                    if (ps.Kind == want) { found = ps; break; }
            }
            catch { }
            if (found == null)
                found = new PaperSize(want == PaperKind.A4 ? "A4" : "Carta", (int)Math.Round(m.PageW / 25.4 * 100), (int)Math.Round(m.PageH / 25.4 * 100));
            d.DefaultPageSettings.PaperSize = found;
            d.DefaultPageSettings.Landscape = false;
            d.DefaultPageSettings.Margins = new Margins(0, 0, 0, 0);
        }

        void OnPrintPage(object sender, PrintPageEventArgs e)
        {
            var g = e.Graphics;
            g.PageUnit = GraphicsUnit.Millimeter;
            bool isPreview = doc.PrintController != null && doc.PrintController.IsPreview;
            if (!isPreview)
            {
                // a origem da impressora fica na area imprimivel; compensa para medir da borda do papel
                g.TranslateTransform(-e.PageSettings.HardMarginX * 0.254f, -e.PageSettings.HardMarginY * 0.254f);
            }
            RenderPage(g, printPage, false, printTestGrid);
            printPage++;
            e.HasMorePages = !printTestGrid && printPage < PageCount();
        }

        // ---------- Configuracao
        void LoadSettings()
        {
            loading = true;
            var c = Config.Load();
            string v;
            int modelIdx = 0;
            if (c.TryGetValue("model", out v)) int.TryParse(v, out modelIdx);
            if (modelIdx < 0 || modelIdx >= cmbModel.Items.Count) modelIdx = 0;
            cmbPaper.SelectedIndex = 0;
            cmbModel.SelectedIndex = modelIdx;
            loading = true;
            OnModelChanged();
            loading = true;
            Func<string, decimal, decimal> num = (k, def) =>
            {
                string s; decimal d;
                return c.TryGetValue(k, out s) && decimal.TryParse(s, NumberStyles.Number, CultureInfo.InvariantCulture, out d) ? d : def;
            };
            if (cmbModel.SelectedItem as SheetModel == null)
            {
                SetNum(nW, num("w", 99m)); SetNum(nH, num("h", 38.1m)); SetNum(nTop, num("top", 15.15m)); SetNum(nLeft, num("left", 4.7m));
                SetNum(nGapX, num("gapx", 2.6m)); SetNum(nGapY, num("gapy", 0m)); SetNum(nCols, num("cols", 2m)); SetNum(nRows, num("rows", 7m));
                cmbPaper.SelectedIndex = num("paper", 0m) == 1m ? 1 : 0;
            }
            SetNum(nOffX, num("offx", 0m)); SetNum(nOffY, num("offy", 0m)); SetNum(nPad, num("pad", 3m)); SetNum(nCopies, num("copies", 1m));
            txtTemplate.Text = (c.TryGetValue("template", out v) ? v : DefaultTemplate).Replace("\n", "\r\n");
            cmbAlign.SelectedIndex = (int)num("align", 0m);
            chkBoldFirst.Checked = num("boldfirst", 1m) == 1m;
            chkVCenter.Checked = num("vcenter", 1m) == 1m;
            if (c.TryGetValue("fixed", out v) && v == "1") rbFixed.Checked = true;
            if (c.TryGetValue("font", out v))
            {
                try { baseFont = (Font)new FontConverter().ConvertFromInvariantString(v); } catch { }
            }
            loading = false;
            if (c.TryGetValue("file", out v) && File.Exists(v))
            {
                string sheet; c.TryGetValue("sheet", out sheet);
                OpenTableFile(v, sheet);
                if (c.TryGetValue("fixed", out v) && v == "1") rbFixed.Checked = true;
            }
        }

        static void SetNum(NumericUpDown n, decimal v) { n.Value = Math.Max(n.Minimum, Math.Min(n.Maximum, v)); }

        void SaveSettings()
        {
            var inv = CultureInfo.InvariantCulture;
            var c = new Dictionary<string, string>();
            c["model"] = cmbModel.SelectedIndex.ToString(inv);
            c["w"] = nW.Value.ToString(inv); c["h"] = nH.Value.ToString(inv); c["top"] = nTop.Value.ToString(inv); c["left"] = nLeft.Value.ToString(inv);
            c["gapx"] = nGapX.Value.ToString(inv); c["gapy"] = nGapY.Value.ToString(inv); c["cols"] = nCols.Value.ToString(inv); c["rows"] = nRows.Value.ToString(inv);
            c["paper"] = cmbPaper.SelectedIndex.ToString(inv);
            c["offx"] = nOffX.Value.ToString(inv); c["offy"] = nOffY.Value.ToString(inv); c["pad"] = nPad.Value.ToString(inv); c["copies"] = nCopies.Value.ToString(inv);
            c["template"] = txtTemplate.Text.Replace("\r", "");
            c["align"] = cmbAlign.SelectedIndex.ToString(inv);
            c["boldfirst"] = chkBoldFirst.Checked ? "1" : "0";
            c["vcenter"] = chkVCenter.Checked ? "1" : "0";
            c["fixed"] = rbFixed.Checked ? "1" : "0";
            c["font"] = new FontConverter().ConvertToInvariantString(baseFont);
            if (currentFile == null && table != null && table.Rows.Count > 0)
            {
                // lista colada: guarda uma copia para reabrir na proxima vez
                try
                {
                    string dir = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.ApplicationData), "ConsultEtiquetas");
                    string path = Path.Combine(dir, "lista-colada.csv");
                    var cols = table.Columns.Cast<DataColumn>().Where(col => col.ColumnName != PrintCol).ToList();
                    Func<string, string> q = x => "\"" + (x ?? "").Replace("\"", "\"\"") + "\"";
                    var lines = new List<string> { string.Join(";", cols.Select(col => q(col.ColumnName))) };
                    foreach (DataRow r in table.Rows)
                        if (r.RowState != DataRowState.Deleted)
                            lines.Add(string.Join(";", cols.Select(col => q(Convert.ToString(r[col])))));
                    File.WriteAllLines(path, lines, new UTF8Encoding(true));
                    currentFile = path;
                }
                catch { }
            }
            if (currentFile != null) c["file"] = currentFile;
            if (cmbSheet.SelectedItem != null) c["sheet"] = (string)cmbSheet.SelectedItem;
            Config.Save(c);
        }

        // Gera PNG das paginas sem abrir janela (usado para testes): ConsultEtiquetas.exe --render planilha.xlsx saida_prefixo
        public void RenderToPng(string file, string outPrefix, bool grid)
        {
            if (file != null) OpenTableFile(file, null);
            int pages = grid ? 1 : PageCount();
            var m = CurrentModel();
            const float pxPerMm = 6f;
            for (int p = 0; p < pages; p++)
            {
                using (var bmp = new Bitmap((int)(m.PageW * pxPerMm), (int)(m.PageH * pxPerMm)))
                using (var g = Graphics.FromImage(bmp))
                {
                    g.Clear(Color.White);
                    g.ScaleTransform(pxPerMm, pxPerMm);
                    RenderPage(g, p, !grid, grid);
                    bmp.Save(outPrefix + (p + 1) + ".png", System.Drawing.Imaging.ImageFormat.Png);
                }
            }
        }

        [STAThread]
        static void Main(string[] args)
        {
            Application.EnableVisualStyles();
            Application.SetCompatibleTextRenderingDefault(false);
            var f = new MainForm();
            if (args.Length >= 2 && (args[0] == "--render" || args[0] == "--grid"))
            {
                f.RenderToPng(args[0] == "--grid" ? null : args[1], args[args.Length - 1], args[0] == "--grid");
                return;
            }
            Application.Run(f);
        }
    }
}
