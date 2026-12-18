// Referencia para comparar o porte em Rust com o C# ORIGINAL.
// Compila junto com ..\..\codigo\*.cs (sem alterar nada la) - ver build-ref.bat.
//
//   harness.exe cases <entrada.jsonl> <saida.jsonl>
//       cada linha {"fn": nome, "args": [...]} -> {"fn","args","ok"} ou {"fn","args","err"}
//   harness.exe render <cenario.txt> <planilha|-> <prefixo> <grid 0|1>
//       PNG das paginas com o MainForm original (RenderToPng), ajustes do cenario
//   harness.exe pdf <cenario.txt> <planilha|-> <saida.pdf> <grid 0|1>
//       imprime no "Microsoft Print to PDF" com o OnPrintPage original
//   harness.exe ignorables <saida.rs>
//       mede quais caracteres o StartsWith com cultura pula
//
// O cenario e um config.txt (mesmo formato do app). Como o C# le o config de
// %APPDATA% pelo caminho do Windows (sem variavel de ambiente), aplicamos o cenario
// por reflexao, repetindo o que LoadSettings faz. Nada aqui grava no config real.
using System;
using System.Collections;
using System.Collections.Generic;
using System.Data;
using System.Drawing;
using System.Drawing.Printing;
using System.Globalization;
using System.IO;
using System.Linq;
using System.Reflection;
using System.Text;
using System.Web.Script.Serialization;
using System.Windows.Forms;

namespace ConsultEtiquetas.Ref
{
    static class Program
    {
        static readonly BindingFlags Any = BindingFlags.Public | BindingFlags.NonPublic | BindingFlags.Instance | BindingFlags.Static;

        [STAThread]
        static int Main(string[] args)
        {
            Application.EnableVisualStyles();
            Application.SetCompatibleTextRenderingDefault(false);
            switch (args[0])
            {
                case "cases": return Cases(args[1], args[2]);
                case "render": return Render(args[1], args[2], args[3], args[4] == "1");
                case "pdf": return Pdf(args[1], args[2], args[3], args[4] == "1");
                case "ignorables": return Ignorables(args[1]);
            }
            Console.Error.WriteLine("modo desconhecido");
            return 2;
        }

        // ------------------------------------------------------------ casos
        static int Cases(string input, string output)
        {
            var js = new JavaScriptSerializer { MaxJsonLength = int.MaxValue };
            var outLines = new List<string>();
            foreach (var line in File.ReadAllLines(input, Encoding.UTF8))
            {
                if (line.Trim().Length == 0) continue;
                var o = (Dictionary<string, object>)js.DeserializeObject(line);
                string fn = (string)o["fn"];
                var a = ((object[])o["args"]);
                var res = new Dictionary<string, object>();
                res["fn"] = fn; res["args"] = a;
                try { res["ok"] = Call(fn, a); }
                catch (Exception ex)
                {
                    var e = ex is TargetInvocationException && ex.InnerException != null ? ex.InnerException : ex;
                    res["err"] = e.GetType().FullName + ": " + e.Message;
                }
                outLines.Add(js.Serialize(res));
            }
            File.WriteAllLines(output, outLines, new UTF8Encoding(false));
            return 0;
        }

        static string S(object o) { return o as string; }

        static object Rec(AddressRecord r)
        {
            return new object[] { r.Categoria, r.Empresa, r.Rua, r.Numero, r.Complemento, r.Bairro, r.Cidade, r.UF, r.CEP, r.Telefone, r.Original };
        }

        static object TableJson(DataTable t)
        {
            var cols = t.Columns.Cast<DataColumn>().Select(c => (object)c.ColumnName).ToArray();
            var rows = new List<object>();
            foreach (DataRow r in t.Rows)
                rows.Add(t.Columns.Cast<DataColumn>().Select(c => (object)(r[c] is DBNull ? null : Convert.ToString(r[c]))).ToArray());
            var d = new Dictionary<string, object>();
            d["columns"] = cols; d["rows"] = rows.ToArray();
            return d;
        }

