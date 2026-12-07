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

**Status:** v1. PowerShell. Processa **um cliente por vez**.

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

## Segurança embutida

- Simulação por padrão.
- O destino **não pode estar dentro da origem** (o script recusa).
- Pastas sem permissão não travam — vão para `logs\problemas_*.txt`.
- Falha ao mover um arquivo não derruba o lote — é registrada e segue.

## Config (`config.json`, opcional, fora do git)

```json
{ "destino": "E:\\XML Organizados" }
```
