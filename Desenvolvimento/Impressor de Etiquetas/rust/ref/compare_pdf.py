"""Parte 5/6: imprime a pagina de teste e as etiquetas no "Microsoft Print to PDF" com o C#
original (ref/bin/harness.exe pdf, usando OnPrintPage/SetPaper do C#) e com o Rust
(--pdf-teste), e compara: tamanho do papel, posicao de cada caractere (mm) e pixels a 300 dpi.
Saida em comparar/pdf/.  Uso (na pasta rust): python ref/compare_pdf.py [exe-rust]
"""
import os, shutil, subprocess, sys
import numpy as np
import pypdfium2 as pdfium

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, os.path.join(ROOT, "ref"))
from compare_render import cfg, LISTA, MD  # noqa: E402

OUT = os.path.join(ROOT, "comparar", "pdf")
HARNESS = os.path.join(ROOT, "ref", "bin", "harness.exe")
RUST = sys.argv[1] if len(sys.argv) > 1 else os.path.join(ROOT, "target", "release", "ConsultEtiquetas.exe")
PT_MM = 25.4 / 72

SCEN = [
    ("teste-grade-ca4363", cfg(), None, True),
    ("teste-grade-carta", cfg(model="6", paper="1", cols="3", rows="10", w="66.67", h="25.4", top="12.7", left="4.76", gapx="3.18"), None, True),
    ("etiquetas-lista", cfg(file=LISTA), LISTA, False),
    ("etiquetas-md-ajuste", cfg(model="1", offx="1.5", offy="-0.75", align="0", font="Arial, 10pt"), MD, False),
]


def chars(path):
    doc = pdfium.PdfDocument(path)
    pages = []
    for i in range(len(doc)):
        p = doc[i]
        w, h = p.get_size()
        tp = p.get_textpage()
        n = tp.count_chars()
        cs = []
        for k in range(n):
            ch = tp.get_text_range(k, 1)
            if ch.strip() == "":
                continue
            l, b, r, t = tp.get_charbox(k)
            cs.append((ch, l * PT_MM, (h - t) * PT_MM))
        pages.append(((w * PT_MM, h * PT_MM), cs))
    return doc, pages


def run():
    if os.path.isdir(OUT):
        shutil.rmtree(OUT)
    os.makedirs(OUT)
    ok_all = True
    for name, conf, file, grid in SCEN:
        d = os.path.join(OUT, name)
        os.makedirs(os.path.join(d, "appdata", "ConsultEtiquetas"))
        scen = os.path.join(d, "cenario.txt")
        open(scen, "w", encoding="utf-8-sig", newline="\r\n").write(conf)
        shutil.copy(scen, os.path.join(d, "appdata", "ConsultEtiquetas", "config.txt"))
        cs_pdf, rs_pdf = os.path.join(d, "csharp.pdf"), os.path.join(d, "rust.pdf")
        subprocess.run([HARNESS, "pdf", scen, file or "-", cs_pdf, "1" if grid else "0"], check=True)
        env = dict(os.environ, APPDATA=os.path.join(d, "appdata"))
        subprocess.run([RUST, "--pdf-teste", rs_pdf, "1" if grid else "0"] + ([file] if file else []), check=True, env=env)
        da, a = chars(cs_pdf)
        db, b = chars(rs_pdf)
        msgs = []
        if len(a) != len(b):
            msgs.append("paginas C#=%d Rust=%d" % (len(a), len(b)))
        worst = 0.0
        text_ok = True
        pix_bad = 0
        for i, ((sa, ca), (sb, cb)) in enumerate(zip(a, b)):
            if abs(sa[0] - sb[0]) > 0.01 or abs(sa[1] - sb[1]) > 0.01:
                msgs.append("pag %d papel %.2fx%.2f vs %.2fx%.2f mm" % (i + 1, sa[0], sa[1], sb[0], sb[1]))
            if "".join(c[0] for c in ca) != "".join(c[0] for c in cb):
                text_ok = False
            for x, y in zip(ca, cb):
                worst = max(worst, abs(x[1] - y[1]), abs(x[2] - y[2]))
            ia = np.asarray(da[i].render(scale=300 / 72).to_pil().convert("L")).astype(int)
            ib = np.asarray(db[i].render(scale=300 / 72).to_pil().convert("L")).astype(int)
            if ia.shape == ib.shape:
                pix_bad += int((np.abs(ia - ib) > 64).sum())
                if i == 0:
                    da[i].render(scale=300 / 72).to_pil().save(os.path.join(d, "csharp-p1.png"))
                    db[i].render(scale=300 / 72).to_pil().save(os.path.join(d, "rust-p1.png"))
            else:
                msgs.append("pag %d tamanho em pixels diferente" % (i + 1))
        good = not msgs and text_ok and worst <= 0.01
        ok_all &= good
        print("%-22s paginas=%d texto igual=%s maior desvio de caractere=%.4f mm pixels muito diferentes (300dpi)=%d %s"
              % (name, len(a), text_ok, worst, pix_bad, "; ".join(msgs)))
    return ok_all


if __name__ == "__main__":
    sys.exit(0 if run() else 1)
