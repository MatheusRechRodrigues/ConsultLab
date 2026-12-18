//! Porte de `Config` (config.txt) e da parte de `LoadSettings`/`SaveSettings` que nao
//! depende de janela, mais o texto da fonte no formato do `FontConverter`.

use crate::dec::Dec;
use crate::dotnet::g_format;
use crate::model::SheetModel;
use crate::table::decode_text;
use std::path::{Path, PathBuf};

pub const DEFAULT_TEMPLATE: &str = "{Empresa}\n{Rua}, {Número} {Complemento}\n{Bairro}\n{Cidade} - {UF}\nCEP {CEP}";

/// Pasta `%APPDATA%\ConsultEtiquetas` (criada se faltar, como o `FilePath` do C#).
pub fn app_dir(appdata: &Path) -> PathBuf {
    let dir = appdata.join("ConsultEtiquetas");
    let _ = std::fs::create_dir_all(&dir);
    dir
}

/// Linhas como `File.ReadAllLines`: separa em `\r\n`, `\n` ou `\r`.
fn read_lines(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let b = text.as_bytes();
    let mut start = 0;
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'\n' || b[i] == b'\r' {
            out.push(&text[start..i]);
            if b[i] == b'\r' && i + 1 < b.len() && b[i + 1] == b'\n' {
                i += 1;
            }
            start = i + 1;
        }
        i += 1;
    }
    if start < b.len() {
        out.push(&text[start..]);
    }
    out
}

/// Uma linha do config.txt -> (chave, valor). Mantem o defeito do C#: `\\n` vira
/// quebra de linha ANTES de `\\\\` virar `\`, entao "C:\\novo" volta errado.
pub fn parse_line(line: &str) -> Option<(String, String)> {
    let i = line.find('=')?;
    if i == 0 {
        return None;
    }
    Some((line[..i].to_string(), line[i + 1..].replace("\\n", "\n").replace("\\\\", "\\")))
}

/// `Config.Load` a partir do conteudo do arquivo. Chave repetida: vale a ultima.
pub fn load_from_bytes(bytes: &[u8]) -> Vec<(String, String)> {
    let text = decode_text(bytes);
    let mut d: Vec<(String, String)> = Vec::new();
    for line in read_lines(&text) {
        if let Some((k, v)) = parse_line(line) {
            match d.iter_mut().find(|e| e.0 == k) {
                Some(e) => e.1 = v,
                None => d.push((k, v)),
            }
        }
    }
    d
}

/// `Config.Load()`.
pub fn load(appdata: &Path) -> Vec<(String, String)> {
    match std::fs::read(app_dir(appdata).join("config.txt")) {
        Ok(b) => load_from_bytes(&b),
        Err(_) => Vec::new(),
    }
}

/// Uma linha gravada por `Config.Save`.
pub fn save_line(k: &str, v: &str) -> String {
    format!("{k}={}", v.replace('\\', "\\\\").replace('\r', "").replace('\n', "\\n"))
}

/// `Config.Save` (erros ignorados, como no C#).
pub fn save(appdata: &Path, d: &[(String, String)]) {
    let lines: Vec<String> = d.iter().map(|(k, v)| save_line(k, v)).collect();
    let _ = crate::table::write_lines_bom(&app_dir(appdata).join("config.txt"), &lines);
}

pub fn get<'a>(d: &'a [(String, String)], k: &str) -> Option<&'a str> {
    d.iter().find(|e| e.0 == k).map(|e| e.1.as_str())
}

// ---------------------------------------------------------------- Fonte

pub const BOLD: i32 = 1;
pub const ITALIC: i32 = 2;
pub const UNDERLINE: i32 = 4;
pub const STRIKEOUT: i32 = 8;

/// `GraphicsUnit`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unit {
    World = 0,
    Display = 1,
    Pixel = 2,
    Point = 3,
    Inch = 4,
    Document = 5,
    Millimeter = 6,
}

/// O que o app guarda de `baseFont`.
#[derive(Clone, Debug, PartialEq)]
pub struct FontSpec {
    pub name: String,
    pub size: f32,
    pub style: i32,
    pub unit: Unit,
}

