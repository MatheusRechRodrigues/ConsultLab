<#
.SYNOPSIS
    Mover XML - RECORTA todos os .xml de uma pasta de empresa (em qualquer
    subpasta) e joga TUDO JUNTO, solto, numa pasta de destino em outro disco,
    nomeada com o nome da empresa. Ignora a estrutura de subpastas.

    v3: por padrao tudo vai solto para <Destino>\<NomeEmpresa>. Com
    -UmaPastaPorSubpasta, cada pasta de 1o nivel da origem vira uma pasta no
    destino (para origem com varios grupos/empresas).

.DESCRIPTION
    Padrao: todos os XML da origem (qualquer subpasta) vao soltos para
        <Destino>\<NomeEmpresa>\*.xml
    Ex.: origem PERFETTO - GRUPO -> tudo junto em <Destino>\PERFETTO - GRUPO.

    Com -UmaPastaPorSubpasta (origem com varios grupos/empresas):
        <Destino>\<pasta de 1o nivel da origem>\*.xml
    Ex.: origem TESTE DOS XML DE PASTAS -> <Destino>\PERFETTO - GRUPO\*.xml,
         <Destino>\ORDETECH\*.xml (sem as subpastas das empresas do grupo).
    XML solto na raiz da origem vai para <Destino>\<NomeEmpresa>.

    ATENCAO: isto MOVE (recorta) - some da origem. Por isso:
      - Por padrao roda em SIMULACAO (nao move nada, so mostra o que faria).
      - So move de verdade com a flag -Executar.
      - Nomes repetidos sao SOBRESCRITOS (decisao do usuario).
      - Gera um log CSV de tudo em .\logs.

.PARAMETER PastaCliente
    Caminho da pasta da empresa a varrer (origem). Ex: \\servidor\Clientes\Agricola Ferrari

.PARAMETER Destino
    Raiz de destino (outro disco). Sera criada a subpasta <Destino>\<NomeEmpresa>.
    Se omitido, tenta ler de config.json (campo "destino").

.PARAMETER NomeEmpresa
    Nome da pasta de destino. Padrao: o nome da propria pasta de origem.

.PARAMETER Executar
    Sem esta flag = SIMULACAO (nada e movido). Com ela = move de verdade.

.PARAMETER LimiteTeste
    Move/simula apenas os N primeiros XML (util para testar). 0 = todos.

.PARAMETER LogDir
    Pasta dos logs. Padrao: .\logs

.PARAMETER UmaPastaPorSubpasta
    Cada pasta de 1o nivel da origem vira uma pasta no destino.

.EXAMPLE
    # So simular (recomendado antes de mover):
    .\Move-Xml.ps1 -PastaCliente "D:\Clientes\Agricola Ferrari" -Destino "E:\XML Organizados"

.EXAMPLE
    # Mover de verdade:
    .\Move-Xml.ps1 -PastaCliente "D:\Clientes\Agricola Ferrari" -Destino "E:\XML Organizados" -Executar
#>

[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)]
    [string] $PastaCliente,
    [string] $Destino,
    [string] $NomeEmpresa,
    [switch] $Executar,
    [int]    $LimiteTeste = 0,
    [string] $ConfigPath = (Join-Path $PSScriptRoot 'config.json'),
    [string] $LogDir     = (Join-Path $PSScriptRoot 'logs'),
    [switch] $UmaPastaPorSubpasta
)

$ErrorActionPreference = 'Stop'

# --------------------------------------------------------------------------
# Config / validacoes
# --------------------------------------------------------------------------
if (Test-Path $ConfigPath) {
    try {
        $cfg = Get-Content -LiteralPath $ConfigPath -Raw -Encoding UTF8 | ConvertFrom-Json
        if (-not $Destino -and $cfg.destino) { $Destino = [string]$cfg.destino }
    } catch { Write-Warning "Nao consegui ler $ConfigPath : $($_.Exception.Message)" }
}

if (-not (Test-Path -LiteralPath $PastaCliente)) {
    Write-Error "Pasta de origem nao encontrada: $PastaCliente"; return
}
if (-not $Destino) {
    Write-Error "Informe -Destino (ou crie config.json com o campo 'destino')."; return
}

