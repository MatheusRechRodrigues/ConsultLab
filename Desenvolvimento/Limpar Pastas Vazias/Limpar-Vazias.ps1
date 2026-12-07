<#
.SYNOPSIS
    Limpar Pastas Vazias - remove subpastas que ficaram VAZIAS (sem nenhum
    arquivo em toda a subarvore), tipicamente as "casquinhas" deixadas depois
    de mover os XML. De baixo para cima.

.DESCRIPTION
    Uma pasta so e removida se a subarvore inteira dela nao tem NENHUM arquivo
    (nem em subpastas). Pastas que ainda tenham qualquer arquivo sao mantidas.

    ATENCAO: apaga pastas. Por isso:
      - Por padrao roda em SIMULACAO (nada e apagado, so lista).
      - So apaga de verdade com a flag -Executar.
      - A pasta raiz que voce aponta NAO e apagada (a menos que use -IncluirRaiz).
      - Pasta sem permissao nao e apagada (vai para problemas).
      - Gera log em .\logs.

.PARAMETER Pasta
    Pasta raiz a limpar (as subpastas vazias dela serao removidas).

.PARAMETER Executar
    Sem a flag = SIMULACAO. Com ela = apaga de verdade.

.PARAMETER IncluirRaiz
    Se a propria raiz ficar vazia, remove tambem. Padrao: nao remove a raiz.

.PARAMETER LogDir
    Pasta dos logs. Padrao: .\logs

.EXAMPLE
    .\Limpar-Vazias.ps1 -Pasta "D:\Clientes\Agricola Ferrari"
    .\Limpar-Vazias.ps1 -Pasta "D:\Clientes\Agricola Ferrari" -Executar
#>

[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)]
    [string] $Pasta,
    [switch] $Executar,
    [switch] $IncluirRaiz,
    [string] $LogDir = (Join-Path $PSScriptRoot 'logs')
)

$ErrorActionPreference = 'Stop'

if (-not (Test-Path -LiteralPath $Pasta)) { Write-Error "Pasta nao encontrada: $Pasta"; return }
$raiz = [System.IO.Path]::GetFullPath($Pasta).TrimEnd('\')
if (-not (Test-Path $LogDir)) { New-Item -ItemType Directory -Path $LogDir -Force | Out-Null }

$problemas = New-Object System.Collections.Generic.List[object]
function Add-Problema([string]$c, [string]$m) { $problemas.Add([pscustomobject]@{ Caminho = $c; Motivo = $m }) }

# --------------------------------------------------------------------------
# 1) Coletar todas as subpastas e marcar quais tem arquivo na subarvore.
#    Estrategia: para cada arquivo encontrado, marca a pasta dele e todos os
#    ancestrais ate a raiz como "tem arquivo". Sobra: pastas sem arquivo nenhum.
# --------------------------------------------------------------------------
$todasDirs = New-Object System.Collections.Generic.List[string]
$temArquivo = New-Object 'System.Collections.Generic.HashSet[string]'

function Marcar-Ancestrais([string]$dir) {
    $cur = $dir.TrimEnd('\')
    while ($true) {
        [void]$temArquivo.Add($cur.ToLower())
        if ($cur.Length -le $raiz.Length) { break }
        $pai = [System.IO.Path]::GetDirectoryName($cur)
        if (-not $pai -or $pai.TrimEnd('\').Length -lt $raiz.Length) { break }
        $cur = $pai.TrimEnd('\')
    }
}

$pilha = New-Object System.Collections.Generic.Stack[string]
$pilha.Push($raiz)
while ($pilha.Count -gt 0) {
    $dir = $pilha.Pop()
    if ($dir.TrimEnd('\').ToLower() -ne $raiz.ToLower()) { $todasDirs.Add($dir.TrimEnd('\')) }
    try {
        foreach ($sub in [System.IO.Directory]::EnumerateDirectories($dir)) { $pilha.Push($sub) }
    } catch {
        Add-Problema $dir "Acesso negado a subpastas: $($_.Exception.Message)"
        Marcar-Ancestrais $dir   # nao arriscar apagar algo que nao consegui ler
        continue
    }
    try {
        $temAlgum = $false
        foreach ($f in [System.IO.Directory]::EnumerateFiles($dir)) { $temAlgum = $true; break }
        if ($temAlgum) { Marcar-Ancestrais $dir }
    } catch {
        Add-Problema $dir "Acesso negado a arquivos: $($_.Exception.Message)"
        Marcar-Ancestrais $dir
    }
}

# --------------------------------------------------------------------------
# 2) Pastas removiveis = as que NAO tem arquivo na subarvore. Remove da mais
#    profunda para a mais rasa.
# --------------------------------------------------------------------------
$removiveis = @($todasDirs | Where-Object { -not $temArquivo.Contains($_.ToLower()) } |
    Sort-Object { ($_ -split '\\').Count } -Descending)

if ($IncluirRaiz -and -not $temArquivo.Contains($raiz.ToLower())) {
    $removiveis += $raiz
}

$removidas = New-Object System.Collections.Generic.List[object]
foreach ($d in $removiveis) {
    if ($Executar) {
        try {
            [System.IO.Directory]::Delete($d, $false)   # so apaga se estiver vazia (seguranca extra)
            $removidas.Add([pscustomobject]@{ Pasta = $d; Status = 'removida' })
        } catch {
            Add-Problema $d "Falha ao remover: $($_.Exception.Message)"
        }
    } else {
        $removidas.Add([pscustomobject]@{ Pasta = $d; Status = 'seria removida' })
    }
}

# --------------------------------------------------------------------------
# Log + resumo
# --------------------------------------------------------------------------
$stamp = (Get-Date).ToString('yyyy-MM-dd_HHmm')
$tag = if ($Executar) { 'executado' } else { 'simulacao' }
$slug = (Split-Path $raiz -Leaf) -replace '[^\w\-]', '_'
if ($removidas.Count -gt 0) {
    $removidas | Export-Csv -LiteralPath (Join-Path $LogDir "limpeza_${slug}_${tag}_$stamp.csv") -NoTypeInformation -Encoding UTF8
}
if ($problemas.Count -gt 0) {
    $problemas | ForEach-Object { "{0}`t{1}" -f $_.Caminho, $_.Motivo } | Set-Content -LiteralPath (Join-Path $LogDir "problemas_${slug}_$stamp.txt") -Encoding UTF8
}

$verbo = if ($Executar) { 'Removidas' } else { 'Seriam removidas' }
Write-Host ""
Write-Host "=== Limpar Pastas Vazias ===" -ForegroundColor Cyan
Write-Host ("Modo  : {0}" -f $(if ($Executar) { 'EXECUCAO (apaga de verdade)' } else { 'SIMULACAO (nada apagado)' })) -ForegroundColor $(if ($Executar) { 'Yellow' } else { 'Green' })
Write-Host ("Raiz  : {0}" -f $raiz)
Write-Host ""
Write-Host ("{0} : {1} pastas vazias" -f $verbo, $removidas.Count)
Write-Host ("Subpastas analisadas : {0}" -f $todasDirs.Count)
Write-Host ("Problemas            : {0}" -f $problemas.Count) -ForegroundColor $(if ($problemas.Count) { 'Red' } else { 'Green' })
if (-not $Executar) {
    Write-Host ""
    Write-Host ">> SIMULACAO. Nada foi apagado. Rode com -Executar quando conferir." -ForegroundColor Green
}
Write-Host ""