impl Default for FontSpec {
    /// `new Font("Arial", 11f)`.
    fn default() -> Self {
        FontSpec { name: "Arial".into(), size: 11.0, style: 0, unit: Unit::Point }
    }
}

fn unit_text(u: Unit) -> &'static str {
    match u {
        Unit::World => "world",
        Unit::Display => "display",
        Unit::Pixel => "px",
        Unit::Point => "pt",
        Unit::Inch => "in",
        Unit::Document => "doc",
        Unit::Millimeter => "mm",
    }
}

fn style_text(st: i32) -> String {
    let names = [(BOLD, "Bold"), (ITALIC, "Italic"), (UNDERLINE, "Underline"), (STRIKEOUT, "Strikeout")];
    names.iter().filter(|(b, _)| st & b != 0).map(|(_, n)| *n).collect::<Vec<_>>().join(", ")
}

impl FontSpec {
    /// `SizeInPoints` (tela a 96 dpi para unidades de pixel).
    pub fn size_in_points(&self) -> f32 {
        match self.unit {
            Unit::Point => self.size,
            Unit::World | Unit::Display | Unit::Pixel => self.size * 72.0 / 96.0,
            Unit::Inch => self.size * 72.0,
            Unit::Document => self.size * 72.0 / 300.0,
            Unit::Millimeter => self.size * 72.0 / 25.4,
        }
    }

    /// `new FontConverter().ConvertToInvariantString(font)`.
    pub fn to_invariant(&self) -> String {
        let mut parts = vec![self.name.clone(), format!("{}{}", g_format(self.size as f64, 7, '.'), unit_text(self.unit))];
        if self.style != 0 {
            parts.push(format!("style={}", style_text(self.style)));
        }
        parts.join(", ")
    }

    /// `ConvertFromInvariantString`. O nome volta como escrito; quem cria a fonte
    /// resolve a familia instalada (`FontNameConverter`).
    pub fn from_invariant(text: &str) -> Result<FontSpec, String> {
        let text = text.trim();
        if text.is_empty() {
            return Err("vazio".into());
        }
        let bad = || Err(format!("Text \"{text}\" cannot be parsed."));
        let mut f = FontSpec { name: text.to_string(), size: 8.25, style: 0, unit: Unit::Point };
        if let Some(ni) = text.find(',').filter(|&i| i > 0) {
            f.name = text[..ni].to_string();
            if ni < text.len() - 1 {
                let (size_str, style) = match text.find("style=") {
                    Some(si) => {
                        if si < ni + 1 {
                            return bad();
                        }
                        (&text[ni + 1..si], Some(&text[si..]))
                    }
                    None => (&text[ni + 1..], None),
                };
                let (sz, un) = parse_size_tokens(size_str);
                if let Some(sz) = sz {
                    f.size = match parse_single(&sz) {
                        Some(v) => v,
                        None => return bad(),
                    };
                }
                if let Some(un) = un {
                    f.unit = match un.as_str() {
                        "display" => Unit::Display,
                        "doc" => Unit::Document,
                        "pt" => Unit::Point,
                        "in" => Unit::Inch,
                        "mm" => Unit::Millimeter,
                        "px" => Unit::Pixel,
                        "world" => Unit::World,
                        _ => return bad(),
                    };
                }
                if let Some(st) = style {
                    let st = &st[st.find('=').map(|i| i + 1).unwrap_or(0)..];
                    for tok in st.split(',') {
                        f.style |= match tok.trim().to_ascii_lowercase().as_str() {
                            "regular" => 0,
                            "bold" => BOLD,
                            "italic" => ITALIC,
                            "underline" => UNDERLINE,
                            "strikeout" => STRIKEOUT,
                            other => match other.parse::<i32>() {
                                Ok(n) if (0..16).contains(&n) => n,
                                _ => return bad(),
                            },
                        };
                    }
                }
            }
        }
        if !(f.size > 0.0) || !f.size.is_finite() {
            return bad();
        }
        Ok(f)
    }
}

