# Varredura XML

**Objetivo:** tirar o peso da rede. XML ocupa muito espaço. Orientamos os
colaboradores a **não deixar XML solto** nos compartilhamentos (o certo é
zipar), mas ainda acontece. Esta ferramenta varre os caminhos da rede,
localiza os **XML soltos** e diz **onde estão, quantos e quanto pesam** —
com destaque para as pastas que acumulam milhares.

**Status:** funcional (v1). PowerShell, somente leitura.

## O que ele faz (e não faz)

- ✅ Procura arquivos `.xml` **soltos/abertos** em pastas e subpastas.
- ✅ Conta por pasta, soma o tamanho e marca as pastas com acúmulo.
- ✅ Gera relatório HTML + CSVs detalhados.
- ✅ Pasta sem permissão (firewall/ACL) **não trava** — vai para a lista de
  inacessíveis, para pedirmos acesso depois.
- 🚫 **Ignora `.zip` de propósito.** Zipar os XML é o estado desejado; só
  interessam os que estão soltos.
- 🚫 Não move, não extrai, não apaga nada. Apenas lê e relata.

## Como usar

Abra o PowerShell e rode a partir desta pasta:

```powershell
# informando os caminhos direto
.\Scan-Xml.ps1 -Paths "\\servidor\fiscal","\\servidor\financeiro"

# ou usando um config.json (copie de config.example.json)
.\Scan-Xml.ps1
```

Parâmetros opcionais:

- `-LimiteAlerta 1000` — a partir de quantos XML numa pasta ela é marcada
  como "acúmulo" (padrão 1000).
- `-OutputDir <pasta>` — onde salvar os relatórios (padrão `.\relatorios`).

> Se o PowerShell reclamar de execução de script:
> `powershell -ExecutionPolicy Bypass -File .\Scan-Xml.ps1 -Paths "\\servidor\fiscal"`

## Configuração (`config.json`)

Copie `config.example.json` para `config.json` e ajuste os caminhos. O
`config.json` fica fora do git (tem caminhos reais da rede).

```json
{
  "paths": ["\\\\servidor\\fiscal", "Z:\\"],
  "limiteAlerta": 1000
}
```

## Saída (pasta `relatorios/`)

Cada execução gera, com data/hora no nome:

- `relatorio_<data>.html` — resumo legível: totais, pastas com acúmulo em
  vermelho, e os caminhos inacessíveis.
- `xml_por_pasta_<data>.csv` — uma linha por pasta: quantidade, tamanho,
  se é acúmulo.
- `xml_detalhado_<data>.csv` — uma linha por XML encontrado.
- `inacessiveis_<data>.txt` — caminhos que não deram para acessar e o motivo.

## Sobre acesso à rede

O script roda com o **seu usuário Windows**. Se o firewall/ACL bloquear um
compartilhamento, aquele caminho aparece em `inacessiveis` com o motivo —
é normal. Passe esses caminhos para liberarmos a permissão e rodar de novo.
