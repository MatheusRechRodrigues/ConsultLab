<#
.SYNOPSIS
    Varredura XML - varre caminhos da rede em busca de arquivos .xml SOLTOS
    (abertos, nao compactados), conta por pasta, soma tamanho e gera
    relatorios. Somente leitura: nao move, nao extrai, nao apaga nada.

.DESCRIPTION
    Objetivo: tirar o peso da rede. XML ocupa muito espaco. Orientamos os
    colaboradores a NAO deixar XML solto nos compartilhamentos (o certo e
    zipar), mas ainda acontece. Este script localiza os XML soltos e diz
    onde estao, quantos e quanto pesam - com destaque para as pastas que
    acumulam milhares.

    Zips sao IGNORADOS de proposito: pasta/arquivo zipado esta correto,
    e justamente o estado desejado. So interessam os XML abertos.

    Pastas sem permissao de acesso (firewall/ACL) nao travam o script:
    elas vao para a lista de inacessiveis no relatorio.

.PARAMETER Paths
    Um ou mais caminhos para varrer. Ex: \\servidor\compartilhamento , Z:\
    Se omitido, usa os caminhos do config.json ao lado do script.

.PARAMETER ConfigPath
    Caminho de um JSON de configuracao. Padrao: .\config.json

.PARAMETER OutputDir
    Pasta de saida dos relatorios. Padrao: .\relatorios

.PARAMETER LimiteAlerta
    A partir de quantos XML numa mesma pasta ela e marcada como "acumulo".
    Padrao: 1000.

.EXAMPLE
    .\Scan-Xml.ps1 -Paths "\\servidor\financeiro","\\servidor\fiscal"

.EXAMPLE
    .\Scan-Xml.ps1            # usa config.json
#>

[CmdletBinding()]
param(
    [string[]] $Paths,
    [string]   $ConfigPath   = (Join-Path $PSScriptRoot 'config.json'),
    [string]   $OutputDir    = (Join-Path $PSScriptRoot 'relatorios'),
    [int]      $LimiteAlerta = 1000,
    [ValidateSet('xml','zip')]
    [string]   $Alvo         = 'xml'
)

$ErrorActionPreference = 'Stop'

# ---------------------------------------------------------------------------
# Alvo da varredura: 'xml' (soltos, padrao) ou 'zip' (arquivos compactados).
# So troca a extensao procurada e os rotulos dos relatorios.
# ---------------------------------------------------------------------------
$Alvo        = $Alvo.ToLower()
$ExtAlvo     = ".$Alvo"
if ($Alvo -eq 'zip') {
    $RotuloLongo = 'arquivos ZIP'
    $RotuloCurto = 'ZIP'
    $NotaModo    = 'Apenas arquivos .zip (XML soltos sao ignorados)'
} else {
    $RotuloLongo = 'XML soltos'
    $RotuloCurto = 'XML'
    $NotaModo    = 'Apenas XML soltos (zips sao ignorados de proposito)'
}

# ---------------------------------------------------------------------------
# Configuracao
# ---------------------------------------------------------------------------
if (-not $Paths -or $Paths.Count -eq 0) {
    if (Test-Path $ConfigPath) {
        try {
            $cfg = Get-Content -LiteralPath $ConfigPath -Raw -Encoding UTF8 | ConvertFrom-Json
            if ($cfg.paths)             { $Paths = @($cfg.paths) }
            if ($null -ne $cfg.limiteAlerta) { $LimiteAlerta = [int]$cfg.limiteAlerta }
            if ($cfg.alvo -and -not $PSBoundParameters.ContainsKey('Alvo')) {
                $a = ([string]$cfg.alvo).ToLower()
                if ($a -in @('xml','zip')) {
                    $Alvo = $a; $ExtAlvo = ".$Alvo"
                    if ($Alvo -eq 'zip') { $RotuloLongo='arquivos ZIP'; $RotuloCurto='ZIP'; $NotaModo='Apenas arquivos .zip (XML soltos sao ignorados)' }
                    else                 { $RotuloLongo='XML soltos'; $RotuloCurto='XML'; $NotaModo='Apenas XML soltos (zips sao ignorados de proposito)' }
                }
            }
        } catch {
            Write-Warning "Nao consegui ler $ConfigPath : $($_.Exception.Message)"
        }
    }
}