fn parse_size_tokens(text: &str) -> (Option<String>, Option<String>) {
    let text = text.trim();
    let chars: Vec<char> = text.chars().collect();
    let split = chars.iter().position(|c| c.is_alphabetic()).unwrap_or(chars.len());
    let trim_set = [',', ' '];
    let size = (split > 0).then(|| chars[..split].iter().collect::<String>().trim_matches(trim_set).to_string());
    let units = (split < chars.len()).then(|| chars[split..].iter().collect::<String>().trim_end_matches(trim_set).to_string());
    (size, units)
}

/// `Single.Parse(s, NumberStyles.Float, InvariantCulture)`.
fn parse_single(s: &str) -> Option<f32> {
    let t = s.trim();
    let ok = !t.is_empty()
        && t.chars().all(|c| c.is_ascii_digit() || matches!(c, '.' | '-' | '+' | 'e' | 'E'))
        && t.chars().any(|c| c.is_ascii_digit());
    if !ok {
        return None;
    }
    let v: f64 = t.parse().ok()?;
    let f = v as f32;
    f.is_finite().then_some(f)
}

/// `SizeInPoints.ToString("0.#")` com o separador decimal da cultura.
pub fn points_label(v: f32, dsep: char) -> String {
    // o .NET Framework formata float com 7 digitos significativos antes de arredondar
    let g = g_format(v as f64, 7, '.');
    let (int, frac) = g.split_once('.').unwrap_or((&g, ""));
    if g.contains('E') {
        return g;
    }
    let neg = int.starts_with('-');
    let mut ip: i64 = int.trim_start_matches('-').parse().unwrap_or(0);
    let mut d1 = frac.chars().next().and_then(|c| c.to_digit(10)).unwrap_or(0) as i64;
    let rest_up = frac.chars().nth(1).and_then(|c| c.to_digit(10)).unwrap_or(0) >= 5;
    if rest_up {
        d1 += 1;
        if d1 == 10 {
            d1 = 0;
            ip += 1;
        }
    }
    let sign = if neg && (ip != 0 || d1 != 0) { "-" } else { "" };
    if d1 == 0 {
        format!("{sign}{ip}")
    } else {
        format!("{sign}{ip}{dsep}{d1}")
    }
}

// ---------------------------------------------------------------- Ajustes da janela

/// O estado que `LoadSettings` poe nos controles e `SaveSettings` le de volta.
#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    /// 0..5 = modelos, 6 = Personalizado
    pub model: i32,
    pub w: Dec,
    pub h: Dec,
    pub top: Dec,
    pub left: Dec,
    pub gap_x: Dec,
    pub gap_y: Dec,
    pub cols: Dec,
    pub rows: Dec,
    /// 0 = A4, 1 = Carta
    pub paper: i32,
    pub off_x: Dec,
    pub off_y: Dec,
    pub pad: Dec,
    pub copies: Dec,
    pub start: Dec,
    /// como na caixa de texto (com `\r\n`)
    pub template: String,
    /// -1 = nada escolhido
    pub align: i32,
    pub bold_first: bool,
    pub vcenter: bool,
    pub fixed: bool,
    pub borders: bool,
    pub font: FontSpec,
}

/// Limites de cada caixa numerica (`Num(...)` em `BuildUi`): minimo, maximo, casas.
pub struct Limits {
    pub min: Dec,
    pub max: Dec,
    pub decimals: u32,
}

pub fn limits(key: &str) -> Limits {
    let l = |a: i64, b: i64, d: u32| Limits { min: Dec::from_int(a), max: Dec::from_int(b), decimals: d };
    match key {
        "h" | "w" => l(5, 300, 2),
        "top" | "left" => l(0, 100, 2),
        "gapy" | "gapx" => l(0, 50, 2),
        "rows" => l(1, 40, 0),
        "cols" => l(1, 20, 0),
        "copies" => l(1, 999, 0),
        "pad" => l(0, 20, 1),
        "start" => l(1, 400, 0),
        "offx" | "offy" => l(-30, 30, 2),
        _ => l(0, 0, 0),
    }
}