if (-not $NomeEmpresa) { $NomeEmpresa = Split-Path -Path $PastaCliente.TrimEnd('\') -Leaf }

$origemFull = [System.IO.Path]::GetFullPath($PastaCliente)
$destEmpresa = Join-Path $Destino $NomeEmpresa
$destFull = [System.IO.Path]::GetFullPath($destEmpresa)

# Seguranca: destino nao pode estar DENTRO da origem (evita mover em si mesmo)
if ($destFull.TrimEnd('\').ToLower().StartsWith($origemFull.TrimEnd('\').ToLower())) {
    Write-Error "O destino nao pode estar dentro da origem. Origem='$origemFull' Destino='$destFull'"; return
}

if (-not (Test-Path $LogDir)) { New-Item -ItemType Directory -Path $LogDir -Force | Out-Null }

# --------------------------------------------------------------------------
# Coletores
# --------------------------------------------------------------------------
$movidos   = New-Object System.Collections.Generic.List[object]
$problemas = New-Object System.Collections.Generic.List[object]
$totalDirs = 0
$sobrescritos = 0

function Add-Problema([string]$Caminho, [string]$Motivo) {
    $problemas.Add([pscustomobject]@{ Caminho = $Caminho; Motivo = $Motivo })
}

# --------------------------------------------------------------------------
# Varredura BFS (acesso negado nao trava, vira problema)
# --------------------------------------------------------------------------
function Get-Xmls([string]$Root) {
    $lista = New-Object System.Collections.Generic.List[string]
    $pilha = New-Object System.Collections.Generic.Stack[string]
    $pilha.Push($Root)
    while ($pilha.Count -gt 0) {
        $dir = $pilha.Pop(); $script:totalDirs++
        try { foreach ($sub in [System.IO.Directory]::EnumerateDirectories($dir)) { $pilha.Push($sub) } }
        catch { Add-Problema $dir "Acesso negado a subpastas: $($_.Exception.Message)"; continue }
        try {
            foreach ($f in [System.IO.Directory]::EnumerateFiles($dir)) {
                if ([System.IO.Path]::GetExtension($f) -ieq '.xml') { $lista.Add($f) }
            }
        } catch { Add-Problema $dir "Acesso negado a arquivos: $($_.Exception.Message)" }
    }
    return $lista
}

# --------------------------------------------------------------------------
# 1a subpasta da origem onde o arquivo esta ('' = solto na raiz da origem)
# --------------------------------------------------------------------------
function Get-PrimeiroNivel([string]$Raiz, [string]$Arquivo) {
    $raizT = $Raiz.TrimEnd('\')
    $dir = [System.IO.Path]::GetDirectoryName($Arquivo)
    if ($dir.Length -le $raizT.Length) { return '' }
    $rel = $dir.Substring($raizT.Length).Trim('\')
    if (-not $rel) { return '' }
    return $rel.Split('\')[0]
}

# --------------------------------------------------------------------------
# Execucao
# --------------------------------------------------------------------------
$inicio = Get-Date
$modo = if ($Executar) { 'EXECUCAO (move de verdade)' } else { 'SIMULACAO (nada sera movido)' }
Write-Host ""
Write-Host "=== Mover XML ===" -ForegroundColor Cyan
Write-Host ("Modo     : {0}" -f $modo) -ForegroundColor $(if ($Executar) {'Yellow'} else {'Green'})
Write-Host ("Empresa  : {0}" -f $NomeEmpresa)
Write-Host ("Origem   : {0}" -f $origemFull)
Write-Host ("Destino  : {0}" -f $destFull)
Write-Host ("Uma pasta por subpasta: {0}" -f $(if ($UmaPastaPorSubpasta) {'SIM'} else {'NAO (tudo solto em ' + $destFull + ')'}))
if ($LimiteTeste -gt 0) { Write-Host ("Limite teste: {0} XML" -f $LimiteTeste) -ForegroundColor Yellow }
Write-Host ""

$xmls = Get-Xmls -Root $PastaCliente
if ($LimiteTeste -gt 0 -and $xmls.Count -gt $LimiteTeste) { $xmls = $xmls[0..($LimiteTeste - 1)] }

$totalBytes = 0
$pastasCriadas = @{}
$porEmpresa = @{}

foreach ($src in $xmls) {
    $nome = [System.IO.Path]::GetFileName($src)
    $sub  = if ($UmaPastaPorSubpasta) { Get-PrimeiroNivel -Raiz $PastaCliente -Arquivo $src } else { '' }
    $destPasta = if ($sub) { Join-Path $Destino $sub } else { $destEmpresa }
    $dst  = Join-Path $destPasta $nome
    $jaExiste = Test-Path -LiteralPath $dst

    try {
        $len = (New-Object System.IO.FileInfo($src)).Length
    } catch { $len = 0 }

    if ($Executar) {
        try {
            if (-not $pastasCriadas.ContainsKey($destPasta)) {
                if (-not (Test-Path -LiteralPath $destPasta)) { New-Item -ItemType Directory -Path $destPasta -Force | Out-Null }
                $pastasCriadas[$destPasta] = $true
            }
            Move-Item -LiteralPath $src -Destination $dst -Force
        } catch {
            Add-Problema $src "Falha ao mover: $($_.Exception.Message)"
            continue
        }
    }

    if ($jaExiste) { $script:sobrescritos++ }
    $totalBytes += $len
    $chaveEmp = if ($sub) { $sub } else { $NomeEmpresa }
    $porEmpresa[$chaveEmp] = 1 + [int]$porEmpresa[$chaveEmp]
    $movidos.Add([pscustomobject]@{
        Arquivo      = $nome
        Empresa      = $chaveEmp
        Origem       = $src
        Destino      = $dst
        Sobrescrito  = $jaExiste
        TamanhoBytes = $len
    })
}

# --------------------------------------------------------------------------
# Log CSV
# --------------------------------------------------------------------------
$stamp = (Get-Date).ToString('yyyy-MM-dd_HHmm')
$tag = if ($Executar) { 'executado' } else { 'simulacao' }
$empresaSlug = ($NomeEmpresa -replace '[^\w\-]', '_')
$logCsv = Join-Path $LogDir ("mover_${empresaSlug}_${tag}_$stamp.csv")
if ($movidos.Count -gt 0) {
    $movidos | Select-Object Arquivo, Empresa, Origem, Destino, Sobrescrito, TamanhoBytes |
        Export-Csv -LiteralPath $logCsv -NoTypeInformation -Encoding UTF8
}
if ($problemas.Count -gt 0) {
    $logProb = Join-Path $LogDir ("problemas_${empresaSlug}_$stamp.txt")
    $problemas | ForEach-Object { "{0}`t{1}" -f $_.Caminho, $_.Motivo } | Set-Content -LiteralPath $logProb -Encoding UTF8
}

# --------------------------------------------------------------------------
# Resumo
# --------------------------------------------------------------------------
$fim = Get-Date
$dur = [math]::Round(($fim - $inicio).TotalSeconds, 1)
$totalMB = [math]::Round($totalBytes / 1MB, 2)
$verbo = if ($Executar) { 'Movidos' } else { 'Seriam movidos' }

Write-Host "=== Resultado ===" -ForegroundColor Cyan
Write-Host ("{0}        : {1} XML ({2} MB)" -f $verbo, $movidos.Count, $totalMB)
Write-Host ("Sobrescritos    : {0}" -f $sobrescritos) -ForegroundColor $(if ($sobrescritos) {'Yellow'} else {'Gray'})
Write-Host ("Pastas visitadas: {0}" -f $totalDirs)
Write-Host ("Problemas       : {0}" -f $problemas.Count) -ForegroundColor $(if ($problemas.Count) {'Red'} else {'Green'})
Write-Host ("Duracao         : {0}s" -f $dur)
if ($porEmpresa.Count -gt 0) {
    Write-Host ""
    Write-Host "Por empresa:" -ForegroundColor Cyan
    foreach ($k in ($porEmpresa.Keys | Sort-Object)) { Write-Host ("  {0,8}  {1}" -f $porEmpresa[$k], $k) }
}
Write-Host ""
if ($movidos.Count -gt 0) { Write-Host ("Log: {0}" -f $logCsv) }

if (-not $Executar) {
    Write-Host ""
    Write-Host ">> Isto foi SIMULACAO. Nada foi movido." -ForegroundColor Green
    Write-Host ">> Confira o log e, quando estiver certo, rode de novo com -Executar." -ForegroundColor Green
}
Write-Host ""