        static DataTable TableFrom(object[] cols, object[] rows)
        {
            var dt = new DataTable();
            dt.Columns.Add(MainForm.PrintCol, typeof(bool));
            foreach (var c in cols) dt.Columns.Add((string)c, typeof(string));
            foreach (object[] r in rows)
            {
                var dr = dt.NewRow();
                dr[0] = true;
                for (int i = 0; i < cols.Length; i++) dr[i + 1] = r[i] == null ? (object)DBNull.Value : (string)r[i];
                dt.Rows.Add(dr);
            }
            return dt;
        }

        static double D(float f) { return (double)f; }

        static object Call(string fn, object[] a)
        {
            switch (fn)
            {
                case "LooksLikeAddress": return AddressParser.LooksLikeAddress(S(a[0]));
                case "FromAddress": return Rec(AddressParser.FromAddress(S(a[0])));
                case "Parse":
                    {
                        int ign;
                        var recs = AddressParser.Parse(S(a[0]), out ign);
                        var d = new Dictionary<string, object>();
                        d["ignored"] = ign; d["records"] = recs.Select(Rec).ToArray();
                        return d;
                    }
                case "Fill":
                    {
                        // args: template, colunas|null, valores|null
                        var mi = typeof(MainForm).GetMethod("Fill", Any);
                        DataRow row = null;
                        if (a[1] != null)
                        {
                            var t = TableFrom((object[])a[1], new object[] { a[2] });
                            row = t.Rows[0];
                        }
                        return (string)mi.Invoke(null, new object[] { S(a[0]), row });
                    }
                case "Slot":
                    {
                        // args: indice do modelo (0..5) ou [pw,ph,top,left,w,h,gx,gy,cols,rows], indice da etiqueta
                        SheetModel m;
                        if (a[0] is int) m = SheetModel.Presets()[(int)a[0]];
                        else
                        {
                            var p = ((object[])a[0]).Select(x => Convert.ToString(x, CultureInfo.InvariantCulture)).ToArray();
                            Func<int, float> f = i => (float)decimal.Parse(p[i], NumberStyles.Float, CultureInfo.InvariantCulture);
                            m = new SheetModel("x", f(0), f(1), f(2), f(3), f(4), f(5), f(6), f(7), int.Parse(p[8]), int.Parse(p[9]));
                        }
                        var r = m.Slot((int)a[1]);
                        return new object[] { D(r.X), D(r.Y), D(r.Width), D(r.Height) };
                    }
                case "DecimalToFloat":
                    return D((float)decimal.Parse(S(a[0]), NumberStyles.Number, CultureInfo.InvariantCulture));
                case "FloatToDecimal":
                    return ((decimal)(float)Convert.ToDouble(a[0], CultureInfo.InvariantCulture)).ToString(CultureInfo.InvariantCulture);
                case "ReadCsv": return TableJson(TableReader.ReadCsv(S(a[0])));
                case "ReadXlsx": return TableJson(TableReader.ReadXlsx(S(a[0]), S(a[1])));
                case "XlsxSheetNames": return TableReader.XlsxSheetNames(S(a[0])).ToArray();
                case "FontFrom":
                    {
                        var f = (Font)new FontConverter().ConvertFromInvariantString(S(a[0]));
                        return new object[] { f.Name, D(f.Size), (int)f.Style, (int)f.Unit, new FontConverter().ConvertToInvariantString(f) };
                    }
                case "PointsLabel":
                    return ((float)Convert.ToDouble(a[0], CultureInfo.InvariantCulture)).ToString("0.#", CultureInfo.GetCultureInfo("pt-BR"));
                case "Filter":
                    {
                        // args: colunas, linhas, categoria|null, busca. Mesmo texto de filtro que ApplyFilter monta.
                        var table = TableFrom((object[])a[0], (object[])a[1]);
                        var view = new DataView(table);
                        var parts = new List<string>();
                        if (a[2] != null && table.Columns.Contains("Categoria"))
                            parts.Add("[Categoria] = '" + ((string)a[2]).Replace("'", "''") + "'");
                        string q = S(a[3]).Trim();
                        if (q.Length > 0)
                        {
                            var esc = typeof(MainForm).GetMethod("EscapeFilter", Any);
                            var ors = table.Columns.Cast<DataColumn>().Where(c => c.DataType == typeof(string))
                                .Select(c => "[" + c.ColumnName.Replace("]", "\\]") + "] LIKE '%" + (string)esc.Invoke(null, new object[] { q }) + "%'");
                            parts.Add("(" + string.Join(" OR ", ors) + ")");
                        }
                        try { view.RowFilter = string.Join(" AND ", parts); } catch { view.RowFilter = ""; }
                        return view.Cast<DataRowView>().Select(v => (object)table.Rows.IndexOf(v.Row)).ToArray();
                    }
                case "StartsWithHash": return S(a[0]).StartsWith("#");
            }
            throw new InvalidOperationException("funcao desconhecida: " + fn);
        }