if (-not $Paths -or $Paths.Count -eq 0) {
    Write-Error "Nenhum caminho informado. Use -Paths ou crie um config.json (veja config.example.json)."
    return
}

if (-not (Test-Path $OutputDir)) {
    New-Item -ItemType Directory -Path $OutputDir -Force | Out-Null
}

# ---------------------------------------------------------------------------
# Coletores
# ---------------------------------------------------------------------------
$xmlDetalhe   = New-Object System.Collections.Generic.List[object]  # 1 linha por XML solto
$inacessiveis = New-Object System.Collections.Generic.List[object]  # pastas/arquivos negados
$totalDirs = 0

function Add-Inacessivel {
    param([string]$Caminho, [string]$Motivo)
    $inacessiveis.Add([pscustomobject]@{ Caminho = $Caminho; Motivo = $Motivo })
}

# No modo zip precisamos abrir cada .zip e contar quantos .xml existem dentro
# (em qualquer subpasta do zip). So le o indice interno do zip - NAO extrai.
if ($Alvo -eq 'zip') {
    Add-Type -AssemblyName System.IO.Compression.FileSystem
}

# Retorna a quantidade de arquivos .xml dentro de um .zip, ou -1 se nao der
# para abrir (corrompido/travado/nao e zip de verdade).
function Get-XmlCountInZip {
    param([string]$ZipPath)
    $za = $null
    try {
        $za = [System.IO.Compression.ZipFile]::OpenRead($ZipPath)
        $n = 0
        foreach ($e in $za.Entries) {
            # $e.Name e vazio em entradas de pasta; conta so os arquivos .xml
            if ($e.Name -and ([System.IO.Path]::GetExtension($e.Name) -ieq '.xml')) { $n++ }
        }
        return $n
    } catch {
        return -1
    } finally {
        if ($za) { $za.Dispose() }
    }
}

# ---------------------------------------------------------------------------
# Varredura robusta (BFS) - trata acesso negado por pasta, nao por tudo
# ---------------------------------------------------------------------------
function Invoke-Scan {
    param([string]$Root)

    $pilha = New-Object System.Collections.Generic.Stack[string]
    $pilha.Push($Root)

    while ($pilha.Count -gt 0) {
        $dir = $pilha.Pop()
        $script:totalDirs++

        # Subpastas
        try {
            foreach ($sub in [System.IO.Directory]::EnumerateDirectories($dir)) {
                $pilha.Push($sub)
            }
        } catch [System.UnauthorizedAccessException] {
            Add-Inacessivel $dir 'Acesso negado (permissao/ACL)'
            continue
        } catch [System.IO.DirectoryNotFoundException] {
            Add-Inacessivel $dir 'Nao encontrado / rede indisponivel'
            continue
        } catch {
            Add-Inacessivel $dir $_.Exception.Message
            continue
        }

        # Arquivos alvo (xml soltos OU zips, conforme $Alvo)
        try {
            foreach ($file in [System.IO.Directory]::EnumerateFiles($dir)) {
                if ([System.IO.Path]::GetExtension($file) -ieq $ExtAlvo) {

                    # No modo zip: abre e so aceita zips que tenham >= 1 .xml dentro
                    $xmlDentro = $null
                    if ($Alvo -eq 'zip') {
                        $xmlDentro = Get-XmlCountInZip $file
                        if ($xmlDentro -lt 0) {
                            Add-Inacessivel $file 'ZIP ilegivel (corrompido/travado/nao e zip)'
                            continue
                        }
                        if ($xmlDentro -eq 0) {
                            continue   # zip sem nenhum XML dentro: ignorado de proposito
                        }
                    }

                    try {
                        $fi = New-Object System.IO.FileInfo($file)
                        $xmlDetalhe.Add([pscustomobject]@{
                            Pasta        = $dir
                            Arquivo      = [System.IO.Path]::GetFileName($file)
                            TamanhoBytes = $fi.Length
                            Modificado   = $fi.LastWriteTime
                            XmlDentro    = $xmlDentro
                        })
                    } catch {
                        Add-Inacessivel $file "$RotuloCurto ilegivel: $($_.Exception.Message)"
                    }
                }
            }
        } catch [System.UnauthorizedAccessException] {
            Add-Inacessivel $dir 'Acesso negado aos arquivos (permissao/ACL)'
        } catch {
            Add-Inacessivel $dir $_.Exception.Message
        }
    }
}

