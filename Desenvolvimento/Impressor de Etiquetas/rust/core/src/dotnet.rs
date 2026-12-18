//! Pequenas pecas que imitam o .NET Framework onde o Rust se comporta diferente.
//!
//! - `NetRx`: regex com as regras do `System.Text.RegularExpressions` usadas pelo app.
//!   Com `RegexOptions.IgnoreCase` o .NET baixa a caixa da entrada, caractere a caractere
//!   (um caractere vira sempre um caractere), e compara com o padrao ja em minusculas.
//!   Fazemos o mesmo: a entrada e "dobrada" e as posicoes voltam para o texto original.
//! - `\b`, `\d`, `$`: escritos por extenso (constantes abaixo), porque o `\w` do .NET
//!   Framework e `[\p{L}\p{Mn}\p{Nd}\p{Pc}]` (+ ZWJ/ZWNJ no `\b`) e o regex trabalha
//!   em UTF-16 (caracteres fora do BMP nunca sao digito nem letra).

use fancy_regex::{Regex, RegexBuilder};

/// Digito do .NET (`\d`): categoria Nd, so no BMP.
pub const D: &str = r"[\p{Nd}&&\x{0}-\x{FFFF}]";
/// Nao-digito (`\D`).
pub const ND: &str = r"[^\p{Nd}--[\x{10000}-\x{10FFFF}]]";
/// Caractere de palavra do `\b` do .NET Framework.
const W: &str = r"[\p{L}\p{Mn}\p{Nd}\p{Pc}\x{200C}\x{200D}&&\x{0}-\x{FFFF}]";

/// `\b` do .NET.
pub fn b() -> String {
    format!("(?:(?<={W})(?!{W})|(?<!{W})(?={W}))")
}

/// `$` do .NET sem Multiline: fim do texto ou antes de um `\n` final.
pub const END: &str = r"(?=\n?\z)";

pub struct NetRx {
    re: Regex,
    ignore_case: bool,
}

/// Uma ocorrencia: posicoes (em bytes) no texto original de cada grupo.
pub struct NetMatch<'t> {
    text: &'t str,
    groups: Vec<Option<(usize, usize)>>,
}

impl<'t> NetMatch<'t> {
    pub fn group(&self, i: usize) -> &'t str {
        match self.groups.get(i).copied().flatten() {
            Some((a, z)) => &self.text[a..z],
            None => "",
        }
    }
    pub fn start(&self) -> usize {
        self.groups[0].map(|g| g.0).unwrap_or(0)
    }
    pub fn end(&self) -> usize {
        self.groups[0].map(|g| g.1).unwrap_or(0)
    }
}

/// Minuscula de um caractere como o .NET faz no regex: sempre 1 para 1, so no BMP.
pub fn net_lower(c: char) -> char {
    if (c as u32) > 0xFFFF {
        return c;
    }
    if c == '\u{130}' {
        return 'i';
    }
    let mut it = c.to_lowercase();
    match (it.next(), it.next()) {
        (Some(l), None) => l,
        _ => c,
    }
}

/// Texto em minusculas + mapa de posicao (bytes do texto dobrado -> bytes do original).
struct Folded {
    text: String,
    to_orig: Vec<usize>,
}

fn fold(s: &str) -> Folded {
    let mut text = String::with_capacity(s.len());
    let mut to_orig = Vec::with_capacity(s.len() + 1);
    for (i, c) in s.char_indices() {
        let l = net_lower(c);
        for _ in 0..l.len_utf8() {
            to_orig.push(i);
        }
        text.push(l);
    }
    to_orig.push(s.len());
    Folded { text, to_orig }
}

impl NetRx {
    /// `pattern` ja escrito em minusculas quando `ignore_case` (como o .NET deixa o padrao).
    pub fn new(pattern: &str, ignore_case: bool) -> NetRx {
        // INFALLIBLE: os padroes sao constantes deste programa e compilam (ha teste).
        let re = RegexBuilder::new(pattern)
            .backtrack_limit(usize::MAX)
            .build()
            .unwrap_or_else(|e| panic!("regex invalida {pattern}: {e}"));
        NetRx { re, ignore_case }
    }

