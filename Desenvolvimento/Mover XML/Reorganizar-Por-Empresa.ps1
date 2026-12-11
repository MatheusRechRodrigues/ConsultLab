<#
.SYNOPSIS
    Reorganiza, por empresa, XML que o Mover XML (v1) ja jogou todos juntos
    numa pasta so. Usa o log CSV daquela rodada para saber de onde cada XML
    veio e move cada um para a subpasta da empresa dele, no proprio destino.

.DESCRIPTION
    Exemplo (log da rodada de 09/12):
        Antes : ...\local dos xmls de teste\TESTE DOS XML DE PASTAS\a.xml
        Origem: ...\TESTE DOS XML DE PASTAS\PERFETTO - GRUPO\PDC COMERCIO\TRABALHOS\...\a.xml
        Depois: ...\local dos xmls de teste\TESTE DOS XML DE PASTAS\PERFETTO - GRUPO\a.xml

    Vai para a pasta de 1o nivel da origem (ex.: PERFETTO - GRUPO, sem as
    subpastas das empresas do grupo), igual ao Mover XML v3 com "Uma pasta
    por subpasta". XML sem TRABALHOS / ARQUIVOS DIGITAIS no caminho fica onde esta.

    Nomes repetidos: o arquivo que esta hoje no destino e o da ULTIMA linha do
    log com aquele nome (foi ele que sobrescreveu os outros), entao e essa
    linha que decide para qual empresa ele vai.

    Por padrao roda em SIMULACAO. So move com -Executar.

.PARAMETER LogCsv
    Log "mover_..._executado_....csv" da rodada a reorganizar.
    Se omitido, abre uma janela para escolher.

.PARAMETER Executar
    Sem esta flag = SIMULACAO. Com ela = move de verdade.

.EXAMPLE
    .\Reorganizar-Por-Empresa.ps1 -LogCsv ".\logs\mover_TESTE_DOS_XML_DE_PASTAS_executado_2026-12-09_0904.csv"
    .\Reorganizar-Por-Empresa.ps1 -LogCsv ".\logs\mover_TESTE_DOS_XML_DE_PASTAS_executado_2026-12-09_0904.csv" -Executar
#>

[CmdletBinding()]
param(
    [string]   $LogCsv,
    [switch]   $Executar,
    [string[]] $PastasPadrao = @('TRABALHOS', 'ARQUIVOS DIGITAIS'),
    [string]   $LogDir = (Join-Path $PSScriptRoot 'logs')
)

$ErrorActionPreference = 'Stop'

$interativo = $false
if (-not $LogCsv) {
    $interativo = -not $Executar
    Add-Type -AssemblyName System.Windows.Forms
    $dlg = New-Object System.Windows.Forms.OpenFileDialog
    $dlg.Title = 'Escolha o log CSV da rodada a reorganizar (mover_..._executado_...csv)'
    $dlg.Filter = 'Log CSV (*.csv)|*.csv'
    if (Test-Path $LogDir) { $dlg.InitialDirectory = (Resolve-Path $LogDir).Path }
    if ($dlg.ShowDialog() -ne 'OK') { Write-Host 'Cancelado.'; return }
    $LogCsv = $dlg.FileName
}
if (-not (Test-Path -LiteralPath $LogCsv)) { Write-Error "Log nao encontrado: $LogCsv"; return }

