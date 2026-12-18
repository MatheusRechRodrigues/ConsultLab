//! Porte de `AddressParser.cs`: separa enderecos colados em campos.
//! Mantem o comportamento do C# campo a campo, inclusive os defeitos conhecidos.

use crate::dotnet::{b, culture_starts_with_char, is_blank, len16, trim, NetRx, D, END, ND};
use std::sync::OnceLock;

/// `AddressRecord`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AddressRecord {
    pub categoria: String,
    pub empresa: String,
    pub rua: String,
    pub numero: String,
    pub complemento: String,
    pub bairro: String,
    pub cidade: String,
    pub uf: String,
    pub cep: String,
    pub telefone: String,
    pub original: String,
}

impl AddressRecord {
    /// Campos na ordem de `COLUMNS`.
    pub fn fields(&self) -> [&str; 11] {
        [
            &self.categoria,
            &self.empresa,
            &self.rua,
            &self.numero,
            &self.complemento,
            &self.bairro,
            &self.cidade,
            &self.uf,
            &self.cep,
            &self.telefone,
            &self.original,
        ]
    }
}

/// `AddressParser.Columns`.
pub const COLUMNS: [&str; 11] = [
    "Categoria",
    "Empresa",
    "Rua",
    "Número",
    "Complemento",
    "Bairro",
    "Cidade",
    "UF",
    "CEP",
    "Telefone",
    "Endereço original",
];

const STREET_ALTS: &str = r"(r\.|rua|av\.?|avenida|rod\.?|rodovia|al\.|alameda|tv\.|travessa|estr\.|estrada|pç\.|pça\.?|praça|largo|lgo\.|br[- ]\d|pr[- ]\d|sc[- ]\d|sp[- ]\d|linha|via|viela|servidão|quadra|q\.)";

struct Rx {
    cep: NetRx,
    uf: NetRx,
    street_start: NetRx,
    uf_end: NetRx,
    phone_src: String,
    clean_hash: NetRx,
    clean_bullet: NetRx,
    clean_obs: NetRx,
    clean_paren: NetRx,
    spaces: NetRx,
    noise_word: NetRx,
    noise_reviews: NetRx,
    noise_rating: NetRx,
    noise_digits: NetRx,
    cat_count: NetRx,
    tel: NetRx,
    tab_phone: NetRx,
    name_street: NetRx,
    cep_word: NetRx,
    comma_comma: NetRx,
    upper2: NetRx,
    street_num: NetRx,
    road: NetRx,
    starts_digit: NetRx,
    number_seg: NetRx,
    number_prefix: NetRx,
}

fn street_start_src() -> String {
    // (?=[\s\d,]|$)
    let alts = STREET_ALTS.replace(r"\d", D);
    format!(r"{alts}(?=[\s{D},]|{END})")
}