# ---------------------------------------------------------------------------
# Execucao
# ---------------------------------------------------------------------------
$inicio = Get-Date
Write-Host ""
Write-Host ("=== Varredura XML ({0}) ===" -f $NotaModo) -ForegroundColor Cyan
Write-Host ("Inicio: {0}" -f $inicio)
Write-Host ("Limite de alerta por pasta: {0} XML" -f $LimiteAlerta)
Write-Host ""

foreach ($p in $Paths) {
    Write-Host ("-> Varrendo: {0}" -f $p) -ForegroundColor Yellow
    if (-not (Test-Path -LiteralPath $p)) {
        Add-Inacessivel $p 'Caminho inexistente ou rede/VPN fora do ar'
        Write-Host ("   [!] inacessivel: {0}" -f $p) -ForegroundColor Red
        continue
    }
    Invoke-Scan -Root $p
}

# ---------------------------------------------------------------------------
# Agregacoes
# ---------------------------------------------------------------------------
$totalXml   = $xmlDetalhe.Count
$totalBytes = ($xmlDetalhe | Measure-Object -Property TamanhoBytes -Sum).Sum
if (-not $totalBytes) { $totalBytes = 0 }

# Total de .xml encontrados dentro dos zips (so no modo zip)
$totalXmlDentro = 0
if ($Alvo -eq 'zip') {
    $totalXmlDentro = ($xmlDetalhe | Measure-Object -Property XmlDentro -Sum).Sum
    if (-not $totalXmlDentro) { $totalXmlDentro = 0 }
}

$porPasta = $xmlDetalhe | Group-Object Pasta | ForEach-Object {
    $bytes = ($_.Group | Measure-Object -Property TamanhoBytes -Sum).Sum
    if (-not $bytes) { $bytes = 0 }
    $xmlIn = $null
    if ($Alvo -eq 'zip') {
        $xmlIn = ($_.Group | Measure-Object -Property XmlDentro -Sum).Sum
        if (-not $xmlIn) { $xmlIn = 0 }
    }
    [pscustomobject]@{
        Pasta         = $_.Name
        QtdXml        = $_.Count
        XmlDentro     = $xmlIn
        TamanhoMB     = [math]::Round($bytes / 1MB, 2)
        Acumulo       = ($_.Count -ge $LimiteAlerta)
    }
} | Sort-Object TamanhoMB -Descending

$pastasAcumulo = @($porPasta | Where-Object { $_.Acumulo })

# ---------------------------------------------------------------------------
# Saida: CSVs
# ---------------------------------------------------------------------------
$stamp = (Get-Date).ToString('yyyy-MM-dd_HHmm')
$csvDetalhe = Join-Path $OutputDir "${Alvo}_detalhado_$stamp.csv"
$csvPasta   = Join-Path $OutputDir "${Alvo}_por_pasta_$stamp.csv"
$txtInac    = Join-Path $OutputDir "inacessiveis_${Alvo}_$stamp.txt"
$htmlPath   = Join-Path $OutputDir "relatorio_${Alvo}_$stamp.html"

$xmlDetalhe | Sort-Object TamanhoBytes -Descending | Select-Object Pasta, Arquivo,
    @{n='TamanhoMB';e={[math]::Round($_.TamanhoBytes/1MB,3)}}, TamanhoBytes, XmlDentro, Modificado |
    Export-Csv -LiteralPath $csvDetalhe -NoTypeInformation -Encoding UTF8

$porPasta | Export-Csv -LiteralPath $csvPasta -NoTypeInformation -Encoding UTF8

