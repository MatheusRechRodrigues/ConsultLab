<#
.SYNOPSIS
    Junta numa pasta so os XML que ficaram em subpastas dela.
    Ex.: <...>\PERFETTO - GRUPO\PDC COMERCIO\a.xml  ->  <...>\PERFETTO - GRUPO\a.xml
    Depois apaga as subpastas que ficarem vazias.

    Por padrao roda em SIMULACAO. So move com -Executar.
    Rodando sem -Pasta (pelo .bat): abre janela para escolher a pasta,
    simula e pergunta se move de verdade.

.EXAMPLE
    .\Juntar-Subpastas.ps1 -Pasta "C:\...\local dos xmls de teste\PERFETTO - GRUPO"
    .\Juntar-Subpastas.ps1 -Pasta "C:\...\local dos xmls de teste\PERFETTO - GRUPO" -Executar
#>
[CmdletBinding()]
param(
    [string] $Pasta,
    [switch] $Executar,
    [string] $LogDir = (Join-Path $PSScriptRoot 'logs')
)
$ErrorActionPreference = 'Stop'

$interativo = $false
if (-not $Pasta) {
    $interativo = -not $Executar
    Add-Type -AssemblyName System.Windows.Forms
    $dlg = New-Object System.Windows.Forms.FolderBrowserDialog
    $dlg.Description = 'Escolha a pasta onde os XML devem ficar juntos (ex.: PERFETTO - GRUPO)'
    if ($dlg.ShowDialog() -ne 'OK') { Write-Host 'Cancelado.'; return }
    $Pasta = $dlg.SelectedPath
}
if (-not (Test-Path -LiteralPath $Pasta)) { Write-Error "Pasta nao encontrada: $Pasta"; return }
$Pasta = [System.IO.Path]::GetFullPath($Pasta).TrimEnd('\')

$modo = if ($Executar) { 'EXECUCAO (move de verdade)' } else { 'SIMULACAO (nada sera movido)' }
Write-Host ""
Write-Host "=== Juntar XML das subpastas ===" -ForegroundColor Cyan
Write-Host ("Modo  : {0}" -f $modo) -ForegroundColor $(if ($Executar) {'Yellow'} else {'Green'})
Write-Host ("Pasta : {0}" -f $Pasta)

# XML que estao em subpastas (nao os que ja estao soltos na pasta)
$xmls = New-Object System.Collections.Generic.List[string]
$subdirs = New-Object System.Collections.Generic.List[string]
$pilha = New-Object System.Collections.Generic.Stack[string]
foreach ($d in [System.IO.Directory]::EnumerateDirectories($Pasta)) { $pilha.Push($d) }
while ($pilha.Count -gt 0) {
    $d = $pilha.Pop(); $subdirs.Add($d)
    foreach ($s in [System.IO.Directory]::EnumerateDirectories($d)) { $pilha.Push($s) }
    foreach ($f in [System.IO.Directory]::EnumerateFiles($d)) {
        if ([System.IO.Path]::GetExtension($f) -ieq '.xml') { $xmls.Add($f) }
    }
}

$res = New-Object System.Collections.Generic.List[object]
$ok = 0; $sobrescritos = 0; $falhas = 0
foreach ($src in $xmls) {
    $dst = Join-Path $Pasta ([System.IO.Path]::GetFileName($src))
    $jaExiste = Test-Path -LiteralPath $dst
    $status = 'seria movido'
    if ($Executar) {
        try { Move-Item -LiteralPath $src -Destination $dst -Force; $status = 'movido' }
        catch { $status = "falha: $($_.Exception.Message)"; $falhas++ }
    }
    if ($status -eq 'movido' -or $status -eq 'seria movido') { $ok++; if ($jaExiste) { $sobrescritos++ } }
    $res.Add([pscustomobject]@{ Arquivo = [System.IO.Path]::GetFileName($src); Status = $status; Sobrescrito = $(if ($jaExiste) {'SIM'} else {''}); DeOnde = $src; ParaOnde = $dst })
}

# Apaga subpastas que ficaram vazias (da mais funda para cima)
$apagadas = 0
if ($Executar) {
    foreach ($d in ($subdirs | Sort-Object { $_.Length } -Descending)) {
        try {
            if (-not [System.IO.Directory]::EnumerateFileSystemEntries($d).GetEnumerator().MoveNext()) {
                [System.IO.Directory]::Delete($d); $apagadas++
            }
        } catch {}
    }
}

if (-not (Test-Path $LogDir)) { New-Item -ItemType Directory -Path $LogDir -Force | Out-Null }
$stamp = (Get-Date).ToString('yyyy-MM-dd_HHmm')
$tag = if ($Executar) { 'executado' } else { 'simulacao' }
$slug = ((Split-Path $Pasta -Leaf) -replace '[^\w\-]', '_')
$saida = Join-Path $LogDir ("juntar_${slug}_${tag}_$stamp.csv")
if ($res.Count -gt 0) { $res | Export-Csv -LiteralPath $saida -NoTypeInformation -Encoding UTF8 }

$verbo = if ($Executar) { 'Movidos' } else { 'Seriam movidos' }
Write-Host ""
Write-Host ("{0}          : {1} XML" -f $verbo, $ok)
Write-Host ("Sobrescritos (nome repetido): {0}" -f $sobrescritos) -ForegroundColor $(if ($sobrescritos) {'Yellow'} else {'Gray'})
Write-Host ("Falhas                      : {0}" -f $falhas) -ForegroundColor $(if ($falhas) {'Red'} else {'Green'})
if ($Executar) { Write-Host ("Subpastas vazias apagadas   : {0}" -f $apagadas) }
if ($res.Count -gt 0) { Write-Host ("Log: {0}" -f $saida) }
Write-Host ""

if ($interativo -and $ok -gt 0) {
    $resp = Read-Host ("Mover de verdade esses {0} XML agora? (S/N)" -f $ok)
    if ($resp -match '^[sS]') { & $PSCommandPath -Pasta $Pasta -Executar -LogDir $LogDir }
    else { Write-Host 'Nada foi movido.' }
}