impl Default for Settings {
    /// Os controles logo depois de `BuildUi` (o valor inicial 0 sobe ate o minimo).
    fn default() -> Self {
        let z = |k: &str| Dec::ZERO.clamp_to(limits(k).min, limits(k).max);
        Settings {
            model: -1,
            w: z("w"),
            h: z("h"),
            top: z("top"),
            left: z("left"),
            gap_x: z("gapx"),
            gap_y: z("gapy"),
            cols: z("cols"),
            rows: z("rows"),
            paper: -1,
            off_x: z("offx"),
            off_y: z("offy"),
            pad: z("pad"),
            copies: z("copies"),
            start: z("start"),
            template: String::new(),
            align: -1,
            bold_first: false,
            vcenter: false,
            fixed: false,
            borders: true,
            font: FontSpec::default(),
        }
    }
}

impl Settings {
    /// `OnModelChanged` com um modelo pronto: copia as medidas para os campos.
    pub fn apply_preset(&mut self, m: &SheetModel) {
        self.w = Dec::from_f32(m.w);
        self.h = Dec::from_f32(m.h);
        self.top = Dec::from_f32(m.top);
        self.left = Dec::from_f32(m.left);
        self.gap_x = Dec::from_f32(m.gap_x);
        self.gap_y = Dec::from_f32(m.gap_y);
        self.cols = Dec::from_int(m.cols as i64);
        self.rows = Dec::from_int(m.rows as i64);
        self.paper = if m.page_h > 290.0 { 0 } else { 1 };
    }

    /// `CurrentModel()`.
    pub fn current_model(&self) -> SheetModel {
        let carta = self.paper == 1;
        SheetModel::new(
            crate::model::CUSTOM,
            if carta { 215.9 } else { 210.0 },
            if carta { 279.4 } else { 297.0 },
            self.top.to_f32(),
            self.left.to_f32(),
            self.w.to_f32(),
            self.h.to_f32(),
            self.gap_x.to_f32(),
            self.gap_y.to_f32(),
            self.cols.to_i32(),
            self.rows.to_i32(),
        )
    }

    /// `LoadSettings` sem a parte de abrir o arquivo. Devolve (arquivo, aba) a abrir.
    /// `font_ok` decide se a fonte lida existe (o C# ignora a fonte que falha).
    pub fn load(c: &[(String, String)], font_ok: impl Fn(&FontSpec) -> Option<FontSpec>) -> (Settings, Option<(String, Option<String>)>) {
        let mut s = Settings::default();
        let presets = SheetModel::presets();
        let mut model_idx = get(c, "model").and_then(parse_int_current).unwrap_or(0);
        if model_idx < 0 || model_idx >= presets.len() as i32 + 1 {
            model_idx = 0;
        }
        s.paper = 0;
        s.model = model_idx;
        if let Some(m) = presets.get(model_idx as usize) {
            s.apply_preset(m);
        }
        let num = |k: &str, def: Dec| get(c, k).and_then(|v| Dec::parse(v, '.', ',')).unwrap_or(def);
        let set = |k: &str, v: Dec| v.clamp_to(limits(k).min, limits(k).max);
        if presets.get(model_idx as usize).is_none() {
            s.w = set("w", num("w", Dec::from_int(99)));
            s.h = set("h", num("h", Dec::lit(381, 1)));
            s.top = set("top", num("top", Dec::lit(1515, 2)));
            s.left = set("left", num("left", Dec::lit(47, 1)));
            s.gap_x = set("gapx", num("gapx", Dec::lit(26, 1)));
            s.gap_y = set("gapy", num("gapy", Dec::ZERO));
            s.cols = set("cols", num("cols", Dec::from_int(2)));
            s.rows = set("rows", num("rows", Dec::from_int(7)));
            s.paper = if num("paper", Dec::ZERO) == Dec::from_int(1) { 1 } else { 0 };
        }
        s.off_x = set("offx", num("offx", Dec::ZERO));
        s.off_y = set("offy", num("offy", Dec::ZERO));
        s.pad = set("pad", num("pad", Dec::from_int(3)));
        s.copies = set("copies", num("copies", Dec::from_int(1)));
        s.template = get(c, "template").unwrap_or(DEFAULT_TEMPLATE).replace('\n', "\r\n");
        let align = num("align", Dec::ZERO).to_i32();
        s.align = if (-1..=2).contains(&align) { align } else { -1 };
        s.bold_first = num("boldfirst", Dec::from_int(1)) == Dec::from_int(1);
        s.vcenter = num("vcenter", Dec::from_int(1)) == Dec::from_int(1);
        if get(c, "fixed") == Some("1") {
            s.fixed = true;
        }
        if let Some(v) = get(c, "font") {
            if let Ok(f) = FontSpec::from_invariant(v) {
                if let Some(f) = font_ok(&f) {
                    s.font = f;
                }
            }
        }
        let file = get(c, "file").map(|f| (f.to_string(), get(c, "sheet").map(String::from)));
        (s, file)
    }

