"""Gera as entradas da comparacao C# x Rust (formato do rust-anything: {"fn", "args"} por linha).

- core/tests/data/sinteticos.inputs.jsonl : casos inventados (vao para o git)
- casos/reais.inputs.jsonl                : derivados das copias locais (NAO vao para o git)

Uso: python ref/gen_inputs.py   (a partir da pasta rust)
"""
import csv, io, json, os, random, sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
CASOS = os.path.join(ROOT, "casos")
SYN = os.path.join(ROOT, "core", "tests", "data", "sinteticos.inputs.jsonl")
REAL = os.path.join(CASOS, "reais.inputs.jsonl")

TRAPS = ["İ", "K", "ſ", " ", "‍", "‌", "­", "​", "﻿",
         "١٢", "１", " ", "　", "·", "–", "\t", "\n", "\r", "😀", "́", "ß", "ı"]

ADDR = [
    "R. Paraguai, 1135 - Sl 04 - Centro, Cascavel - PR, 85805-017",
    "Rua Taroba, 329 - Maria Luiza, Cascavel - PR, 85819-550",
    "Rodovia Br-277, S/N - KM 599 - Santos Dumont, Cascavel - PR, 85804-600",
    "Av. Brasil, 5964 - Sala 133 - Centro, Cascavel - PR",
    "BR-277 - Presidente",
    "BR-277, 1500 - Presidente, Cascavel/PR",
    "Rua Pernambuco 1561, Centro, Cascavel, PR",
    "Empresa X, R. Sete de Setembro, 1707 - Parque São Paulo, Cascavel - PR, 85802-100",
    "Loja Y - Av. Tancredo Neves, 1587 - Centro",
    "R. Souza Naves, 3983 - Centro",
    "Rua A, km 12 - Zona Rural",
    "Al. dos Anjos 12B - Bairro",
    "Pça. da Sé, s/n, São Paulo - SP, 01001000",
    "Praça Central 10 sala 2 - Centro - Toledo - PR",
    "CEP 85801-000 Rua B, 22",
    "Estrada Velha (sem número), Cascavel - PR",
    "Linha São João, Zona Rural, Cascavel, PR",
    "Quadra 5, Lote 3 - Jardim, Brasília - DF, 70000-000",
    "SC-401, 1234, Florianópolis - SC",
    "Via Láctea 12 - Centro - PR",
    "Tv. Um, 3 - A - B - C, Cidade - SP",
    "R. X, 10, , , Centro, Cidade - PR, 85.801-000",
    "rua minúscula, 45 - bairro, cidade - pr",
    "RUA MAIÚSCULA, 45 - BAIRRO, CIDADE - PR",
    "Servidão das Flores, 99 - Ingleses",
    "Q. 12, Conjunto 4 - Asa Sul",
]

NOISE = ["Nota 4,8 (120)", "4,8 (120)", "Tel.: (45) 3038-6162", "Telefone (45) 99958-3052",
         "Aberto ⋅ Fecha às 18:00", "Rotas", "Site", "123 avaliações", "(45) 3226-1696",
         "Critério: só empresas com nota 4,0", "Fonte: Google Maps", "*(sem telefone)*", "- **Nome**", "1) Nome"]

NAMES = ["**Éthos Contabilidade e Consultoria**", "1. **FGG Contabilidade**", "Mercado Bom Preço",
         "Bar & Cia", "Loja · Moda", "Tel Aviv Importados", "Notável Ltda", "Site Seguro ME"]


def put(out, fn, *args):
    out.append(json.dumps({"fn": fn, "args": list(args)}, ensure_ascii=False))


def mutations(s, rnd):
    yield s
    yield s.upper()
    yield s.lower()
    for t in TRAPS:
        i = rnd.randrange(len(s) + 1)
        yield s[:i] + t + s[i:]
    yield t + s
    yield s + "\n"
    yield "  " + s.replace(" ", " ") + "  "


