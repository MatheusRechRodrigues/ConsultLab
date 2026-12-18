//! Porte de `MainForm.Fill`: monta o texto de uma etiqueta a partir do modelo
//! (`{Campo}`), some com as linhas cujos campos estao todos vazios e limpa espacos.

use crate::dotnet::{eq_ordinal_ic, trim, NetRx};
use crate::table::Table;
use std::sync::OnceLock;

struct Rx {
    field: NetRx,
    blanks: NetRx,
    space_comma: NetRx,
}

fn rx() -> &'static Rx {
    static RX: OnceLock<Rx> = OnceLock::new();
    RX.get_or_init(|| Rx {
        field: NetRx::new(r"\{([^{}]+)\}", false),
        blanks: NetRx::new(r"[ \t]+", false),
        space_comma: NetRx::new(r"\s+,", false),
    })
}

/// `FieldRx.Matches(s)`: nomes dos campos (grupo 1), sem `Trim`.
pub fn field_names(s: &str) -> Vec<String> {
    rx().field.find_all(s).iter().map(|m| m.group(1).to_string()).collect()
}

/// `Fill(template, row)`; `row` e `None` no modo "texto fixo".
pub fn fill(template: &str, row: Option<(&Table, usize)>) -> String {
    let r = rx();
    let mut text = template.replace('\r', "");
    if let Some((t, i)) = row {
        let mut kept: Vec<&str> = Vec::new();
        for line in text.split('\n') {
            let ms = r.field.find_all(line);
            let mut any_value = ms.is_empty();
            for fm in &ms {
                let k = trim(fm.group(1));
                let mut known = false;
                for (ci, c) in t.columns.iter().enumerate() {
                    if eq_ordinal_ic(&c.name, k) {
                        known = true;
                        if !trim(&t.cell_text(i, ci)).is_empty() {
                            any_value = true;
                        }
                    }
                }
                if !known {
                    any_value = true;
                }
            }
            if any_value {
                kept.push(line);
            }
        }
        text = kept.join("\n");
        text = r.field.replace_with(&text, |m| {
            let key = trim(m.group(1));
            for (ci, c) in t.columns.iter().enumerate() {
                if eq_ordinal_ic(&c.name, key) {
                    return trim(&t.cell_text(i, ci)).to_string();
                }
            }
            m.group(0).to_string()
        });
    }
    let mut lines: Vec<String> = Vec::new();
    for raw in text.split('\n') {
        let l = r.blanks.replace(raw, " ");
        let l = trim(&l).to_string();
        let l = r.space_comma.replace(&l, ",");
        let l = l.trim_matches([' ', ',', '-', '/', '|']);
        if !l.is_empty() {
            lines.push(l.to_string());
        }
    }
    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::table::{Cell, Table};

    fn one_row(cols: &[&str], vals: &[&str]) -> Table {
        let mut t = Table::with_print_column();
        for c in cols {
            t.add_text_column(c);
        }
        let mut row = vec![Cell::Bool(true)];
        row.extend(vals.iter().map(|v| Cell::Str(v.to_string())));
        t.rows.push(row);
        t
    }

    #[test]
    fn linha_sem_valor_some() {
        let t = one_row(&["Empresa", "CEP"], &["ACME", ""]);
        assert_eq!(fill("{Empresa}\r\nCEP {CEP}", Some((&t, 0))), "ACME");
    }

    #[test]
    fn campo_desconhecido_fica() {
        let t = one_row(&["Empresa"], &["ACME"]);
        assert_eq!(fill("{empresa} {X} ,", Some((&t, 0))), "ACME {X}");
    }

    #[test]
    fn coluna_imprimir_vira_true() {
        let t = one_row(&["Empresa"], &["A"]);
        assert_eq!(fill("{Imprimir}", Some((&t, 0))), "True");
    }

    #[test]
    fn texto_fixo() {
        assert_eq!(fill("  Ola ,  mundo -\n\n|x|", None), "Ola, mundo\nx");
    }
}
