//! Compara o porte com o C# ORIGINAL: cada linha de `*.expected.jsonl` foi gerada pela
//! referencia `ref/bin/harness.exe` (codigo C# original) com as mesmas entradas.
//! - tests/data/sinteticos.expected.jsonl: sempre (vai para o git)
//! - ../casos/reais.expected.jsonl: quando a copia local existe (fica fora do git)

use etiquetas_core::config::{points_label, FontSpec};
use etiquetas_core::dec::Dec;
use etiquetas_core::dotnet::culture_starts_with_char;
use etiquetas_core::fill::fill;
use etiquetas_core::model::SheetModel;
use etiquetas_core::parser::{from_address, looks_like_address, parse, AddressRecord};
use etiquetas_core::table::{self, Cell, Table};
use serde_json::{json, Value};

fn rec(r: &AddressRecord) -> Value {
    json!(r.fields())
}

fn table_json(t: &Table) -> Value {
    let cols: Vec<&str> = t.columns.iter().map(|c| c.name.as_str()).collect();
    let rows: Vec<Value> = (0..t.rows.len())
        .map(|i| {
            Value::Array(
                (0..t.columns.len())
                    .map(|c| match &t.rows[i][c] {
                        Cell::Null => Value::Null,
                        _ => Value::String(t.cell_text(i, c)),
                    })
                    .collect(),
            )
        })
        .collect();
    json!({"columns": cols, "rows": rows})
}

fn table_from(cols: &Value, rows: &[Value]) -> Table {
    let mut t = Table::with_print_column();
    for c in cols.as_array().unwrap() {
        t.add_text_column(c.as_str().unwrap());
    }
    for r in rows {
        let mut row = vec![Cell::Bool(true)];
        row.extend(r.as_array().unwrap().iter().map(|v| match v.as_str() {
            Some(s) => Cell::Str(s.into()),
            None => Cell::Null,
        }));
        t.rows.push(row);
    }
    t
}

fn s(v: &Value) -> &str {
    v.as_str().unwrap_or("")
}

/// Resultado do porte: Ok(valor) ou Err(mensagem).
fn call(f: &str, a: &[Value]) -> Result<Value, String> {
    Ok(match f {
        "LooksLikeAddress" => json!(looks_like_address(s(&a[0]))),
        "FromAddress" => rec(&from_address(s(&a[0]))),
        "Parse" => {
            let (recs, ign) = parse(s(&a[0]));
            json!({"ignored": ign, "records": recs.iter().map(rec).collect::<Vec<_>>()})
        }
        "Fill" => {
            if a[1].is_null() {
                json!(fill(s(&a[0]), None))
            } else {
                let t = table_from(&a[1], std::slice::from_ref(&a[2]));
                json!(fill(s(&a[0]), Some((&t, 0))))
            }
        }
        "Slot" => {
            let m = if let Some(i) = a[0].as_u64() {
                SheetModel::presets()[i as usize].clone()
            } else {
                let p: Vec<f64> = a[0].as_array().unwrap().iter().map(|x| x.as_f64().unwrap()).collect();
                let d = |i: usize| Dec::parse(&format!("{}", p[i]), '.', ',').unwrap().to_f32();
                SheetModel::new("x", d(0), d(1), d(2), d(3), d(4), d(5), d(6), d(7), p[8] as i32, p[9] as i32)
            };
            let r = m.slot(a[1].as_i64().unwrap() as i32);
            json!([r.x as f64, r.y as f64, r.w as f64, r.h as f64])
        }
        "DecimalToFloat" => json!(Dec::parse(s(&a[0]), '.', ',').unwrap().to_f32() as f64),
        "FloatToDecimal" => json!(Dec::from_f32(a[0].as_f64().unwrap() as f32).to_invariant()),
        "ReadCsv" => table_json(&table::read_csv_bytes(&std::fs::read(s(&a[0])).map_err(|e| e.to_string())?)),
        "ReadXlsx" => table_json(&table::read_xlsx_bytes(&std::fs::read(s(&a[0])).map_err(|e| e.to_string())?, a[1].as_str())?),
        "XlsxSheetNames" => json!(table::xlsx_sheet_names(&std::fs::read(s(&a[0])).map_err(|e| e.to_string())?)?),
        "FontFrom" => {
            let f = FontSpec::from_invariant(s(&a[0]))?;
            json!([f.name, f.size as f64, f.style, f.unit as i32, f.to_invariant()])
        }
        "PointsLabel" => json!(points_label(a[0].as_f64().unwrap() as f32, ',')),
        "Filter" => {
            let t = table_from(&a[0], a[1].as_array().unwrap());
            json!(t.filter(a[2].as_str(), s(&a[3])))
        }
        "StartsWithHash" => json!(culture_starts_with_char(s(&a[0]), '#')),
        other => return Err(format!("sem porte: {other}")),
    })
}

