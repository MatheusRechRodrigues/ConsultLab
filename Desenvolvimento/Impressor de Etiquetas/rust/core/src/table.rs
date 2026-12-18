//! A "planilha" em memoria (o `DataTable` do C#) e a leitura de CSV/XLSX
//! (porte de `TableReader`), mais o que o app faz com ela: filtro, categorias,
//! juntar listas coladas e gravar a `lista-colada.csv`.

use crate::dotnet::{g_format, is_blank, trim};
use crate::parser::{AddressRecord, COLUMNS};
use std::collections::BTreeMap;
use std::io::Read;

/// Nome da coluna de marcar (`MainForm.PrintCol`).
pub const PRINT_COL: &str = "Imprimir";

#[derive(Clone, Debug, PartialEq)]
pub enum Cell {
    /// `DBNull`
    Null,
    Bool(bool),
    Str(String),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Column {
    pub name: String,
    pub is_bool: bool,
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Table {
    pub columns: Vec<Column>,
    pub rows: Vec<Vec<Cell>>,
}

/// Comparacao sem caixa usada pelo `DataTable` (nomes de coluna, filtro).
/// O .NET usa a cultura (ignora tambem largura e kana); aqui: minusculas do Unicode.
pub fn ci_key(s: &str) -> String {
    s.chars().flat_map(char::to_lowercase).collect()
}

impl Table {
    pub fn with_print_column() -> Table {
        Table { columns: vec![Column { name: PRINT_COL.into(), is_bool: true }], rows: vec![] }
    }

    pub fn add_text_column(&mut self, name: &str) {
        self.columns.push(Column { name: name.into(), is_bool: false });
    }

    /// `Columns.Contains(name)`: sem diferenciar maiusculas.
    pub fn has_column(&self, name: &str) -> bool {
        self.column_index(name).is_some()
    }

    /// `Columns[name]`: primeiro o nome exato, depois sem caixa.
    pub fn column_index(&self, name: &str) -> Option<usize> {
        if let Some(i) = self.columns.iter().position(|c| c.name == name) {
            return Some(i);
        }
        let k = ci_key(name);
        self.columns.iter().position(|c| ci_key(&c.name) == k)
    }

    /// `Convert.ToString(row[c])`.
    pub fn cell_text(&self, row: usize, col: usize) -> String {
        match self.rows.get(row).and_then(|r| r.get(col)) {
            Some(Cell::Str(s)) => s.clone(),
            Some(Cell::Bool(true)) => "True".into(),
            Some(Cell::Bool(false)) => "False".into(),
            _ => String::new(),
        }
    }

    /// `r[PrintCol] is bool && (bool)r[PrintCol]`.
    pub fn is_checked(&self, row: usize) -> bool {
        match self.column_index(PRINT_COL) {
            Some(c) => matches!(self.rows[row].get(c), Some(Cell::Bool(true))),
            None => false,
        }
    }

    pub fn set_checked(&mut self, row: usize, v: bool) {
        if let Some(c) = self.column_index(PRINT_COL) {
            self.rows[row][c] = Cell::Bool(v);
        }
    }

    /// `AddressParser.ToTable`.
    pub fn from_records(recs: &[AddressRecord]) -> Table {
        let mut t = Table::with_print_column();
        for c in COLUMNS {
            t.add_text_column(c);
        }
        for r in recs {
            let mut row = vec![Cell::Bool(true)];
            row.extend(r.fields().iter().map(|f| Cell::Str(f.to_string())));
            t.rows.push(row);
        }
        t
    }

    /// `table.Copy()` + `ImportRow` de cada linha de `other` (colunas casadas pelo nome).
    pub fn merged_with(&self, other: &Table) -> Table {
        let mut t = self.clone();
        for r in &other.rows {
            let row = t
                .columns
                .iter()
                .map(|c| match other.column_index(&c.name) {
                    Some(si) => r.get(si).cloned().unwrap_or(Cell::Null),
                    None => Cell::Null,
                })
                .collect();
            t.rows.push(row);
        }
        t
    }

    /// Categorias distintas e nao vazias, na ordem em que aparecem (`SetTable`).
    pub fn categories(&self) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        if let Some(c) = self.column_index("Categoria") {
            for i in 0..self.rows.len() {
                let v = self.cell_text(i, c);
                if !v.is_empty() && !out.contains(&v) {
                    out.push(v);
                }
            }
        }
        out
    }

    /// `view.RowFilter` montado em `ApplyFilter`: categoria igual (sem caixa) e
    /// busca contida em alguma coluna de texto (sem caixa). Devolve os indices visiveis.
    pub fn filter(&self, category: Option<&str>, search: &str) -> Vec<usize> {
        let cat_col = category.and_then(|_| self.column_index("Categoria"));
        let cat_key = category.map(|c| ci_key(trim_end_sp(c)));
        let q = trim(search);
        let q_key = ci_key(trim_end_sp(q));
        (0..self.rows.len())
            .filter(|&i| {
                if let (Some(c), Some(k)) = (cat_col, &cat_key) {
                    match &self.rows[i][c] {
                        Cell::Str(s) if ci_key(trim_end_sp(s)) == *k => {}
                        _ => return false,
                    }
                }
                if !q.is_empty() {
                    let any = self.columns.iter().enumerate().any(|(ci, col)| {
                        !col.is_bool && matches!(&self.rows[i][ci], Cell::Str(s) if ci_key(s).contains(&q_key))
                    });
                    if !any {
                        return false;
                    }
                }
                true
            })
            .collect()
    }

    /// Linhas da `lista-colada.csv` (sem a coluna Imprimir), como em `SaveSettings`.
    pub fn pasted_csv_lines(&self) -> Vec<String> {
        let q = |x: &str| format!("\"{}\"", x.replace('"', "\"\""));
        let cols: Vec<usize> = (0..self.columns.len()).filter(|&i| self.columns[i].name != PRINT_COL).collect();
        let mut lines = vec![cols.iter().map(|&c| q(&self.columns[c].name)).collect::<Vec<_>>().join(";")];
        for r in 0..self.rows.len() {
            lines.push(cols.iter().map(|&c| q(&self.cell_text(r, c))).collect::<Vec<_>>().join(";"));
        }
        lines
    }
}

/// O `DataTable` ignora espacos (U+0020 e U+3000) no fim ao comparar textos.
fn trim_end_sp(s: &str) -> &str {
    s.trim_end_matches([' ', '\u{3000}'])
}

/// `File.WriteAllLines(path, lines, new UTF8Encoding(true))`.
pub fn write_lines_bom(path: &std::path::Path, lines: &[String]) -> std::io::Result<()> {
    let mut out = vec![0xEF, 0xBB, 0xBF];
    for l in lines {
        out.extend_from_slice(l.as_bytes());
        out.extend_from_slice(b"\r\n");
    }
    std::fs::write(path, out)
}

/// `File.ReadAllText(path, Encoding.UTF8)`: respeita BOM de UTF-8/UTF-16.
pub fn decode_text(bytes: &[u8]) -> String {
    if let Some(rest) = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]) {
        return String::from_utf8_lossy(rest).into_owned();
    }
    if let Some(rest) = bytes.strip_prefix(&[0xFF, 0xFE]) {
        let u: Vec<u16> = rest.chunks(2).map(|c| u16::from_le_bytes([c[0], *c.get(1).unwrap_or(&0)])).collect();
        return String::from_utf16_lossy(&u);
    }
    if let Some(rest) = bytes.strip_prefix(&[0xFE, 0xFF]) {
        let u: Vec<u16> = rest.chunks(2).map(|c| u16::from_be_bytes([c[0], *c.get(1).unwrap_or(&0)])).collect();
        return String::from_utf16_lossy(&u);
    }
    String::from_utf8_lossy(bytes).into_owned()
}