    fn all<'t>(&self, s: &'t str, only_first: bool) -> Vec<NetMatch<'t>> {
        let folded;
        let (hay, map): (&str, Option<&Vec<usize>>) = if self.ignore_case {
            folded = fold(s);
            (&folded.text, Some(&folded.to_orig))
        } else {
            (s, None)
        };
        let conv = |p: usize| match map {
            Some(m) => m[p],
            None => p,
        };
        let mut out = Vec::new();
        let mut pos = 0;
        while pos <= hay.len() {
            // Sem limite de retrocesso o fancy-regex nao devolve erro de execucao.
            let caps = match self.re.captures_from_pos(hay, pos) {
                Ok(Some(c)) => c,
                _ => break,
            };
            let groups: Vec<Option<(usize, usize)>> = (0..caps.len())
                .map(|i| caps.get(i).map(|m| (conv(m.start()), conv(m.end()))))
                .collect();
            let (ms, me) = {
                let m0 = caps.get(0).map(|m| (m.start(), m.end())).unwrap_or((pos, pos));
                (m0.0, m0.1)
            };
            out.push(NetMatch { text: s, groups });
            if only_first {
                break;
            }
            pos = if me == ms {
                // vazio: avanca um caractere, como o .NET
                match hay[me..].chars().next() {
                    Some(c) => me + c.len_utf8(),
                    None => hay.len() + 1,
                }
            } else {
                me
            };
        }
        out
    }

    pub fn is_match(&self, s: &str) -> bool {
        !self.all(s, true).is_empty()
    }

    pub fn find<'t>(&self, s: &'t str) -> Option<NetMatch<'t>> {
        self.all(s, true).into_iter().next()
    }

    pub fn find_all<'t>(&self, s: &'t str) -> Vec<NetMatch<'t>> {
        self.all(s, false)
    }

    /// `Regex.Replace(s, pattern, literal)`.
    pub fn replace(&self, s: &str, rep: &str) -> String {
        self.replace_with(s, |_| rep.to_string())
    }

    /// `Regex.Replace(s, pattern, MatchEvaluator)`.
    pub fn replace_with(&self, s: &str, mut f: impl FnMut(&NetMatch) -> String) -> String {
        let ms = self.all(s, false);
        if ms.is_empty() {
            return s.to_string();
        }
        let mut out = String::with_capacity(s.len());
        let mut last = 0;
        for m in &ms {
            out.push_str(&s[last..m.start()]);
            out.push_str(&f(m));
            last = m.end();
        }
        out.push_str(&s[last..]);
        out
    }
}

/// `string.Trim()`: espacos em branco do Unicode (mesmo conjunto do `char.IsWhiteSpace`).
pub fn trim(s: &str) -> &str {
    s.trim_matches(char::is_whitespace)
}

/// `string.IsNullOrWhiteSpace`.
pub fn is_blank(s: &str) -> bool {
    s.chars().all(char::is_whitespace)
}

/// Tamanho em unidades UTF-16 (`string.Length`).
pub fn len16(s: &str) -> usize {
    s.encode_utf16().count()
}

/// Maiuscula usada pelo `OrdinalIgnoreCase` do .NET Framework (invariante, 1 para 1;
/// nunca leva `ı` nem `ſ` para ASCII).
fn ordinal_upper(c: char) -> char {
    if c == '\u{131}' || c == '\u{17F}' || (c as u32) > 0xFFFF {
        return c;
    }
    let mut it = c.to_uppercase();
    match (it.next(), it.next()) {
        (Some(u), None) => u,
        _ => c,
    }
}

/// `string.Equals(a, b, StringComparison.OrdinalIgnoreCase)`.
pub fn eq_ordinal_ic(a: &str, b: &str) -> bool {
    let mut x = a.chars();
    let mut y = b.chars();
    loop {
        match (x.next(), y.next()) {
            (None, None) => return true,
            (Some(p), Some(q)) => {
                if p != q && ordinal_upper(p) != ordinal_upper(q) {
                    return false;
                }
            }
            _ => return false,
        }
    }
}