def synthetic():
    rnd = random.Random(7)
    out = []
    pieces = ADDR + NOISE + NAMES
    for s in pieces:
        for m in mutations(s, rnd):
            put(out, "LooksLikeAddress", m)
            put(out, "FromAddress", m)
    for t in TRAPS + ["", " ", "#", "# x", "­# x", "​#", "\u0000#", "x#"]:
        put(out, "StartsWithHash", t)
        put(out, "StartsWithHash", t + "#")
    # blocos para Parse
    for k in range(300):
        lines = []
        cat_n = rnd.randrange(3)
        for _ in range(rnd.randrange(1, 12)):
            r = rnd.random()
            if r < 0.08:
                lines.append("## Categoria %d (%d)" % (cat_n, rnd.randrange(99)))
            elif r < 0.12:
                lines.append(rnd.choice(["", "   ", "​#X"]))
            elif r < 0.35:
                lines.append(rnd.choice(NAMES))
            elif r < 0.55:
                lines.append("   " + rnd.choice(ADDR))
            elif r < 0.7:
                lines.append(rnd.choice(NOISE))
            elif r < 0.8:
                lines.append("\t".join([rnd.choice(NAMES), rnd.choice(ADDR), "(45) 3220-1100"]))
            elif r < 0.9:
                lines.append(rnd.choice(["Bares", "Lojas"]) + " · " + rnd.choice(ADDR))
            else:
                lines.append(rnd.choice(TRAPS) + rnd.choice(ADDR + NAMES))
        put(out, "Parse", rnd.choice(["\n", "\r\n", "\r"]).join(lines))
    # Fill
    cols = ["Empresa", "Rua", "Número", "Complemento", "Bairro", "Cidade", "UF", "CEP"]
    tpls = ["{Empresa}\n{Rua}, {Número} {Complemento}\n{Bairro}\n{Cidade} - {UF}\nCEP {CEP}",
            "{Empresa}\r\n{Rua}, {Número} {Complemento}\r\n{Bairro}\r\n{Cidade} - {UF}\r\nCEP {CEP}",
            "{empresa}\n{ RUA }\n{X}\n{Imprimir}\n{Empresa\n}\n|{CEP}|\n  -  {Bairro} , {Cidade} /",
            "Fixo\t\tcom   espaços ,\n\n- / |", "{{Empresa}}", "{}", "{Número}{NÚMERO}{número}{NUMERO}"]
    vals = [["ACME", "R. A", "10", "", "Centro", "Cascavel", "PR", "85801-000"],
            ["", "", "", "", "", "", "", ""],
            [" Bar  X ", "Rua\tB", " 5 ", "sala 2", "", "Toledo", "", ""],
            [None, "R. C", None, None, "B", None, None, "1"],
            ["Linha1\nLinha2", "R. D , 3", "s/n", "-", "|", "/", ",", "x"]]
    for t in tpls:
        put(out, "Fill", t, None, None)
        for v in vals:
            put(out, "Fill", t, cols, v)
    # Slot e conversoes
    for p in range(6):
        for i in range(0, 25):
            put(out, "Slot", p, i)
    for spec in [[210, 297, 15.15, 4.7, 99, 38.1, 2.6, 0, 2, 7], [215.9, 279.4, 10.01, 3.33, 66.67, 25.4, 0.3, 1.1, 3, 10],
                 [210, 297, 0, 0, 5, 5, 0, 0, 20, 40], [215.9, 279.4, 99.99, 99.99, 300, 300, 50, 50, 1, 1]]:
        for i in range(0, 41):
            put(out, "Slot", spec, i)
    for k in range(0, 30001, 7):
        put(out, "DecimalToFloat", "%d.%02d" % (k // 100, k % 100))
    for x in [15.15, 4.7, 99.0, 38.1, 2.6, 0.0, 7.25, 63.5, 2.5, 8.7, 46.6, 12.9, 33.9, 13.1, 67.7, 210, 297, 0.1, 1e-7, 123456.7]:
        put(out, "FloatToDecimal", x)
    for f in ["Arial, 20.25pt", "Arial, 11pt", "Segoe UI, 9pt, style=Bold", "Arial, 12pt, style=Bold, Italic",
              "Arial, 10px", "Arial, 3mm", "Arial", "Arial,", "Arial, 8,25pt", "Arial, x", "Arial, 12qq",
              "Times New Roman, 14.5pt, style=Italic", "Arial, 0pt", "Arial, -3pt", "Arial, 12pt, style=Fat"]:
        put(out, "FontFrom", f)
    for x in [20.25, 11, 8.25, 9.75, 0.05, 0.04, 12.95, 99.99, 5]:
        put(out, "PointsLabel", x)
    # Filtro
    fcols = ["Categoria", "Empresa", "Cidade"]
    frows = [["Bares", "Bar do Zé", "Cascavel"], ["BARES ", "Outro", "Toledo"], ["Lojas", "Loja [1]", "Cascavel"],
             [None, "50% off", None], ["", "O'Brien", "Cascavel"], ["Lojas", "a*b", "Céu"]]
    for cat in [None, "Bares", "bares", "Lojas", "X", "O'x"]:
        for q in ["", "cas", "CASCAVEL", "zé", "[1]", "%", "*", "'", "  bar  ", "céu", "CÉU", "]"]:
            put(out, "Filter", fcols, frows, cat, q)
    return out


def real():
    out = []
    mds = [f for f in os.listdir(CASOS) if f.endswith(".md")]
    for f in mds:
        text = open(os.path.join(CASOS, f), encoding="utf-8").read()
        put(out, "Parse", text)
        put(out, "Parse", text.replace("\n", "\r\n"))
        for line in text.splitlines():
            if line.strip():
                put(out, "LooksLikeAddress", line.strip())
                put(out, "FromAddress", line.strip())
    p = os.path.join(CASOS, "lista-colada.csv")
    if os.path.exists(p):
        rows = list(csv.reader(io.StringIO(open(p, encoding="utf-8-sig").read()), delimiter=";"))
        hdr = rows[0]
        oi, ei, ti = hdr.index("Endereço original"), hdr.index("Empresa"), hdr.index("Telefone")
        tab_lines = []
        for r in rows[1:]:
            put(out, "FromAddress", r[oi])
            put(out, "LooksLikeAddress", r[oi])
            tab_lines.append("\t".join([r[ei], r[oi], r[ti]]))
        put(out, "Parse", "\n".join(tab_lines))
        put(out, "Parse", "\n\n".join(r[ei] + "\n" + r[oi] for r in rows[1:]))
        cols = hdr
        for r in rows[1:]:
            put(out, "Fill", "{Empresa}\n{Rua}, {Número} {Complemento}\n{Bairro}\n{Cidade} - {UF}\nCEP {CEP}", cols, r)
        put(out, "ReadCsv", p)
    for f in os.listdir(CASOS):
        full = os.path.join(CASOS, f)
        if f.endswith(".xlsx"):
            put(out, "XlsxSheetNames", full)
            put(out, "ReadXlsx", full, None)
            put(out, "ReadXlsx", full, "nao existe")
        if f.endswith((".csv", ".md", ".txt")):
            put(out, "ReadCsv", full)
    return out


def main():
    os.makedirs(os.path.dirname(SYN), exist_ok=True)
    s = synthetic()
    open(SYN, "w", encoding="utf-8", newline="\n").write("\n".join(s) + "\n")
    print(len(s), "sinteticos ->", SYN)
    if os.path.isdir(CASOS):
        r = real()
        open(REAL, "w", encoding="utf-8", newline="\n").write("\n".join(r) + "\n")
        print(len(r), "reais ->", REAL)


if __name__ == "__main__":
    main()