if ($inacessiveis.Count -gt 0) {
    $inacessiveis | ForEach-Object { "{0}`t{1}" -f $_.Caminho, $_.Motivo } |
        Set-Content -LiteralPath $txtInac -Encoding UTF8
}

# ---------------------------------------------------------------------------
# Saida: HTML (relatorio legivel)
# ---------------------------------------------------------------------------
$totalMB = [math]::Round($totalBytes / 1MB, 2)
$totalGB = [math]::Round($totalBytes / 1GB, 2)
$fim = Get-Date
$dur = [math]::Round(($fim - $inicio).TotalSeconds, 1)

$topPasta = $porPasta | Select-Object -First 50

function HtmlEnc([string]$s) {
    if ($null -eq $s) { return '' }
    return [System.Net.WebUtility]::HtmlEncode($s)
}

# Converte um caminho do Windows (local ou UNC) para URL file:// que o
# navegador usa para abrir a pasta no Explorer.
function ToFileUrl([string]$path) {
    if ([string]::IsNullOrWhiteSpace($path)) { return '' }
    try { return ([System.Uri]$path).AbsoluteUri } catch { return '' }
}

$ehZip = ($Alvo -eq 'zip')

$rowsPasta = ($topPasta | ForEach-Object {
    $cls = ''
    if ($_.Acumulo) { $cls = " class='alerta'" }
    $url = ToFileUrl $_.Pasta
    $btn = if ($url) { " <a class='btn' href='$(HtmlEnc $url)' title='Abrir esta pasta'>abrir</a>" } else { '' }
    $colXmlIn = if ($ehZip) { "<td class='n'>$($_.XmlDentro)</td>" } else { '' }
    "<tr$cls><td class='p'>$(HtmlEnc $_.Pasta)$btn</td><td class='n b'>$($_.QtdXml)</td>$colXmlIn<td class='n'>$($_.TamanhoMB)</td></tr>"
}) -join "`n"

$rowsInac = ''
if ($inacessiveis.Count -gt 0) {
    $rowsInac = ($inacessiveis | ForEach-Object {
        "<tr><td class='p'>$(HtmlEnc $_.Caminho)</td><td>$(HtmlEnc $_.Motivo)</td></tr>"
    }) -join "`n"
}

$pathsHtml = ($Paths | ForEach-Object { "<li>$(HtmlEnc $_)</li>" }) -join ''