function Get-SubpastaEmpresa([string]$Raiz, [string]$Arquivo, [string[]]$Marcadores) {
    $raizT = $Raiz.TrimEnd('\')
    $dir = [System.IO.Path]::GetDirectoryName($Arquivo)
    if ($dir.Length -le $raizT.Length) { return '' }
    if (-not $dir.StartsWith($raizT + '\', [System.StringComparison]::OrdinalIgnoreCase)) { return '' }
    $rel = $dir.Substring($raizT.Length).Trim('\')
    if (-not $rel) { return '' }
    $segs = $rel.Split('\')
    for ($i = 0; $i -lt $segs.Length; $i++) {
        foreach ($m in $Marcadores) {
            if ($segs[$i].Trim() -ieq $m) {
                if ($i -eq 0) { return '' }
                return ($segs[0..($i - 1)] -join '\')
            }
        }
    }
    return ''
}

# Raiz da origem: o Mover XML v1 nomeia a pasta de destino com o nome da pasta
# de origem, entao a raiz e o trecho do caminho de origem ate essa pasta.
function Get-RaizOrigem([string]$Origem, [string]$NomePastaDestino) {
    $segs = $Origem.Split('\')
    for ($i = 0; $i -lt $segs.Length - 1; $i++) {
        if ($segs[$i] -ieq $NomePastaDestino) { return ($segs[0..$i] -join '\') }
    }
    return $null
}

$inicio = Get-Date
$modo = if ($Executar) { 'EXECUCAO (move de verdade)' } else { 'SIMULACAO (nada sera movido)' }
Write-Host ""
Write-Host "=== Reorganizar XML por empresa ===" -ForegroundColor Cyan
Write-Host ("Modo : {0}" -f $modo) -ForegroundColor $(if ($Executar) {'Yellow'} else {'Green'})
Write-Host ("Log  : {0}" -f $LogCsv)
Write-Host "Lendo o log..."

$linhas = Import-Csv -LiteralPath $LogCsv -Encoding UTF8
Write-Host ("Linhas no log: {0}" -f @($linhas).Count)

# Ultima linha de cada destino vence (foi a que ficou no disco)
$ultimo = @{}
foreach ($l in $linhas) { if ($l.Destino) { $ultimo[$l.Destino] = $l } }

$raizes = @{}
$resultado = New-Object System.Collections.Generic.List[object]
$porEmpresa = @{}
$movidos = 0; $semEmpresa = 0; $naoAchados = 0; $falhas = 0
$pastasCriadas = @{}

foreach ($l in $ultimo.Values) {
    $destAtual = $l.Destino
    $pastaDestino = [System.IO.Path]::GetDirectoryName($destAtual)
    if (-not $raizes.ContainsKey($pastaDestino)) {
        $raizes[$pastaDestino] = Get-RaizOrigem -Origem $l.Origem -NomePastaDestino (Split-Path $pastaDestino -Leaf)
    }
    $raiz = $raizes[$pastaDestino]
    $sub = if ($raiz) { Get-SubpastaEmpresa -Raiz $raiz -Arquivo $l.Origem -Marcadores $PastasPadrao } else { '' }
    if ($sub) { $sub = $sub.Split('\')[0] }   # v3: so a pasta de 1o nivel (ex.: PERFETTO - GRUPO)

    $status = ''; $novo = ''
    if (-not $sub) {
        $status = 'fica (sem empresa no caminho)'; $semEmpresa++
    } elseif (-not (Test-Path -LiteralPath $destAtual)) {
        $status = 'nao encontrado no destino'; $naoAchados++
    } else {
        $novaPasta = Join-Path $pastaDestino $sub
        $novo = Join-Path $novaPasta ([System.IO.Path]::GetFileName($destAtual))
        if ($Executar) {
            try {
                if (-not $pastasCriadas.ContainsKey($novaPasta)) {
                    if (-not (Test-Path -LiteralPath $novaPasta)) { New-Item -ItemType Directory -Path $novaPasta -Force | Out-Null }
                    $pastasCriadas[$novaPasta] = $true
                }
                Move-Item -LiteralPath $destAtual -Destination $novo -Force
                $status = 'movido'
            } catch { $status = "falha: $($_.Exception.Message)"; $falhas++ }
        } else { $status = 'seria movido' }
        if ($status -eq 'movido' -or $status -eq 'seria movido') {
            $movidos++
            $porEmpresa[$sub] = 1 + [int]$porEmpresa[$sub]
        }
    }
    $resultado.Add([pscustomobject]@{
        Arquivo = $l.Arquivo; Empresa = $sub; Status = $status
        DeOnde = $destAtual; ParaOnde = $novo; OrigemOriginal = $l.Origem
    })
}

if (-not (Test-Path $LogDir)) { New-Item -ItemType Directory -Path $LogDir -Force | Out-Null }
$stamp = (Get-Date).ToString('yyyy-MM-dd_HHmm')
$tag = if ($Executar) { 'executado' } else { 'simulacao' }
$saida = Join-Path $LogDir ("reorganizar_${tag}_$stamp.csv")
$resultado | Select-Object Arquivo, Empresa, Status, DeOnde, ParaOnde, OrigemOriginal |
    Export-Csv -LiteralPath $saida -NoTypeInformation -Encoding UTF8

$dur = [math]::Round(((Get-Date) - $inicio).TotalSeconds, 1)
$verbo = if ($Executar) { 'Movidos' } else { 'Seriam movidos' }
Write-Host ""
Write-Host "=== Resultado ===" -ForegroundColor Cyan
Write-Host ("{0}            : {1}" -f $verbo, $movidos)
Write-Host ("Ficam onde estao (sem empresa) : {0}" -f $semEmpresa)
Write-Host ("Nao encontrados no destino     : {0}" -f $naoAchados) -ForegroundColor $(if ($naoAchados) {'Yellow'} else {'Gray'})
Write-Host ("Falhas                         : {0}" -f $falhas) -ForegroundColor $(if ($falhas) {'Red'} else {'Green'})
Write-Host ("Duracao                        : {0}s" -f $dur)
if ($porEmpresa.Count -gt 0) {
    Write-Host ""
    Write-Host "Por empresa:" -ForegroundColor Cyan
    foreach ($k in ($porEmpresa.Keys | Sort-Object)) { Write-Host ("  {0,8}  {1}" -f $porEmpresa[$k], $k) }
}
Write-Host ""
Write-Host ("Log: {0}" -f $saida)
if (-not $Executar) {
    Write-Host ""
    Write-Host ">> Isto foi SIMULACAO. Nada foi movido." -ForegroundColor Green
    Write-Host ">> Confira e rode de novo com -Executar (ou responda S no .bat)." -ForegroundColor Green
}
Write-Host ""

# Modo .bat (escolheu o log pela janela): depois da simulacao, pergunta se executa
if ($interativo -and $movidos -gt 0) {
    $resp = Read-Host ("Mover de verdade esses {0} XML agora? (S/N)" -f $movidos)
    if ($resp -match '^[sS]') { & $PSCommandPath -LogCsv $LogCsv -Executar -PastasPadrao $PastasPadrao -LogDir $LogDir }
    else { Write-Host 'Nada foi movido.' }
}