    /// `SaveSettings` sem a lista colada: o dicionario na ordem do C#.
    pub fn save(&self, file: Option<&str>, sheet: Option<&str>) -> Vec<(String, String)> {
        let mut c: Vec<(String, String)> = Vec::new();
        let mut put = |k: &str, v: String| c.push((k.to_string(), v));
        put("model", self.model.to_string());
        put("w", self.w.to_invariant());
        put("h", self.h.to_invariant());
        put("top", self.top.to_invariant());
        put("left", self.left.to_invariant());
        put("gapx", self.gap_x.to_invariant());
        put("gapy", self.gap_y.to_invariant());
        put("cols", self.cols.to_invariant());
        put("rows", self.rows.to_invariant());
        put("paper", self.paper.to_string());
        put("offx", self.off_x.to_invariant());
        put("offy", self.off_y.to_invariant());
        put("pad", self.pad.to_invariant());
        put("copies", self.copies.to_invariant());
        put("template", self.template.replace('\r', ""));
        put("align", self.align.to_string());
        put("boldfirst", if self.bold_first { "1" } else { "0" }.into());
        put("vcenter", if self.vcenter { "1" } else { "0" }.into());
        put("fixed", if self.fixed { "1" } else { "0" }.into());
        put("font", self.font.to_invariant());
        if let Some(f) = file {
            put("file", f.to_string());
        }
        if let Some(s) = sheet {
            put("sheet", s.to_string());
        }
        c
    }
}

/// `int.TryParse(v, out i)` (cultura atual, estilo Integer).
fn parse_int_current(v: &str) -> Option<i32> {
    let t = v.trim_matches(|c: char| matches!(c, ' ' | '\t' | '\n' | '\u{b}' | '\u{c}' | '\r'));
    let t = t.strip_prefix('+').filter(|r| !r.starts_with(['+', '-'])).unwrap_or(t);
    t.parse::<i32>().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defeito_da_barra_n_mantido() {
        let line = save_line("file", "C:\\novo");
        assert_eq!(line, "file=C:\\\\novo");
        assert_eq!(parse_line(&line).unwrap().1, "C:\\\novo");
        assert_eq!(parse_line("a=b=c").unwrap(), ("a".into(), "b=c".into()));
        assert!(parse_line("=x").is_none());
    }

    #[test]
    fn fonte() {
        let f = FontSpec::from_invariant("Arial, 20.25pt").unwrap();
        assert_eq!(f.size, 20.25);
        assert_eq!(f.to_invariant(), "Arial, 20.25pt");
        let f = FontSpec::from_invariant("Segoe UI, 9pt, style=Bold, Italic").unwrap();
        assert_eq!(f.style, BOLD | ITALIC);
        assert_eq!(f.to_invariant(), "Segoe UI, 9pt, style=Bold, Italic");
        assert_eq!(points_label(20.25, ','), "20,3");
        assert_eq!(points_label(11.0, ','), "11");
    }

    #[test]
    fn carrega_config_real_de_exemplo() {
        let c = load_from_bytes("\u{feff}model=0\nalign=1\ntemplate={A}\\n{B}\nfont=Arial, 20.25pt\n".as_bytes());
        let (s, file) = Settings::load(&c, |f| Some(f.clone()));
        assert_eq!(s.template, "{A}\r\n{B}");
        assert_eq!(s.align, 1);
        assert_eq!(s.w.to_invariant(), "99");
        assert_eq!(s.font.size, 20.25);
        assert!(file.is_none());
    }
}