/// Caracteres que a comparacao com cultura do Windows (NLS) ignora: um `StartsWith("#")`
/// com cultura pula esses antes de olhar o `#`. Lista medida no .NET Framework desta
/// maquina (ver `ref/Harness.cs`, funcao `Ignorables`).
pub fn culture_ignorable(c: char) -> bool {
    crate::ignorables::IGNORABLE
        .binary_search_by(|&(a, z)| {
            if (c as u32) < a {
                std::cmp::Ordering::Greater
            } else if (c as u32) > z {
                std::cmp::Ordering::Less
            } else {
                std::cmp::Ordering::Equal
            }
        })
        .is_ok()
}

/// `s.StartsWith(prefixo_de_um_caractere)` com a cultura atual.
pub fn culture_starts_with_char(s: &str, p: char) -> bool {
    for c in s.chars() {
        if c == p {
            return true;
        }
        if !culture_ignorable(c) {
            return false;
        }
    }
    false
}

/// `Convert.ToString(float)` / `float.ToString(CultureInfo.InvariantCulture)` do .NET
/// Framework: formato "G" com 7 digitos significativos.
pub fn g_format(v: f64, digits: usize, decimal_sep: char) -> String {
    if v.is_nan() {
        return "NaN".into();
    }
    if v.is_infinite() {
        return if v > 0.0 { "Infinity".into() } else { "-Infinity".into() };
    }
    if v == 0.0 {
        return "0".into();
    }
    let sci = format!("{:.*e}", digits - 1, v);
    let (mant, exp) = sci.split_once('e').unwrap_or((&sci, "0"));
    let exp: i32 = exp.parse().unwrap_or(0);
    let neg = mant.starts_with('-');
    let ds: String = mant.chars().filter(|c| c.is_ascii_digit()).collect();
    let ds = ds.trim_end_matches('0');
    let ds = if ds.is_empty() { "0" } else { ds };
    let mut out = String::new();
    if neg {
        out.push('-');
    }
    if exp >= digits as i32 || exp < -4 {
        out.push_str(&ds[..1]);
        if ds.len() > 1 {
            out.push(decimal_sep);
            out.push_str(&ds[1..]);
        }
        out.push('E');
        out.push(if exp < 0 { '-' } else { '+' });
        out.push_str(&format!("{:02}", exp.abs()));
    } else if exp < 0 {
        out.push('0');
        out.push(decimal_sep);
        for _ in 0..(-exp - 1) {
            out.push('0');
        }
        out.push_str(ds);
    } else {
        let e = exp as usize;
        if ds.len() <= e + 1 {
            out.push_str(ds);
            for _ in ds.len()..=e {
                out.push('0');
            }
        } else {
            out.push_str(&ds[..=e]);
            out.push(decimal_sep);
            out.push_str(&ds[e + 1..]);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ignore_case_maps_positions_back() {
        let r = NetRx::new(r"\s*\((cep|sem|n[aã]o)[^)]*\)", true);
        assert_eq!(r.replace("Rua X (NÃO tem) fim", ""), "Rua X fim");
        let r = NetRx::new(r"^(r\.|rua)(?=[\s,]|\z)", true);
        assert!(r.is_match("RUA Paraná"));
        assert!(r.is_match("\u{130}x") == false);
    }

    #[test]
    fn net_word_boundary() {
        let r = NetRx::new(&format!("{}cep", b()), true);
        assert!(r.is_match("x CEP 1"));
        assert!(!r.is_match("xcep"));
    }

    #[test]
    fn g_format_like_dotnet() {
        assert_eq!(g_format(20.25, 7, '.'), "20.25");
        assert_eq!(g_format(1234.5, 15, ','), "1234,5");
        assert_eq!(g_format(12345678901234567.0, 15, ','), "1,23456789012346E+16");
        assert_eq!(g_format(0.0001, 15, ','), "0,0001");
        assert_eq!(g_format(0.00001, 15, ','), "1E-05");
        assert_eq!(g_format(85819550.0, 15, ','), "85819550");
        assert_eq!(g_format(0.1 + 0.2, 15, ','), "0,3");
    }

    #[test]
    fn ordinal_ignore_case() {
        assert!(eq_ordinal_ic("Número", "NÚMERO"));
        assert!(!eq_ordinal_ic("ı", "I"));
        assert!(!eq_ordinal_ic("Número", "Numero"));
    }
}
