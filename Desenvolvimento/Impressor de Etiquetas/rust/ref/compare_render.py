"""Parte 5: desenha as mesmas paginas com o C# original (ref/bin/harness.exe render) e com o
Rust (--render/--grid, APPDATA apontado para uma pasta temporaria com o cenario) e compara
os PNG pixel a pixel. Saida em comparar/render/.

Uso (na pasta rust):  python ref/compare_render.py [caminho-do-exe-rust]
"""
import os, shutil, subprocess, sys
import numpy as np
from PIL import Image

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
CASOS = os.path.join(ROOT, "casos")
OUT = os.path.join(ROOT, "comparar", "render")
HARNESS = os.path.join(ROOT, "ref", "bin", "harness.exe")
RUST = sys.argv[1] if len(sys.argv) > 1 else os.path.join(ROOT, "target", "release", "ConsultEtiquetas.exe")

LISTA = os.path.join(CASOS, "lista-colada.csv")
MD = os.path.join(CASOS, "Cascavel - Enderecos por categoria.md")
XLSX = os.path.join(CASOS, "Piloto - Open Veiculos.xlsx")


def cfg(**kv):
    base = dict(model="0", w="99", h="38.1", top="15.15", left="4.7", gapx="2.6", gapy="0", cols="2", rows="7",
                paper="0", offx="0", offy="0", pad="3", copies="1",
                template="{Empresa}\\n{Rua}, {Número} {Complemento}\\n{Bairro}\\n{Cidade} - {UF}\\nCEP {CEP}",
                align="1", boldfirst="1", vcenter="1", fixed="0", font="Arial, 20.25pt")
    base.update(kv)
    return "\n".join("%s=%s" % (k, v.replace("\\", "\\\\") if k == "file" else v) for k, v in base.items()) + "\n"


SCEN = [
    # nome, config, arquivo (--render) ou None (--grid), grade?
    ("real-lista", cfg(file=LISTA), LISTA, False),
    ("md-esq-sem-negrito", cfg(align="0", boldfirst="0", vcenter="0", font="Times New Roman, 11pt, style=Italic", pad="1.5", offx="1.25", offy="-0.5", copies="2", model="1"), MD, False),
    ("md-direita-a4inteira", cfg(align="2", model="5", font="Segoe UI, 14pt, style=Bold"), MD, False),
    ("carta-personalizado", cfg(model="6", paper="1", cols="3", rows="10", w="66.67", h="25.4", top="12.7", left="4.76", gapx="3.18", gapy="0", pad="1", font="Arial, 9pt"), LISTA, False),
    ("texto-fixo", cfg(fixed="1", template="Consult P&D\\n  Rua   Teste ,  123  -\\n\\nCascavel / PR", copies="5", model="2"), LISTA, False),
    ("xlsx", cfg(template="{Empresa}\\n{Unidade} ({Tipo})\\n{Rua}, {Número} {Complemento}\\n{Cidade} - {UF}", model="3", align="2"), XLSX, False),
    ("grade-ca4363", cfg(), None, True),
    ("grade-carta", cfg(model="6", paper="1", cols="3", rows="10", w="66.67", h="25.4", top="12.7", left="4.76", gapx="3.18"), None, True),
    ("grade-ajuste", cfg(model="4", offx="-2.5", offy="1.75"), None, True),
]


def run():
    if os.path.isdir(OUT):
        shutil.rmtree(OUT)
    os.makedirs(OUT)
    total = same = 0
    worst = 0
    for name, conf, file, grid in SCEN:
        d = os.path.join(OUT, name)
        os.makedirs(os.path.join(d, "appdata", "ConsultEtiquetas"))
        scen = os.path.join(d, "cenario.txt")
        open(scen, "w", encoding="utf-8-sig", newline="\r\n").write(conf)
        shutil.copy(scen, os.path.join(d, "appdata", "ConsultEtiquetas", "config.txt"))
        subprocess.run([HARNESS, "render", scen, file or "-", os.path.join(d, "cs-"), "1" if grid else "0"], check=True)
        env = dict(os.environ, APPDATA=os.path.join(d, "appdata"))
        args = [RUST, "--grid", os.path.join(d, "rs-")] if grid else [RUST, "--render", file, os.path.join(d, "rs-")]
        subprocess.run(args, check=True, env=env)
        cs = sorted(f for f in os.listdir(d) if f.startswith("cs-"))
        rs = sorted(f for f in os.listdir(d) if f.startswith("rs-"))
        line = "%-24s paginas C#=%d Rust=%d" % (name, len(cs), len(rs))
        diffs = []
        for f in cs:
            g = "rs-" + f[3:]
            total += 1
            if g not in rs:
                diffs.append(f + ": falta no Rust")
                continue
            a = np.asarray(Image.open(os.path.join(d, f)).convert("RGBA")).astype(int)
            b = np.asarray(Image.open(os.path.join(d, g)).convert("RGBA")).astype(int)
            if a.shape != b.shape:
                diffs.append(f + ": tamanho %s x %s" % (a.shape, b.shape))
                continue
            n = int((np.abs(a - b).sum(axis=2) > 0).sum())
            if n == 0:
                same += 1
            else:
                worst = max(worst, n)
                diffs.append("%s: %d pixels diferentes (max delta %d)" % (f, n, int(np.abs(a - b).max())))
                Image.fromarray(((np.abs(a - b).sum(axis=2) > 0) * 255).astype("uint8")).save(os.path.join(d, "dif-" + f[3:]))
        print(line, "| identicas:", len(cs) - len(diffs), *(["\n    " + x for x in diffs[:5]] if diffs else []))
    print("TOTAL: %d/%d paginas identicas pixel a pixel" % (same, total))
    return same == total


if __name__ == "__main__":
    sys.exit(0 if run() else 1)