/// `LooksDelimited`: a primeira linha tem `;` ou TAB.
pub fn looks_delimited(bytes: &[u8]) -> bool {
    let text = decode_text(bytes);
    let first = text.split(['\r', '\n']).next().unwrap_or("");
    first.contains(';') || first.contains('\t')
}

/// `Build`: 1a linha = cabecalho.
fn build(rows: Vec<Vec<Option<String>>>) -> Table {
    let rows: Vec<Vec<Option<String>>> =
        rows.into_iter().filter(|r| r.iter().any(|v| v.as_deref().is_some_and(|v| !is_blank(v)))).collect();
    let mut t = Table::with_print_column();
    if rows.is_empty() {
        return t;
    }
    let ncols = rows.iter().map(Vec::len).max().unwrap_or(0);
    let header = &rows[0];
    for i in 0..ncols {
        let name = match header.get(i).cloned().flatten() {
            Some(h) if !is_blank(&h) => trim(&h).to_string(),
            _ => format!("Coluna{}", i + 1),
        };
        let mut unique = name.clone();
        let mut k = 2;
        while t.has_column(&unique) {
            unique = format!("{name}{k}");
            k += 1;
        }
        t.add_text_column(&unique);
    }
    for r in rows.iter().skip(1) {
        let mut row = vec![Cell::Bool(true)];
        for i in 0..ncols {
            row.push(Cell::Str(match r.get(i).cloned().flatten() {
                Some(v) => trim(&v).to_string(),
                None => String::new(),
            }));
        }
        t.rows.push(row);
    }
    t
}