fn rx() -> &'static Rx {
    static RX: OnceLock<Rx> = OnceLock::new();
    RX.get_or_init(|| {
        let bb = b();
        let phone_src = format!(r"\(?{D}{{2}}\)?\s?{D}{{4,5}}-?{D}{{4}}");
        let ss = street_start_src();
        Rx {
            cep: NetRx::new(&format!(r"{bb}({D}{{5}})-?({D}{{3}}){bb}"), false),
            uf: NetRx::new(&format!(r"^(.*?)\s*[-–/]\s*([A-Z]{{2}}){END}"), false),
            street_start: NetRx::new(&format!("^{ss}"), true),
            uf_end: NetRx::new(&format!(r"\s[-–]\s[A-Z]{{2}}(,|{END}|\s)"), false),
            clean_hash: NetRx::new(r"^#+\s*", false),
            clean_bullet: NetRx::new(&format!(r"^({D}+[\.\)]|[-*•])\s+"), false),
            clean_obs: NetRx::new(r"\*\([^)]*\)\*", false),
            clean_paren: NetRx::new(r"\s*\((cep|sem|n[aã]o)[^)]*\)", true),
            spaces: NetRx::new(r"\s+", false),
            noise_word: NetRx::new(
                &format!(r"^(nota|tel\.?|telefone|fonte|critério|aberto|fechado|fecha|abre|horário|site|rotas|ligar|salvar|compartilhar){bb}"),
                true,
            ),
            noise_reviews: NetRx::new(r"avalia[çc][õo]es?|avalia[çc][ãa]o", true),
            noise_rating: NetRx::new(&format!(r"^{D}[,.]{D}(\s*\({D}+\))?{END}"), false),
            noise_digits: NetRx::new(&format!(r"^[{D}\s()+-]+{END}"), false),
            cat_count: NetRx::new(&format!(r"\s*\({D}+\)\s*{END}"), false),
            tel: NetRx::new(&format!(r"tel(efone)?\.?:?\s*({phone_src})"), true),
            tab_phone: NetRx::new(&format!(r"^\+?[{D}\s()-]{{8,}}{END}"), false),
            // StreetStartRx.ToString().TrimStart('^') dentro de outro padrao
            name_street: NetRx::new(&format!(r"^([^,]+?)\s*[,–-]\s*({ss}.*){END}"), true),
            cep_word: NetRx::new(&format!(r"{bb}cep:?\s*"), true),
            comma_comma: NetRx::new(r"\s*,\s*,", false),
            upper2: NetRx::new(&format!(r"^[A-Z]{{2}}{END}"), false),
            street_num: NetRx::new(&format!(r"^(.*?{ND})\s+({D}+[A-Za-z]?){END}"), false),
            road: NetRx::new(&format!(r"^(br|pr|sc|sp|rs|ms)[- ]{D}+{END}"), true),
            starts_digit: NetRx::new(&format!("^{D}"), false),
            number_seg: NetRx::new(&format!(r"^({D}+[a-z]?|s/?n|s/?n|km\s*{D}+.*){END}"), true),
            number_prefix: NetRx::new(&format!(r"^({D}+[A-Za-z]?)\s+(.+){END}"), false),
            phone_src,
        }
    })
}

/// `Clean`.
fn clean(s: &str) -> String {
    let r = rx();
    let s = s.replace('\u{a0}', " ");
    let s = trim(&s).to_string();
    let s = r.clean_hash.replace(&s, "");
    let s = r.clean_bullet.replace(&s, "");
    let s = r.clean_obs.replace(&s, "");
    let s = s.replace("**", "").replace("__", "");
    let s = r.clean_paren.replace(&s, "");
    let s = r.spaces.replace(&s, " ");
    let s = trim(&s).trim_matches('*');
    trim(s).to_string()
}

/// `LooksLikeAddress`.
pub fn looks_like_address(s: &str) -> bool {
    let r = rx();
    if is_blank(s) {
        return false;
    }
    if r.cep.is_match(s) {
        return true;
    }
    if r.street_start.is_match(s) && (s.contains(',') || s.contains(" - ")) {
        return true;
    }
    if r.uf_end.is_match(s) && (s.contains(',') || r.street_start.is_match(s)) {
        return true;
    }
    false
}

/// `IsNoise` (o primeiro argumento do C# nao e usado).
fn is_noise(s: &str) -> bool {
    let r = rx();
    s.is_empty()
        || r.noise_word.is_match(s)
        || r.noise_reviews.is_match(s)
        || r.noise_rating.is_match(s)
        || r.noise_digits.is_match(s)
}

/// `s.StartsWith("Nota", StringComparison.OrdinalIgnoreCase)`.
fn starts_with_nota_ic(s: &str) -> bool {
    let mut it = s.chars();
    "nota".chars().all(|p| it.next().is_some_and(|c| c.to_ascii_lowercase() == p))
}