$html = @"
<!DOCTYPE html>
<html lang="pt-br"><head><meta charset="utf-8">
<title>Varredura $RotuloCurto - $stamp</title>
<style>
 body{font-family:Segoe UI,Arial,sans-serif;margin:24px;color:#1a1a1a;background:#fafafa}
 h1{font-size:22px;margin:0 0 4px} h2{font-size:16px;margin:28px 0 8px;border-bottom:2px solid #e3e3e3;padding-bottom:4px}
 .sub{color:#666;font-size:13px;margin-bottom:18px}
 .cards{display:flex;gap:14px;flex-wrap:wrap;margin:16px 0}
 .card{background:#fff;border:1px solid #e3e3e3;border-radius:10px;padding:14px 18px;min-width:150px}
 .card .v{font-size:26px;font-weight:700;color:#0b5} .card .v.warn{color:#c0392b}
 .card .l{font-size:12px;color:#666;text-transform:uppercase;letter-spacing:.04em}
 table{border-collapse:collapse;width:100%;background:#fff;font-size:13px}
 th,td{border:1px solid #e3e3e3;padding:6px 9px;text-align:left}
 th{background:#f3f3f3} td.n{text-align:right;font-variant-numeric:tabular-nums} td.b{font-weight:700}
 td.p{font-family:Consolas,monospace;font-size:12px;word-break:break-all}
 a.btn{margin-left:8px;font-family:Segoe UI,Arial,sans-serif;font-size:11px;color:#06c;text-decoration:none}
 a.btn:hover{text-decoration:underline}
 tr.alerta td{background:#fdecea} tr.alerta td.b{color:#c0392b}
 ul{margin:4px 0 0 18px;font-family:Consolas,monospace;font-size:12px}
 .foot{color:#999;font-size:12px;margin-top:30px}
</style></head><body>
<h1>Relatorio de Varredura &mdash; $RotuloLongo</h1>
<div class="sub">$NotaModo &middot; gerado em $fim &middot; duracao ${dur}s &middot; $totalDirs pastas visitadas</div>
<div><b>Caminhos varridos:</b><ul>$pathsHtml</ul></div>

<div class="cards">
 <div class="card"><div class="v">$totalXml</div><div class="l">$RotuloLongo</div></div>
 $(if($ehZip){"<div class='card'><div class='v'>$totalXmlDentro</div><div class='l'>XML dentro dos zips</div></div>"})
 <div class="card"><div class="v $(if($pastasAcumulo.Count){'warn'})">$($pastasAcumulo.Count)</div><div class="l">Pastas com &ge; $LimiteAlerta</div></div>
 <div class="card"><div class="v">$totalMB MB</div><div class="l">Peso total ($totalGB GB)</div></div>
 <div class="card"><div class="v $(if($inacessiveis.Count){'warn'})">$($inacessiveis.Count)</div><div class="l">Caminhos inacessiveis</div></div>
</div>

<h2>$RotuloLongo por pasta (top 50, por tamanho) &mdash; linhas em vermelho = acumulo (&ge; $LimiteAlerta)</h2>
<table><tr><th>Pasta</th><th>Qtd $RotuloCurto</th>$(if($ehZip){'<th>XML dentro</th>'})<th>Tamanho (MB)</th></tr>
$rowsPasta
</table>

$(if($rowsInac){"<h2>Inacessiveis - precisam de permissao / rede</h2><table><tr><th>Caminho</th><th>Motivo</th></tr>$rowsInac</table>"})

<div class="foot">Somente leitura. $NotaModo. CSVs completos na mesma pasta.</div>
</body></html>
"@

$html | Set-Content -LiteralPath $htmlPath -Encoding UTF8

# ---------------------------------------------------------------------------
# Resumo no console
# ---------------------------------------------------------------------------
Write-Host ""
Write-Host "=== Resultado ===" -ForegroundColor Cyan
Write-Host ("{0,-18}: {1}" -f $RotuloLongo, $totalXml)
if ($Alvo -eq 'zip') { Write-Host ("XML dentro dos zips: {0}" -f $totalXmlDentro) }
Write-Host ("Peso total        : {0} MB ({1} GB)" -f $totalMB, $totalGB)
Write-Host ("Pastas com acumulo: {0}  (>= {1} {2})" -f $pastasAcumulo.Count, $LimiteAlerta, $RotuloCurto) -ForegroundColor $(if($pastasAcumulo.Count){'Yellow'}else{'Green'})
Write-Host ("Pastas visitadas  : {0}" -f $totalDirs)
Write-Host ("Inacessiveis      : {0}" -f $inacessiveis.Count) -ForegroundColor $(if($inacessiveis.Count){'Red'}else{'Green'})

if ($pastasAcumulo.Count -gt 0) {
    Write-Host ""
    Write-Host "Maiores acumulos:" -ForegroundColor Yellow
    $pastasAcumulo | Select-Object -First 10 | ForEach-Object {
        Write-Host ("  {0,7} {1}  {2,8} MB  {3}" -f $_.QtdXml, $RotuloCurto, $_.TamanhoMB, $_.Pasta)
    }
}

Write-Host ""
Write-Host "Relatorios salvos em:" -ForegroundColor Cyan
Write-Host ("  HTML     : {0}" -f $htmlPath)
Write-Host ("  Detalhe  : {0}" -f $csvDetalhe)
Write-Host ("  Por pasta: {0}" -f $csvPasta)
if ($inacessiveis.Count -gt 0) {
    Write-Host ("  Negados  : {0}" -f $txtInac) -ForegroundColor Yellow
    Write-Host ""
    Write-Host "Me passe os caminhos do 'inacessiveis' para liberarmos acesso/permissao." -ForegroundColor Yellow
}
Write-Host ""
