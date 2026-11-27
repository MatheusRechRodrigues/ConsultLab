// Janela "Colar enderecos": cola texto livre, separa os campos e mostra para conferir.
using System;
using System.Data;
using System.Drawing;
using System.Linq;
using System.Windows.Forms;

namespace ConsultEtiquetas
{
    public class PasteForm : Form
    {
        TextBox txt;
        DataGridView grid;
        Label lblInfo;
        CheckBox chkAppend;
        Timer debounce;
        public DataTable Result;
        public bool Append { get { return chkAppend.Checked; } }

        const string Help =
            "Cole aqui os endereços. Aceita:\r\n" +
            "• Nome da empresa numa linha e o endereço na linha de baixo (como vem do Google Maps)\r\n" +
            "• Um endereço por linha\r\n" +
            "• Linhas copiadas do Excel (nome e endereço em colunas)\r\n" +
            "• A lista .md da pesquisa (os títulos ## viram Categoria)\r\n" +
            "Linhas de nota, avaliações e horário são ignoradas; o telefone é guardado.";

        public PasteForm(bool canAppend)
        {
            Text = "Colar endereços";
            Width = 1250; Height = 760;
            StartPosition = FormStartPosition.CenterParent;
            Font = new Font("Segoe UI", 9f);
            MinimizeBox = false;

            var split = new SplitContainer { Dock = DockStyle.Fill, SplitterDistance = 430 };
            var hint = new Label { Text = Help, Dock = DockStyle.Top, Height = 100, Padding = new Padding(4), ForeColor = Color.DimGray };
            txt = new TextBox { Dock = DockStyle.Fill, Multiline = true, ScrollBars = ScrollBars.Both, WordWrap = false, AcceptsReturn = true, AcceptsTab = true, Font = new Font("Consolas", 9.5f), MaxLength = 0 };
            debounce = new Timer { Interval = 400 };
            debounce.Tick += (s, e) => { debounce.Stop(); DoParse(); };
            txt.TextChanged += (s, e) => { debounce.Stop(); debounce.Start(); };
            var btnClip = new Button { Text = "Colar da área de transferência", Dock = DockStyle.Bottom, Height = 30 };
            btnClip.Click += (s, e) => { if (Clipboard.ContainsText()) { txt.Text = Clipboard.GetText(); DoParse(); } };
            split.Panel1.Controls.Add(txt);
            split.Panel1.Controls.Add(btnClip);
            split.Panel1.Controls.Add(hint);

            lblInfo = new Label { Dock = DockStyle.Top, Height = 26, Padding = new Padding(4, 6, 4, 0), Text = "Confira e corrija a separação aqui antes de usar (dá para editar as células)." };
            grid = new DataGridView { Dock = DockStyle.Fill, AllowUserToAddRows = false, RowHeadersWidth = 30, BackgroundColor = Color.White, AutoSizeColumnsMode = DataGridViewAutoSizeColumnsMode.AllCells };
            grid.CellFormatting += (s, e) =>
            {
                // destaca o que ficou sem rua, numero ou CEP
                if (e.RowIndex < 0 || e.ColumnIndex < 0) return;
                string col = grid.Columns[e.ColumnIndex].DataPropertyName;
                if ((col == "Rua" || col == "Número" || col == "CEP" || col == "Empresa") && string.IsNullOrEmpty(Convert.ToString(e.Value)))
                    e.CellStyle.BackColor = Color.FromArgb(255, 240, 200);
            };
            split.Panel2.Controls.Add(grid);
            split.Panel2.Controls.Add(lblInfo);

            var bottom = new Panel { Dock = DockStyle.Bottom, Height = 46 };
            chkAppend = new CheckBox { Text = "Adicionar à lista que já está aberta (em vez de substituir)", Left = 10, Top = 14, Width = 420, Enabled = canAppend };
            var ok = new Button { Text = "Usar estas etiquetas", Width = 170, Height = 30, Top = 8, Anchor = AnchorStyles.Top | AnchorStyles.Right, Font = new Font("Segoe UI", 9.5f, FontStyle.Bold) };
            var cancel = new Button { Text = "Cancelar", Width = 100, Height = 30, Top = 8, Anchor = AnchorStyles.Top | AnchorStyles.Right, DialogResult = DialogResult.Cancel };
            ok.Left = bottom.Width - 290; cancel.Left = bottom.Width - 112;
            bottom.Resize += (s, e) => { ok.Left = bottom.Width - 290; cancel.Left = bottom.Width - 112; };
            ok.Click += (s, e) =>
            {
                grid.EndEdit();
                if (Result == null || Result.Rows.Count == 0) { MessageBox.Show(this, "Nenhum endereço reconhecido ainda.", Text); return; }
                DialogResult = DialogResult.OK;
            };
            bottom.Controls.Add(chkAppend); bottom.Controls.Add(ok); bottom.Controls.Add(cancel);
            CancelButton = cancel;

            Controls.Add(split);
            Controls.Add(bottom);
            Shown += (s, e) => { split.SplitterDistance = 430; txt.Focus(); };
        }

        void DoParse()
        {
            int ignored;
            var recs = AddressParser.Parse(txt.Text, out ignored);
            Result = AddressParser.ToTable(recs);
            grid.DataSource = Result;
            if (grid.Columns.Contains("Imprimir")) grid.Columns["Imprimir"].Visible = false;
            int incomplete = recs.Count(r => r.Rua == "" || r.CEP == "" || r.Numero == "");
            lblInfo.Text = recs.Count + " endereço(s) reconhecido(s)" +
                (incomplete > 0 ? " · " + incomplete + " com rua, número ou CEP faltando (em amarelo)" : "") +
                (ignored > 0 ? " · " + ignored + " trecho(s) sem endereço ignorado(s)" : "") +
                ". Dá para editar as células.";
        }
    }
}
