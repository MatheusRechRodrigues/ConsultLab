# Consult Etiquetas em Rust

Reescrita do app C# (`../codigo`) em Rust. O C# não foi alterado e continua como referência.
O .exe final é só Rust: `../ConsultEtiquetas-rust.exe` (não precisa de .NET).

## Como compilar
Precisa de `cargo` (toolchain GNU) e do `windres` do MinGW (embute o manifesto de estilo visual).

    cd rust
    cargo build --release      # gera target/release/ConsultEtiquetas.exe
    cargo test                 # inclui a comparação com o C# original

## Pastas
- `core/`: regras sem janela (separar endereços, montar o texto `{Campo}`, folha, config.txt, CSV/XLSX).
- `app/`: janela Win32 (windows-rs), desenho GDI+ (mesmas chamadas do System.Drawing), impressão e visualização.
- `ref/`: referência C# (`Harness.cs` compilado com o csc junto com o código original, sem alterá-lo),
  gerador de entradas e comparadores (`compare_render.py`, `compare_pdf.py`).
- `casos/` (fora do git): cópias locais dos .md de Cascavel, da lista-colada.csv e da config.
- `comparar/` (fora do git): PNGs e PDFs das comparações.

## O que ficou diferente do C#
- Erros técnicos de arquivo (zip/XML inválido) têm outra redação na mensagem.
- Comparação "sem maiúsculas" de nomes de coluna, filtro e busca usa minúsculas do Unicode
  (o .NET ignora também largura/kana e caracteres invisíveis).
- `align` inválido no config: o C# trava na abertura; o Rust abre sem alinhamento escolhido.
- Visualizar: janela própria (zoom, páginas, imprimir, fechar) no lugar do PrintPreviewDialog.
- Sem a janelinha "Imprimindo página X" durante a impressão. Rodinha do mouse não muda as caixas numéricas.
- Ordenar pela coluna da grade atualiza a prévia na hora (no C# ela só atualizava no próximo evento).
- O config lê `%APPDATA%` da variável de ambiente (o C# usa a pasta do Windows; normalmente são a mesma).
- Mantido de propósito: o defeito do `\\n` no Config.Load (caminho com `\n...` volta errado).
- Novo, só para teste: `--pdf-teste saida.pdf 0|1 [planilha]` imprime no "Microsoft Print to PDF" sem diálogo.