/// `ReadCsv`.
pub fn read_csv_bytes(bytes: &[u8]) -> Table {
    let mut text = match std::str::from_utf8(bytes) {
        Ok(s) => s.to_string(),
        Err(_) => encoding_rs::WINDOWS_1252.decode_without_bom_handling(bytes).0.into_owned(),
    };
    if text.starts_with('\u{feff}') {
        text.remove(0);
    }
    let first = text.split('\n').next().unwrap_or("");
    let count = |c: char| first.chars().filter(|&x| x == c).count();
    let mut sep = if count(';') >= count(',') { ';' } else { ',' };
    if count('\t') > count(sep) {
        sep = '\t';
    }
    let mut rows: Vec<Vec<Option<String>>> = Vec::new();
    let mut cur: Vec<Option<String>> = Vec::new();
    let mut field = String::new();
    let mut quoted = false;
    let chars: Vec<char> = text.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let ch = chars[i];
        if quoted {
            if ch == '"' {
                if i + 1 < chars.len() && chars[i + 1] == '"' {
                    field.push('"');
                    i += 1;
                } else {
                    quoted = false;
                }
            } else {
                field.push(ch);
            }
        } else if ch == '"' {
            quoted = true;
        } else if ch == sep {
            cur.push(Some(std::mem::take(&mut field)));
        } else if ch == '\r' {
        } else if ch == '\n' {
            cur.push(Some(std::mem::take(&mut field)));
            rows.push(std::mem::take(&mut cur));
        } else {
            field.push(ch);
        }
        i += 1;
    }
    if !field.is_empty() || !cur.is_empty() {
        cur.push(Some(field));
        rows.push(cur);
    }
    build(rows)
}

// ---------------------------------------------------------------- XLSX

fn open_zip(bytes: &[u8]) -> Result<zip::ZipArchive<std::io::Cursor<&[u8]>>, String> {
    zip::ZipArchive::new(std::io::Cursor::new(bytes)).map_err(|e| format!("O arquivo não é um .xlsx válido ({e})."))
}

fn load_entry(z: &mut zip::ZipArchive<std::io::Cursor<&[u8]>>, name: &str) -> Result<Option<String>, String> {
    let mut f = match z.by_name(name) {
        Ok(f) => f,
        Err(_) => return Ok(None),
    };
    let mut buf = Vec::new();
    f.read_to_end(&mut buf).map_err(|e| e.to_string())?;
    Ok(Some(decode_text(&buf)))
}

fn parse_xml(text: &str) -> Result<roxmltree::Document<'_>, String> {
    let opt = roxmltree::ParsingOptions { allow_dtd: true, ..Default::default() };
    roxmltree::Document::parse_with_options(text, opt).map_err(|e| e.to_string())
}

/// Nome qualificado do elemento (`prefixo:local` ou `local`), como o `GetElementsByTagName`.
fn qname_is(n: &roxmltree::Node, tag: &str) -> bool {
    if !n.is_element() {
        return false;
    }
    let tn = n.tag_name();
    let unprefixed = tn.namespace() == n.lookup_namespace_uri(None);
    if unprefixed {
        return tn.name() == tag;
    }
    match tn.namespace().and_then(|ns| n.lookup_prefix(ns)) {
        Some(p) if !p.is_empty() => format!("{p}:{}", tn.name()) == tag,
        _ => tn.name() == tag,
    }
}

