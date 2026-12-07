# Limpar Pastas Vazias

Remove as subpastas que ficaram **vazias** (sem nenhum arquivo em toda a
subárvore) — tipicamente as "casquinhas" deixadas depois de mover os XML com
o projeto **Mover XML**. Remove de baixo para cima (cadeias inteiras vazias
somem juntas).

**Status:** v1. PowerShell. CLI + janela (GUI).

## ⚠️ Segurança

- **Simulação por padrão** — lista o que *seria* removido, sem apagar.
- Só apaga com `-Executar` (CLI) ou marcando "Apagar de verdade" (janela).
- Uma pasta só é removida se a subárvore **não tem nenhum arquivo**.
- A **pasta raiz** que você aponta não é apagada (a menos que marque "incluir raiz").
- Pasta sem permissão não é apagada (vai para `logs\problemas_*.txt`).
- Cada execução gera log CSV em `logs\`.

## Como usar

### Janela
```powershell
powershell -ExecutionPolicy Bypass -STA -File .\Limpar-Vazias-GUI.ps1
```

### Linha de comando
```powershell
# simular
.\Limpar-Vazias.ps1 -Pasta "D:\Clientes\Agricola Ferrari"
# apagar de verdade
.\Limpar-Vazias.ps1 -Pasta "D:\Clientes\Agricola Ferrari" -Executar
```