        // ------------------------------------------------------------ cenarios (janela original)
        static T F<T>(object o, string name) { return (T)o.GetType().GetField(name, Any).GetValue(o); }

        static Dictionary<string, string> ReadScenario(string path)
        {
            var d = new Dictionary<string, string>();
            foreach (var line in File.ReadAllLines(path, Encoding.UTF8))
            {
                int i = line.IndexOf('=');
                if (i > 0) d[line.Substring(0, i)] = line.Substring(i + 1).Replace("\\n", "\n").Replace("\\\\", "\\");
            }
            return d;
        }

        static void SetNum(NumericUpDown n, decimal v) { n.Value = Math.Max(n.Minimum, Math.Min(n.Maximum, v)); }

        // Mesmo codigo de MainForm.LoadSettings, lendo do cenario em vez do config real.
        static MainForm FormWith(string scenario)
        {
            var form = new MainForm();
            var c = ReadScenario(scenario);
            var loadingF = typeof(MainForm).GetField("loading", Any);
            Action<bool> loading = on => loadingF.SetValue(form, on);
            var cmbModel = F<ComboBox>(form, "cmbModel"); var cmbPaper = F<ComboBox>(form, "cmbPaper");
            loading(true);
            string v; int modelIdx = 0;
            if (c.TryGetValue("model", out v)) int.TryParse(v, out modelIdx);
            if (modelIdx < 0 || modelIdx >= cmbModel.Items.Count) modelIdx = 0;
            cmbPaper.SelectedIndex = 0;
            cmbModel.SelectedIndex = modelIdx;
            loading(true);
            typeof(MainForm).GetMethod("OnModelChanged", Any).Invoke(form, null);
            loading(true);
            Func<string, decimal, decimal> num = (k, def) =>
            {
                string s; decimal d;
                return c.TryGetValue(k, out s) && decimal.TryParse(s, NumberStyles.Number, CultureInfo.InvariantCulture, out d) ? d : def;
            };
            if (cmbModel.SelectedItem as SheetModel == null)
            {
                SetNum(F<NumericUpDown>(form, "nW"), num("w", 99m)); SetNum(F<NumericUpDown>(form, "nH"), num("h", 38.1m));
                SetNum(F<NumericUpDown>(form, "nTop"), num("top", 15.15m)); SetNum(F<NumericUpDown>(form, "nLeft"), num("left", 4.7m));
                SetNum(F<NumericUpDown>(form, "nGapX"), num("gapx", 2.6m)); SetNum(F<NumericUpDown>(form, "nGapY"), num("gapy", 0m));
                SetNum(F<NumericUpDown>(form, "nCols"), num("cols", 2m)); SetNum(F<NumericUpDown>(form, "nRows"), num("rows", 7m));
                cmbPaper.SelectedIndex = num("paper", 0m) == 1m ? 1 : 0;
            }
            SetNum(F<NumericUpDown>(form, "nOffX"), num("offx", 0m)); SetNum(F<NumericUpDown>(form, "nOffY"), num("offy", 0m));
            SetNum(F<NumericUpDown>(form, "nPad"), num("pad", 3m)); SetNum(F<NumericUpDown>(form, "nCopies"), num("copies", 1m));
            // "start" nao e salvo pelo app; o cenario pode trazer para testar etiquetas puladas
            SetNum(F<NumericUpDown>(form, "nStart"), num("start", 1m));
            F<TextBox>(form, "txtTemplate").Text = (c.TryGetValue("template", out v) ? v : "{Empresa}\n{Rua}, {Número} {Complemento}\n{Bairro}\n{Cidade} - {UF}\nCEP {CEP}").Replace("\n", "\r\n");
            F<ComboBox>(form, "cmbAlign").SelectedIndex = (int)num("align", 0m);
            F<CheckBox>(form, "chkBoldFirst").Checked = num("boldfirst", 1m) == 1m;
            F<CheckBox>(form, "chkVCenter").Checked = num("vcenter", 1m) == 1m;
            F<CheckBox>(form, "chkBorders").Checked = num("borders", 1m) == 1m;
            F<RadioButton>(form, "rbList").Checked = true;
            if (c.TryGetValue("fixed", out v) && v == "1") F<RadioButton>(form, "rbFixed").Checked = true;
            if (c.TryGetValue("font", out v))
            {
                try { typeof(MainForm).GetField("baseFont", Any).SetValue(form, (Font)new FontConverter().ConvertFromInvariantString(v)); } catch { }
            }
            loading(false);
            if (c.TryGetValue("file", out v) && File.Exists(v))
            {
                string sheet; c.TryGetValue("sheet", out sheet);
                typeof(MainForm).GetMethod("OpenTableFile", Any).Invoke(form, new object[] { v, sheet });
                if (c.TryGetValue("fixed", out v) && v == "1") F<RadioButton>(form, "rbFixed").Checked = true;
            }
            return form;
        }