/// `Parse(text, out ignored)`: devolve os registros e quantos trechos foram ignorados.
pub fn parse(text: &str) -> (Vec<AddressRecord>, i32) {
    let r = rx();
    let mut ign = 0i32;
    let mut list: Vec<AddressRecord> = Vec::new();
    let mut category = String::new();
    let mut cur: Option<AddressRecord> = None;
    let mut pending: Vec<String> = Vec::new();

    fn close(
        cur: &mut Option<AddressRecord>,
        pending: &mut Vec<String>,
        list: &mut Vec<AddressRecord>,
        ign: &mut i32,
    ) {
        if let Some(c) = cur.take() {
            list.push(c);
        } else if !pending.is_empty() {
            *ign += 1;
        }
        pending.clear();
    }

    let text = text.replace('\r', "");
    for raw_line in text.split('\n') {
        let raw = trim(raw_line);
        if raw.is_empty() {
            close(&mut cur, &mut pending, &mut list, &mut ign);
            continue;
        }
        if culture_starts_with_char(raw, '#') {
            close(&mut cur, &mut pending, &mut list, &mut ign);
            category = r.cat_count.replace(&clean(raw), "");
            continue;
        }

        let s = clean(raw);
        if let Some(m) = r.tel.find(raw) {
            if let Some(c) = cur.as_mut() {
                if c.telefone.is_empty() {
                    c.telefone = m.group(2).to_string();
                }
            }
        }

        if raw.contains('\t') {
            close(&mut cur, &mut pending, &mut list, &mut ign);
            let parts: Vec<String> = raw.split('\t').map(clean).filter(|p| !p.is_empty()).collect();
            let addr: Vec<&str> = parts.iter().map(String::as_str).filter(|p| looks_like_address(p)).collect();
            if addr.is_empty() {
                ign += 1;
                continue;
            }
            let mut rec = from_address(&addr.join(", "));
            rec.empresa = parts
                .iter()
                .find(|p| !looks_like_address(p) && !is_noise(p))
                .cloned()
                .unwrap_or_default();
            rec.categoria = category.clone();
            rec.telefone = parts.iter().find(|p| r.tab_phone.is_match(p)).cloned().unwrap_or_default();
            list.push(rec);
            continue;
        }

        let mut addr_candidate = s.clone();
        if s.contains('·') {
            if let Some(piece) = s.split('·').map(trim).find(|p| looks_like_address(p)) {
                addr_candidate = piece.to_string();
            }
        }

        if looks_like_address(&addr_candidate) && !starts_with_nota_ic(&s) {
            if cur.is_some() {
                close(&mut cur, &mut pending, &mut list, &mut ign);
            }
            let mut c = from_address(&addr_candidate);
            c.categoria = category.clone();
            if pending.is_empty() {
                if let Some(m) = r.name_street.find(&addr_candidate) {
                    if !r.street_start.is_match(&addr_candidate) {
                        c = from_address(m.group(2));
                        c.categoria = category.clone();
                        c.empresa = trim(m.group(1)).to_string();
                    }
                }
            }
            if let Some(first) = pending.first() {
                c.empresa = first.clone();
            }
            cur = Some(c);
            pending.clear();
            continue;
        }
        if is_noise(&s) {
            continue;
        }

        if cur.is_some() {
            close(&mut cur, &mut pending, &mut list, &mut ign);
        }
        if !pending.is_empty() {
            ign += 1;
        }
        pending.clear();
        pending.push(s);
    }
    close(&mut cur, &mut pending, &mut list, &mut ign);
    (list, ign)
}

fn split_trim<'a>(s: &'a str, sep: &str) -> Vec<&'a str> {
    s.split(sep).map(trim).collect()
}

