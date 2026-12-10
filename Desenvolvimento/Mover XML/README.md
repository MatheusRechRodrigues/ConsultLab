# Mover XML

**Objetivo:** consolidar os XML de um cliente. Varre a pasta de **uma empresa**
(todas as subpastas), pega todos os `.xml` e **move (recorta)** para uma pasta
de destino em **outro disco**, jogando **tudo junto** dentro de uma pasta com o
nome da empresa — ignorando a estrutura de subpastas, pra ordenar depois.

```
ORIGEM:  \...\Agricola Ferrari\SubA\nota1.xml
         \...\Agricola Ferrari\SubB\2026\nota2.xml
DESTINO: E:\XML Organizados\Agricola Ferrari\nota1.xml
         E:\XML Organizados\Agricola Ferrari\nota2.xml   (tudo no mesmo nivel)
```

**Status:** v3. PowerShell.

## Como fica o destino (v3)

**Padrão:** todos os XML da origem, de qualquer subpasta, vão **soltos** para
`<destino>\<Pasta no destino>`. Não cria subpastas.

```
ORIGEM:  PERFETTO - GRUPO\PDC COMERCIO\TRABALHOS\...\a.xml
         PERFETTO - GRUPO\PERFETTO ALIMENTOS\ARQUIVOS DIGITAIS\...\b.xml
DESTINO: <destino>\PERFETTO - GRUPO\a.xml
         <destino>\PERFETTO - GRUPO\b.xml
```

**Opção "Uma pasta por subpasta da origem"** (`-UmaPastaPorSubpasta` no script):
para quando a origem tem vários grupos/empresas. Cada pasta de **1º nível** da
origem vira uma pasta no destino, com tudo solto dentro.

```
ORIGEM:  TESTE DOS XML DE PASTAS\PERFETTO - GRUPO\PDC COMERCIO\...\a.xml
         TESTE DOS XML DE PASTAS\ORDETECH\ARQUIVOS DIGITAIS\...\c.xml
DESTINO: <destino>\PERFETTO - GRUPO\a.xml
         <destino>\ORDETECH\c.xml
```

O log CSV e a janela têm a coluna **Empresa** (a pasta de destino de cada XML).

### Juntar o que já ficou em subpastas

`Juntar subpastas.bat` → escolha a pasta (ex.: `PERFETTO - GRUPO`), confira a
simulação e responda **S**. Move os XML das subpastas para a pasta escolhida e
apaga as subpastas que ficarem vazias. Gera `logs\juntar_*.csv`.

### Reorganizar o que a v1 misturou numa pasta só

`Reorganizar por empresa.bat` → escolha o log `mover_..._executado_....csv`
da rodada, confira a simulação e responda **S**. Separa pela pasta de 1º nível
da origem. Gera `logs\reorganizar_*.csv`.

## ⚠️ Importante: isto MOVE (recorta)

Os arquivos **saem da origem**. É difícil desfazer. Por segurança:

- **Por padrão roda em SIMULAÇÃO** — mostra o que *seria* movido, sem mover nada.
- Só move de verdade com a flag **`-Executar`**.
- **Nomes repetidos são sobrescritos** (decisão combinada).
- Todo o processo é registrado em `logs\` (CSV origem→destino).

## Como usar

```powershell
# 1) SIMULAR primeiro (sempre):
.\Move-Xml.ps1 -PastaCliente "D:\Clientes\Agricola Ferrari" -Destino "E:\XML Organizados"

# 2) Testar movendo so alguns:
.\Move-Xml.ps1 -PastaCliente "D:\Clientes\Agricola Ferrari" -Destino "E:\XML Organizados" -Executar -LimiteTeste 20

# 3) Mover tudo de verdade:
.\Move-Xml.ps1 -PastaCliente "D:\Clientes\Agricola Ferrari" -Destino "E:\XML Organizados" -Executar
```

### Parâmetros

- `-PastaCliente` (obrigatório) — pasta da empresa a varrer.
- `-Destino` — raiz de destino (outro disco). Pode vir do `config.json`.
- `-NomeEmpresa` — nome da pasta de destino. Padrão: nome da pasta de origem.
- `-Executar` — sem ela = simulação; com ela = move de verdade.
- `-LimiteTeste N` — processa só os N primeiros XML (para testar). 0 = todos.
- `-LogDir` — pasta dos logs (padrão `.\logs`).
- `-UmaPastaPorSubpasta` — uma pasta no destino para cada pasta de 1º nível da origem.

## Segurança embutida

- Simulação por padrão.
- O destino **não pode estar dentro da origem** (o script recusa).
- Pastas sem permissão não travam — vão para `logs\problemas_*.txt`.
- Falha ao mover um arquivo não derruba o lote — é registrada e segue.

## Config (`config.json`, opcional, fora do git)

```json
{ "destino": "E:\\XML Organizados" }
```