/// Compara floats como o C# os guardou (float -> double exato).
fn same(a: &Value, b: &Value) -> bool {
    match (a, b) {
        // o JavaScriptSerializer do C# escreve o double com 17 digitos aproximados;
        // os valores sao float no C#, entao comparamos como float (exato)
        (Value::Number(x), Value::Number(y)) => x.as_f64().map(|v| v as f32) == y.as_f64().map(|v| v as f32),
        (Value::Array(x), Value::Array(y)) => x.len() == y.len() && x.iter().zip(y).all(|(p, q)| same(p, q)),
        (Value::Object(x), Value::Object(y)) => x.len() == y.len() && x.iter().all(|(k, v)| y.get(k).is_some_and(|w| same(v, w))),
        _ => a == b,
    }
}

fn run(path: &str) -> Option<(usize, usize)> {
    let text = std::fs::read_to_string(path).ok()?;
    let (mut ok, mut total) = (0, 0);
    let mut shown = 0;
    let mut by_fn: std::collections::BTreeMap<String, (usize, usize)> = Default::default();
    for line in text.lines().filter(|l| !l.trim().is_empty()) {
        let Ok(c) = serde_json::from_str::<Value>(line) else { continue };
        let f = c["fn"].as_str().unwrap().to_string();
        // FontFrom: o nome da familia e resolvido pela janela (GDI+); aqui so o texto
        let got = call(&f, c["args"].as_array().unwrap());
        let pass = match (&got, c.get("ok"), c.get("err")) {
            (Ok(v), Some(want), _) if f == "FontFrom" => same(&Value::Array(v.as_array().unwrap()[1..].to_vec()), &Value::Array(want.as_array().unwrap()[1..].to_vec())),
            (Ok(v), Some(want), _) => same(v, want),
            (Err(_), _, Some(_)) => true,
            _ => false,
        };
        total += 1;
        let e = by_fn.entry(f.clone()).or_default();
        e.1 += 1;
        if pass {
            ok += 1;
            e.0 += 1;
        } else if shown < 15 {
            shown += 1;
            eprintln!("DIFERENTE {f} {}\n  C#:   {}\n  Rust: {:?}", c["args"], c.get("ok").or(c.get("err")).unwrap(), got);
        }
    }
    for (f, (o, t)) in &by_fn {
        eprintln!("  {f}: {o}/{t}");
    }
    eprintln!("{path}: {ok}/{total}");
    Some((ok, total))
}

#[test]
fn sinteticos_iguais_ao_csharp() {
    let (ok, total) = run(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/data/sinteticos.expected.jsonl")).expect("arquivo de casos");
    assert!(total > 1000);
    assert_eq!(ok, total);
}

#[test]
fn reais_iguais_ao_csharp() {
    // so roda com a copia local (fora do git)
    if let Some((ok, total)) = run(concat!(env!("CARGO_MANIFEST_DIR"), "/../casos/reais.expected.jsonl")) {
        assert_eq!(ok, total);
    }
}