        static int Render(string scenario, string file, string prefix, bool grid)
        {
            var form = FormWith(scenario);
            form.RenderToPng(grid || file == "-" ? null : file, prefix, grid);
            return 0;
        }

        static int Pdf(string scenario, string file, string outPdf, bool grid)
        {
            var form = FormWith(scenario);
            if (file != "-") typeof(MainForm).GetMethod("OpenTableFile", Any).Invoke(form, new object[] { file, null });
            var doc = new PrintDocument { DocumentName = grid ? "Etiquetas - teste" : "Etiquetas", OriginAtMargins = false };
            doc.PrinterSettings.PrinterName = "Microsoft Print to PDF";
            doc.PrinterSettings.PrintToFile = true;
            doc.PrinterSettings.PrintFileName = outPdf;
            doc.PrintController = new StandardPrintController();
            typeof(MainForm).GetField("doc", Any).SetValue(form, doc);
            typeof(MainForm).GetField("printTestGrid", Any).SetValue(form, grid);
            var h = (PrintPageEventHandler)Delegate.CreateDelegate(typeof(PrintPageEventHandler), form, typeof(MainForm).GetMethod("OnPrintPage", Any));
            doc.PrintPage += h;
            doc.BeginPrint += (s, e) => typeof(MainForm).GetField("printPage", Any).SetValue(form, 0);
            var m = typeof(MainForm).GetMethod("CurrentModel", Any).Invoke(form, null);
            typeof(MainForm).GetMethod("SetPaper", Any).Invoke(null, new object[] { doc, m });
            doc.Print();
            return 0;
        }

        // ------------------------------------------------------------ medicao
        static int Ignorables(string outRs)
        {
            var ranges = new List<int[]>();
            for (int c = 0; c <= 0xFFFF; c++)
            {
                if (c >= 0xD800 && c <= 0xDFFF) continue;
                if (c == '#') continue;
                string s = ((char)c).ToString() + "#";
                if (s.StartsWith("#"))
                {
                    if (ranges.Count > 0 && ranges[ranges.Count - 1][1] == c - 1) ranges[ranges.Count - 1][1] = c;
                    else ranges.Add(new[] { c, c });
                }
            }
            var sb = new StringBuilder();
            sb.Append("//! Gerado por `ref/Harness.cs` (modo ignorables): caracteres que o StartsWith com\n");
            sb.Append("//! cultura do .NET Framework desta maquina pula. Faixas inclusivas de pontos de codigo.\n");
            sb.Append("pub const IGNORABLE: &[(u32, u32)] = &[\n");
            foreach (var r in ranges) sb.AppendFormat("    (0x{0:X4}, 0x{1:X4}),\n", r[0], r[1]);
            sb.Append("];\n");
            File.WriteAllText(outRs, sb.ToString(), new UTF8Encoding(false));
            Console.WriteLine(ranges.Count + " faixas, cultura " + CultureInfo.CurrentCulture.Name);
            return 0;
        }
    }
}