fn elements_by_tag<'a, 'i>(n: roxmltree::Node<'a, 'i>, tag: &'a str) -> impl Iterator<Item = roxmltree::Node<'a, 'i>> + 'a {
    n.descendants().filter(move |d| d.id() != n.id() && qname_is(d, tag))
}

const XML_NS: &str = "http://www.w3.org/XML/1998/namespace";

fn preserve_space(n: &roxmltree::Node) -> bool {
    for a in n.ancestors() {
        if let Some(v) = a.attribute((XML_NS, "space")) {
            return v == "preserve";
        }
    }
    false
}

/// `XmlNode.InnerText` com `PreserveWhitespace = false`.
fn inner_text(n: &roxmltree::Node) -> String {
    let mut s = String::new();
    for d in n.descendants() {
        if d.is_text() {
            let t = d.text().unwrap_or("");
            let ws_only = t.chars().all(|c| matches!(c, ' ' | '\t' | '\r' | '\n'));
            if !ws_only || preserve_space(&d) {
                s.push_str(t);
            }
        }
    }
    s
}

/// `InnerText(el, tag)`: junta o texto de todos os `tag` dentro de `el`.
fn inner_text_of(el: &roxmltree::Node, tag: &str) -> String {
    elements_by_tag(*el, tag).map(|t| inner_text(&t)).collect()
}

const REL_NS: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";

fn xlsx_sheets(z: &mut zip::ZipArchive<std::io::Cursor<&[u8]>>) -> Result<Vec<(String, String)>, String> {
    let mut rels: BTreeMap<String, String> = BTreeMap::new();
    if let Some(text) = load_entry(z, "xl/_rels/workbook.xml.rels")? {
        let doc = parse_xml(&text)?;
        for r in elements_by_tag(doc.root(), "Relationship") {
            let mut target = r.attribute("Target").unwrap_or("").to_string();
            if let Some(t) = target.strip_prefix('/') {
                target = t.to_string();
            } else if !target.starts_with("xl/") {
                target = format!("xl/{target}");
            }
            rels.insert(r.attribute("Id").unwrap_or("").to_string(), target);
        }
    }
    let wb = load_entry(z, "xl/workbook.xml")?
        .ok_or_else(|| "Arquivo Excel invalido (workbook.xml nao encontrado).".to_string())?;
    let doc = parse_xml(&wb)?;
    let mut list = Vec::new();
    for s in elements_by_tag(doc.root(), "sheet") {
        let id = s.attribute((REL_NS, "id")).unwrap_or("");
        if let Some(target) = rels.get(id) {
            list.push((s.attribute("name").unwrap_or("").to_string(), target.clone()));
        }
    }
    Ok(list)
}

/// `XlsxSheetNames`.
pub fn xlsx_sheet_names(bytes: &[u8]) -> Result<Vec<String>, String> {
    let mut z = open_zip(bytes)?;
    Ok(xlsx_sheets(&mut z)?.into_iter().map(|s| s.0).collect())
}

fn col_index(cell_ref: &str) -> i64 {
    let mut n: i64 = 0;
    for ch in cell_ref.chars() {
        if ch.is_ascii_uppercase() {
            n = n.wrapping_mul(26).wrapping_add(ch as i64 - 'A' as i64 + 1);
            n = (n as i32) as i64;
        } else {
            break;
        }
    }
    n - 1
}

/// `double.TryParse(s, NumberStyles.Float, CultureInfo.InvariantCulture, out d)`.
fn parse_float_invariant(s: &str) -> Option<f64> {
    let t = s.trim_matches(|c: char| matches!(c, ' ' | '\t' | '\n' | '\u{b}' | '\u{c}' | '\r'));
    match t {
        "NaN" => return Some(f64::NAN),
        "Infinity" | "+Infinity" => return Some(f64::INFINITY),
        "-Infinity" => return Some(f64::NEG_INFINITY),
        _ => {}
    }
    let b = t.as_bytes();
    let mut i = 0;
    if i < b.len() && (b[i] == b'+' || b[i] == b'-') {
        i += 1;
    }
    let ds = i;
    while i < b.len() && b[i].is_ascii_digit() {
        i += 1;
    }
    let mut digits = i - ds;
    if i < b.len() && b[i] == b'.' {
        i += 1;
        let fs = i;
        while i < b.len() && b[i].is_ascii_digit() {
            i += 1;
        }
        digits += i - fs;
    }
    if digits == 0 {
        return None;
    }
    if i < b.len() && (b[i] == b'e' || b[i] == b'E') {
        let save = i;
        i += 1;
        if i < b.len() && (b[i] == b'+' || b[i] == b'-') {
            i += 1;
        }
        let es = i;
        while i < b.len() && b[i].is_ascii_digit() {
            i += 1;
        }
        if i == es {
            i = save;
        }
    }
    if i != b.len() {
        return None;
    }
    let mut norm = t.to_string();
    if norm.ends_with('.') || norm.contains(".e") || norm.contains(".E") {
        norm = norm.replacen('.', ".0", 1);
    }
    if norm.starts_with('.') || norm.starts_with("-.") || norm.starts_with("+.") {
        norm = norm.replacen('.', "0.", 1);
    }
    let v: f64 = norm.parse().ok()?;
    if v.is_infinite() {
        return None; // OverflowException -> TryParse falso
    }
    Some(if v == 0.0 { 0.0 } else { v })
}

/// Celula numerica: `d.ToString(CultureInfo.GetCultureInfo("pt-BR"))`.
pub fn xlsx_number_text(val: &str) -> String {
    match parse_float_invariant(val) {
        Some(d) if d.is_nan() => "NaN".into(),
        Some(d) if d.is_infinite() => if d > 0.0 { "+Infinito".into() } else { "-Infinito".into() },
        Some(d) => g_format(d, 15, ','),
        None => val.to_string(),
    }
}

/// `ReadXlsx(path, sheetName)`.
pub fn read_xlsx_bytes(bytes: &[u8], sheet_name: Option<&str>) -> Result<Table, String> {
    let mut z = open_zip(bytes)?;
    let sheets = xlsx_sheets(&mut z)?;
    let sheet = match sheets.iter().find(|s| Some(s.0.as_str()) == sheet_name) {
        Some(s) => s.clone(),
        None => sheets.first().cloned().ok_or_else(|| "A sequência não contém elementos".to_string())?,
    };
    let mut shared: Vec<String> = Vec::new();
    if let Some(text) = load_entry(&mut z, "xl/sharedStrings.xml")? {
        let doc = parse_xml(&text)?;
        for si in elements_by_tag(doc.root(), "si") {
            shared.push(inner_text_of(&si, "t"));
        }
    }
    let text = load_entry(&mut z, &sheet.1)?
        .ok_or_else(|| "Referência de objeto não definida para uma instância de um objeto.".to_string())?;
    let doc = parse_xml(&text)?;
    let mut rows: Vec<Vec<Option<String>>> = Vec::new();
    for row in elements_by_tag(doc.root(), "row") {
        let mut cells: BTreeMap<i64, String> = BTreeMap::new();
        let mut next: i64 = 0;
        for c in elements_by_tag(row, "c") {
            let r = c.attribute("r").unwrap_or("");
            let col = if r.is_empty() { next } else { col_index(r) };
            next = col + 1;
            let t = c.attribute("t").unwrap_or("");
            let val = if t == "inlineStr" {
                inner_text_of(&c, "t")
            } else {
                let mut val = elements_by_tag(c, "v").next().map(|v| inner_text(&v)).unwrap_or_default();
                if t == "s" && !val.is_empty() {
                    let idx: i64 = trim_int(&val).ok_or_else(|| "A cadeia de caracteres de entrada não estava em um formato correto.".to_string())?;
                    val = usize::try_from(idx)
                        .ok()
                        .and_then(|i| shared.get(i).cloned())
                        .ok_or_else(|| "O índice estava fora do intervalo. Ele deve ser não-negativo e menor que o tamanho da coleção.\r\nNome do parâmetro: index".to_string())?;
                } else if t == "b" {
                    val = if val == "1" { "VERDADEIRO".into() } else { "FALSO".into() };
                } else if t.is_empty() || t == "n" {
                    val = xlsx_number_text(&val);
                }
                val
            };
            cells.insert(col, val);
        }
        if cells.is_empty() {
            continue;
        }
        if cells.keys().any(|&k| k < 0) {
            return Err("O índice estava fora dos limites da matriz.".into());
        }
        let max = *cells.keys().last().unwrap_or(&0);
        let mut arr: Vec<Option<String>> = vec![None; (max + 1) as usize];
        for (k, v) in cells {
            arr[k as usize] = Some(v);
        }
        rows.push(arr);
    }
    Ok(build(rows))
}

/// `int.Parse(s, CultureInfo.InvariantCulture)` (estilo Integer).
fn trim_int(s: &str) -> Option<i64> {
    let t = s.trim_matches(|c: char| matches!(c, ' ' | '\t' | '\n' | '\u{b}' | '\u{c}' | '\r'));
    let v: i64 = t.parse().ok()?;
    i32::try_from(v).ok().map(i64::from)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn csv_com_aspas_e_cabecalho_repetido() {
        let t = read_csv_bytes("Nome;nome;;\n\"a;b\";\"x\"\"y\"\r\n\n".as_bytes());
        let names: Vec<_> = t.columns.iter().map(|c| c.name.as_str()).collect();
        assert_eq!(names, ["Imprimir", "Nome", "nome2", "Coluna3", "Coluna4"]);
        assert_eq!(t.rows.len(), 1);
        assert_eq!(t.cell_text(0, 1), "a;b");
        assert_eq!(t.cell_text(0, 2), "x\"y");
    }

    #[test]
    fn numero_do_excel_em_pt_br() {
        assert_eq!(xlsx_number_text("1234.5"), "1234,5");
        assert_eq!(xlsx_number_text("abc"), "abc");
        assert_eq!(xlsx_number_text(" 1e3 "), "1000");
    }

    #[test]
    fn colunas() {
        assert_eq!(col_index("A1"), 0);
        assert_eq!(col_index("AB12"), 27);
        assert_eq!(col_index("12"), -1);
    }
}
