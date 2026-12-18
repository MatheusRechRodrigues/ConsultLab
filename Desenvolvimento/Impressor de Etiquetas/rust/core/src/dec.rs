//! `decimal` do .NET, so o que os campos numericos (`NumericUpDown`) usam:
//! valor = m / 10^s, guardando a escala (o C# grava "38.1", "99", "15.15").

use std::cmp::Ordering;

#[derive(Clone, Copy, Debug)]
pub struct Dec {
    m: i128,
    s: u32,
}

fn p10(s: u32) -> i128 {
    10i128.pow(s)
}

impl PartialEq for Dec {
    fn eq(&self, o: &Dec) -> bool {
        self.cmp(o) == Ordering::Equal
    }
}
impl Eq for Dec {}
impl PartialOrd for Dec {
    fn partial_cmp(&self, o: &Dec) -> Option<Ordering> {
        Some(self.cmp(o))
    }
}
impl Ord for Dec {
    fn cmp(&self, o: &Dec) -> Ordering {
        let s = self.s.max(o.s);
        (self.m * p10(s - self.s)).cmp(&(o.m * p10(s - o.s)))
    }
}

impl Dec {
    pub const ZERO: Dec = Dec { m: 0, s: 0 };

    pub fn from_int(v: i64) -> Dec {
        Dec { m: v as i128, s: 0 }
    }

    /// Literal como `15.15m`.
    pub fn lit(m: i64, s: u32) -> Dec {
        Dec { m: m as i128, s }
    }

    /// `(decimal)floatValue`: 7 digitos significativos, sem zeros a direita.
    pub fn from_f32(v: f32) -> Dec {
        if v == 0.0 || !v.is_finite() {
            return Dec::ZERO;
        }
        let e = format!("{:.6e}", v);
        let (mant, exp) = e.split_once('e').unwrap_or((&e, "0"));
        let exp: i32 = exp.parse().unwrap_or(0);
        let neg = mant.starts_with('-');
        let digits: String = mant.chars().filter(char::is_ascii_digit).collect();
        let mut m: i128 = digits.parse().unwrap_or(0);
        // valor = m * 10^(exp-6)
        let mut sc: i32 = 6 - exp;
        while sc < 0 {
            m *= 10;
            sc += 1;
        }
        while sc > 0 && m % 10 == 0 {
            m /= 10;
            sc -= 1;
        }
        Dec { m: if neg { -m } else { m }, s: sc as u32 }
    }

    pub fn to_f64(self) -> f64 {
        self.m as f64 / p10(self.s) as f64
    }

    /// `(float)decimalValue`.
    pub fn to_f32(self) -> f32 {
        self.to_f64() as f32
    }

    /// `(int)decimalValue` (trunca).
    pub fn to_i32(self) -> i32 {
        (self.m / p10(self.s)) as i32
    }

    pub fn add(self, o: Dec) -> Dec {
        let s = self.s.max(o.s);
        Dec { m: self.m * p10(s - self.s) + o.m * p10(s - o.s), s }
    }

    pub fn neg(self) -> Dec {
        Dec { m: -self.m, s: self.s }
    }

    pub fn clamp_to(self, lo: Dec, hi: Dec) -> Dec {
        if self < lo {
            lo
        } else if self > hi {
            hi
        } else {
            self
        }
    }

    /// `ToString(CultureInfo.InvariantCulture)`: mantem a escala ("2.50").
    pub fn to_invariant(self) -> String {
        self.fixed(self.s, '.', None)
    }

    fn fixed(self, decimals: u32, dsep: char, gsep: Option<char>) -> String {
        // arredonda "longe do zero" no meio, como o .NET faz com decimal
        let mut m = self.m;
        let mut s = self.s;
        if s > decimals {
            let d = p10(s - decimals);
            let q = m / d;
            let r = (m % d).abs();
            m = if r * 2 >= d { q + m.signum() } else { q };
            s = decimals;
        }
        let m = m * p10(decimals - s);
        let neg = m < 0;
        let digits = m.abs().to_string();
        let digits = if digits.len() <= decimals as usize {
            format!("{}{}", "0".repeat(decimals as usize + 1 - digits.len()), digits)
        } else {
            digits
        };
        let (int, frac) = digits.split_at(digits.len() - decimals as usize);
        let mut int_s = String::new();
        if let Some(g) = gsep {
            for (i, ch) in int.chars().enumerate() {
                if i > 0 && (int.len() - i) % 3 == 0 {
                    int_s.push(g);
                }
                int_s.push(ch);
            }
        } else {
            int_s.push_str(int);
        }
        let mut out = String::new();
        if neg && (int.chars().any(|c| c != '0') || frac.chars().any(|c| c != '0')) {
            out.push('-');
        }
        out.push_str(&int_s);
        if decimals > 0 {
            out.push(dsep);
            out.push_str(frac);
        }
        out
    }

    /// `ToString("N" + casas)` com os separadores da cultura (o que a caixa numerica mostra).
    pub fn to_n(self, decimals: u32, dsep: char, gsep: char) -> String {
        self.fixed(decimals, dsep, Some(gsep))
    }

    /// `decimal.TryParse(s, NumberStyles.Number, cultura)`: espacos, sinal na frente
    /// ou atras, separador de milhar na parte inteira, um separador decimal.
    pub fn parse(s: &str, dsep: char, gsep: char) -> Option<Dec> {
        let t = s.trim_matches(|c: char| matches!(c, ' ' | '\t' | '\n' | '\u{b}' | '\u{c}' | '\r'));
        let (t, neg) = if let Some(r) = t.strip_prefix('-') {
            (r, true)
        } else if let Some(r) = t.strip_prefix('+') {
            (r, false)
        } else if let Some(r) = t.strip_suffix('-') {
            (r, true)
        } else if let Some(r) = t.strip_suffix('+') {
            (r, false)
        } else {
            (t, false)
        };
        let mut m: i128 = 0;
        let mut sc: u32 = 0;
        let mut seen_dot = false;
        let mut digits = 0;
        let mut first = true;
        for ch in t.chars() {
            if ch.is_ascii_digit() {
                if digits < 29 {
                    m = m * 10 + (ch as i128 - '0' as i128);
                    if seen_dot {
                        sc += 1;
                    }
                    digits += 1;
                }
            } else if ch == dsep && !seen_dot {
                seen_dot = true;
            } else if ch == gsep && !seen_dot && !first {
            } else {
                return None;
            }
            first = false;
        }
        if digits == 0 {
            return None;
        }
        Some(Dec { m: if neg { -m } else { m }, s: sc })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn float_para_decimal() {
        assert_eq!(Dec::from_f32(15.15).to_invariant(), "15.15");
        assert_eq!(Dec::from_f32(99.0).to_invariant(), "99");
        assert_eq!(Dec::from_f32(38.1).to_invariant(), "38.1");
        assert_eq!(Dec::from_f32(0.0).to_invariant(), "0");
    }

    #[test]
    fn soma_e_texto() {
        let v = Dec::parse("38.1", '.', ',').unwrap().add(Dec::lit(1, 1));
        assert_eq!(v.to_invariant(), "38.2");
        assert_eq!(Dec::parse("15,155", ',', '.').unwrap().to_n(2, ',', '.'), "15,16");
        assert_eq!(Dec::parse("1.000,5", ',', '.').unwrap().to_invariant(), "1000.5");
        assert_eq!(Dec::lit(-5, 1).to_n(2, ',', '.'), "-0,50");
    }
}