/// `FromAddress`: "R. Paraguai, 1135 - Sl 04 - Centro, Cascavel - PR, 85805-017".
pub fn from_address(addr: &str) -> AddressRecord {
    let r = rx();
    let mut rec = AddressRecord { original: addr.to_string(), ..Default::default() };
    let mut s = clean(addr).trim_end_matches([',', ' ']).to_string();
    if let Some(m) = r.cep.find(&s) {
        rec.cep = format!("{}-{}", m.group(1), m.group(2));
        let joined = format!("{}{}", &s[..m.start()], &s[m.end()..]);
        let t = r.cep_word.replace(&joined, "");
        let t = r.comma_comma.replace(&t, ",");
        s = trim(&t).trim_matches([',', '-', ' ']).to_string();
    }
    let mut parts: Vec<String> = s.split(',').map(trim).filter(|p| !p.is_empty()).map(String::from).collect();

    let mut i = parts.len() as isize - 1;
    while i >= 0 {
        let iu = i as usize;
        if let Some(m) = r.uf.find(&parts[iu]) {
            rec.uf = m.group(2).to_string();
            let mut city = trim(m.group(1)).to_string();
            let mut iu = iu;
            if let Some(dash) = city.rfind(" - ") {
                if dash > 0 && iu > 0 {
                    let before = city[..dash].to_string();
                    city = city[dash + 3..].to_string();
                    parts.insert(iu, before);
                    iu += 1;
                }
            }
            rec.cidade = city;
            parts.truncate(iu);
            break;
        }
        if len16(&parts[iu]) == 2 && r.upper2.is_match(&parts[iu]) {
            rec.uf = parts[iu].clone();
            if iu > 0 {
                rec.cidade = parts[iu - 1].clone();
                parts.truncate(iu - 1);
            } else {
                parts.remove(iu);
            }
            break;
        }
        i -= 1;
    }

    if parts.is_empty() {
        return rec;
    }
    let mut street = parts[0].clone();
    let mut rest = parts[1..].join(", ");
    if rest.is_empty() && street.contains(" - ") {
        // INFALLIBLE: contains(" - ") acabou de garantir que existe.
        let d = street.find(" - ").unwrap_or(0);
        rest = street[d + 3..].to_string();
        street.truncate(d);
        rec.rua = street;
        let segs0 = split_trim(&rest, " - ");
        rec.bairro = segs0.last().copied().unwrap_or("").to_string();
        if segs0.len() > 1 {
            rec.complemento = segs0[..segs0.len() - 1].join(" - ");
        }
        return rec;
    }
    if let Some(sn) = r.street_num.find(&street) {
        if !r.road.is_match(&street) && (rest.is_empty() || !r.starts_digit.is_match(&rest)) {
            let num = sn.group(2).to_string();
            let st = trim(sn.group(1)).to_string();
            rest = if rest.is_empty() { num } else { format!("{num} - {rest}") };
            street = st;
        }
    }
    rec.rua = street;
    let mut segs: Vec<String> = split_trim(&rest, " - ").into_iter().filter(|x| !x.is_empty()).map(String::from).collect();
    if segs.is_empty() {
        return rec;
    }
    if r.number_seg.is_match(&segs[0]) {
        rec.numero = segs.remove(0);
    } else if let Some(nm) = r.number_prefix.find(&segs[0]) {
        rec.numero = nm.group(1).to_string();
        let rest0 = nm.group(2).to_string();
        segs[0] = rest0;
    }
    if let Some(last) = segs.pop() {
        rec.bairro = last;
    }
    rec.complemento = segs.join(" - ");
    rec
}

/// O padrao de telefone (para quem precisa dele fora daqui).
pub fn phone_pattern() -> &'static str {
    &rx().phone_src
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exemplo_do_comentario() {
        let r = from_address("R. Paraguai, 1135 - Sl 04 - Centro, Cascavel - PR, 85805-017");
        assert_eq!(r.rua, "R. Paraguai");
        assert_eq!(r.numero, "1135");
        assert_eq!(r.complemento, "Sl 04");
        assert_eq!(r.bairro, "Centro");
        assert_eq!(r.cidade, "Cascavel");
        assert_eq!(r.uf, "PR");
        assert_eq!(r.cep, "85805-017");
    }

    #[test]
    fn bloco_do_maps() {
        let (recs, ign) = parse("## Bares (2)\n\n1. **Bar X**\n   R. A, 10 - Centro, Cascavel - PR, 85801-000\n   Nota 4,5 · Tel. (45) 3038-6162\n\nSo um nome\n");
        assert_eq!(ign, 1);
        assert_eq!(recs.len(), 1);
        assert_eq!(recs[0].categoria, "Bares");
        assert_eq!(recs[0].empresa, "Bar X");
        assert_eq!(recs[0].telefone, "(45) 3038-6162");
    }

    #[test]
    fn padroes_compilam() {
        let _ = rx();
        assert!(looks_like_address("Rua X, 10"));
        assert!(!looks_like_address("   "));
    }
}
