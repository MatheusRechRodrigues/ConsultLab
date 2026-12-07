<#
.SYNOPSIS
    Interface grafica (janela Windows) para a Varredura XML/ZIP da Consult.

    Escolha a pasta, escolha o modo (ZIP que contem XML / XML soltos),
    clique Escanear e veja o resultado na MESMA tela. Duplo-clique numa
    linha abre a pasta no Explorer. Somente leitura: nao move, nao extrai,
    nao apaga nada.

.DESCRIPTION
    Usa a mesma logica do Scan-Xml.ps1:
      - BFS robusto (acesso negado nao trava, vai para "inacessiveis").
      - Modo 'zip': abre cada .zip, conta os .xml dentro e so mostra os
        que tem >= 1 XML (os demais sao descartados).
      - Modo 'xml': lista os .xml soltos.
    O scan roda num runspace separado para a janela NAO congelar.

.NOTES
    Rode no PowerShell (de preferencia Windows PowerShell / STA):
        powershell -ExecutionPolicy Bypass -STA -File .\Scan-Xml-GUI.ps1
#>

Add-Type -AssemblyName System.Windows.Forms
Add-Type -AssemblyName System.Drawing
Add-Type -AssemblyName System.IO.Compression.FileSystem

[System.Windows.Forms.Application]::EnableVisualStyles()

# ===========================================================================
# Logica do scan (roda num runspace para nao travar a UI)
# ===========================================================================
$ScanScript = {
    param([string]$Root, [string]$Alvo)

    Add-Type -AssemblyName System.IO.Compression.FileSystem | Out-Null
    $ExtAlvo = ".$Alvo"
    $det  = New-Object System.Collections.Generic.List[object]
    $inac = New-Object System.Collections.Generic.List[object]
    $dirs = 0

    function Get-XmlCountInZip([string]$zip) {
        $za = $null
        try {
            $za = [System.IO.Compression.ZipFile]::OpenRead($zip)
            $n = 0
            foreach ($e in $za.Entries) {
                if ($e.Name -and ([System.IO.Path]::GetExtension($e.Name) -ieq '.xml')) { $n++ }
            }
            return $n
        } catch { return -1 } finally { if ($za) { $za.Dispose() } }
    }

    $stack = New-Object System.Collections.Generic.Stack[string]
    $stack.Push($Root)
    while ($stack.Count -gt 0) {
        $d = $stack.Pop(); $dirs++
        try {
            foreach ($s in [System.IO.Directory]::EnumerateDirectories($d)) { $stack.Push($s) }
        } catch {
            $inac.Add([pscustomobject]@{ Caminho = $d; Motivo = $_.Exception.Message }); continue
        }
        try {
            foreach ($f in [System.IO.Directory]::EnumerateFiles($d)) {
                if ([System.IO.Path]::GetExtension($f) -ieq $ExtAlvo) {
                    $xin = $null
                    if ($Alvo -eq 'zip') {
                        $xin = Get-XmlCountInZip $f
                        if ($xin -lt 0) { $inac.Add([pscustomobject]@{ Caminho = $f; Motivo = 'ZIP ilegivel (corrompido/travado)' }); continue }
                        if ($xin -eq 0) { continue }
                    }
                    try {
                        $fi = New-Object System.IO.FileInfo($f)
                        $det.Add([pscustomobject]@{
                            Pasta        = $d
                            Arquivo      = [System.IO.Path]::GetFileName($f)
                            TamanhoMB    = [math]::Round($fi.Length / 1MB, 3)
                            TamanhoBytes = $fi.Length
                            XmlDentro    = $xin
                            Modificado   = $fi.LastWriteTime
                        })
                    } catch { $inac.Add([pscustomobject]@{ Caminho = $f; Motivo = $_.Exception.Message }) }
                }
            }
        } catch {
            $inac.Add([pscustomobject]@{ Caminho = $d; Motivo = $_.Exception.Message })
        }
    }

    $sorted  = @($det | Sort-Object TamanhoBytes -Descending)
    $totBytes = ($det | Measure-Object -Property TamanhoBytes -Sum).Sum; if (-not $totBytes) { $totBytes = 0 }
    $totXmlIn = 0
    if ($Alvo -eq 'zip') { $totXmlIn = ($det | Measure-Object -Property XmlDentro -Sum).Sum; if (-not $totXmlIn) { $totXmlIn = 0 } }

    [pscustomobject]@{
        Rows           = $sorted
        Total          = $det.Count
        TotalMB        = [math]::Round($totBytes / 1MB, 2)
        TotalXmlDentro = $totXmlIn
        Dirs           = $dirs
        Inacessiveis   = $inac.Count
        InacList       = $inac.ToArray()
    }
}

# ===========================================================================
# Janela
# ===========================================================================
$form               = New-Object System.Windows.Forms.Form
$form.Text          = 'Varredura XML / ZIP - Consult'
$form.Size          = New-Object System.Drawing.Size(980, 640)
$form.StartPosition = 'CenterScreen'
$form.MinimumSize   = New-Object System.Drawing.Size(760, 460)
$form.Font          = New-Object System.Drawing.Font('Segoe UI', 9)

# --- Linha 1: pasta ---
$lblPasta = New-Object System.Windows.Forms.Label
$lblPasta.Text = 'Pasta a escanear:'; $lblPasta.AutoSize = $true
$lblPasta.Location = New-Object System.Drawing.Point(14, 18)
$form.Controls.Add($lblPasta)

$txtPasta = New-Object System.Windows.Forms.TextBox
$txtPasta.Location = New-Object System.Drawing.Point(120, 15)
$txtPasta.Size     = New-Object System.Drawing.Size(620, 24)
$txtPasta.Anchor   = 'Top,Left,Right'
$form.Controls.Add($txtPasta)

$btnProcurar = New-Object System.Windows.Forms.Button
$btnProcurar.Text = 'Procurar...'
$btnProcurar.Location = New-Object System.Drawing.Point(748, 14)
$btnProcurar.Size = New-Object System.Drawing.Size(100, 26)
$btnProcurar.Anchor = 'Top,Right'
$form.Controls.Add($btnProcurar)

$btnAbrirPasta = New-Object System.Windows.Forms.Button
$btnAbrirPasta.Text = 'Abrir no Explorer'
$btnAbrirPasta.Location = New-Object System.Drawing.Point(854, 14)
$btnAbrirPasta.Size = New-Object System.Drawing.Size(108, 26)
$btnAbrirPasta.Anchor = 'Top,Right'
$form.Controls.Add($btnAbrirPasta)

# --- Linha 2: modo + acoes ---
$grpModo = New-Object System.Windows.Forms.GroupBox
$grpModo.Text = 'O que procurar'
$grpModo.Location = New-Object System.Drawing.Point(14, 50)
$grpModo.Size = New-Object System.Drawing.Size(360, 54)
$form.Controls.Add($grpModo)

$rbZip = New-Object System.Windows.Forms.RadioButton
$rbZip.Text = 'ZIP que contem XML'; $rbZip.AutoSize = $true; $rbZip.Checked = $true
$rbZip.Location = New-Object System.Drawing.Point(14, 22)
$grpModo.Controls.Add($rbZip)

$rbXml = New-Object System.Windows.Forms.RadioButton
$rbXml.Text = 'XML soltos'; $rbXml.AutoSize = $true
$rbXml.Location = New-Object System.Drawing.Point(190, 22)
$grpModo.Controls.Add($rbXml)

$btnEscanear = New-Object System.Windows.Forms.Button
$btnEscanear.Text = 'Escanear'
$btnEscanear.Location = New-Object System.Drawing.Point(390, 62)
$btnEscanear.Size = New-Object System.Drawing.Size(120, 32)
$btnEscanear.BackColor = [System.Drawing.Color]::FromArgb(0, 150, 90)
$btnEscanear.ForeColor = [System.Drawing.Color]::White
$btnEscanear.FlatStyle = 'Flat'
$form.Controls.Add($btnEscanear)

$btnExportar = New-Object System.Windows.Forms.Button
$btnExportar.Text = 'Exportar CSV'
$btnExportar.Location = New-Object System.Drawing.Point(518, 64)
$btnExportar.Size = New-Object System.Drawing.Size(110, 28)
$btnExportar.Enabled = $false
$form.Controls.Add($btnExportar)

$prog = New-Object System.Windows.Forms.ProgressBar
$prog.Location = New-Object System.Drawing.Point(640, 66)
$prog.Size = New-Object System.Drawing.Size(322, 24)
$prog.Style = 'Marquee'; $prog.MarqueeAnimationSpeed = 0; $prog.Anchor = 'Top,Left,Right'
$form.Controls.Add($prog)

# --- Resumo ---
$lblResumo = New-Object System.Windows.Forms.Label
$lblResumo.Text = 'Pronto. Escolha uma pasta e clique Escanear.'
$lblResumo.AutoSize = $false
$lblResumo.Location = New-Object System.Drawing.Point(14, 112)
$lblResumo.Size = New-Object System.Drawing.Size(948, 22)
$lblResumo.Anchor = 'Top,Left,Right'
$lblResumo.ForeColor = [System.Drawing.Color]::FromArgb(60, 60, 60)
$form.Controls.Add($lblResumo)

# --- Grade de resultados ---
$grid = New-Object System.Windows.Forms.DataGridView
$grid.Location = New-Object System.Drawing.Point(14, 138)
$grid.Size = New-Object System.Drawing.Size(948, 448)
$grid.Anchor = 'Top,Bottom,Left,Right'
$grid.ReadOnly = $true
$grid.AllowUserToAddRows = $false
$grid.AllowUserToDeleteRows = $false
$grid.SelectionMode = 'FullRowSelect'
$grid.AutoSizeColumnsMode = 'Fill'
$grid.RowHeadersVisible = $false
$grid.BackgroundColor = [System.Drawing.Color]::White
$grid.AllowUserToResizeRows = $false
$form.Controls.Add($grid)

# Dica no rodape
$lblDica = New-Object System.Windows.Forms.Label
$lblDica.Text = 'Dica: clique no botao "Abrir" (ou duplo-clique na linha) para abrir a pasta do arquivo no Explorer.'
$lblDica.AutoSize = $true
$lblDica.Location = New-Object System.Drawing.Point(14, 590)
$lblDica.Anchor = 'Bottom,Left'
$lblDica.ForeColor = [System.Drawing.Color]::Gray
$form.Controls.Add($lblDica)

# ===========================================================================
# Estado
# ===========================================================================
$script:ps      = $null
$script:handle  = $null
$script:rs      = $null
$script:inicio  = $null
$script:ultimo  = $null   # ultimo resultado, para exportar

$timer = New-Object System.Windows.Forms.Timer
$timer.Interval = 300

function Set-Rodando([bool]$on) {
    $btnEscanear.Enabled = -not $on
    $btnProcurar.Enabled = -not $on
    $rbZip.Enabled = -not $on
    $rbXml.Enabled = -not $on
    if ($on) { $prog.MarqueeAnimationSpeed = 30 } else { $prog.MarqueeAnimationSpeed = 0 }
}

function Build-Columns([bool]$ehZip) {
    $grid.Columns.Clear()
    $grid.AutoGenerateColumns = $false
    $grid.DataSource = $null

    $cArq = New-Object System.Windows.Forms.DataGridViewTextBoxColumn
    $cArq.HeaderText = 'Arquivo'; $cArq.Name = 'Arquivo'; $cArq.FillWeight = 26
    $grid.Columns.Add($cArq) | Out-Null

    $cMB = New-Object System.Windows.Forms.DataGridViewTextBoxColumn
    $cMB.HeaderText = 'Tamanho (MB)'; $cMB.Name = 'TamanhoMB'; $cMB.FillWeight = 12
    $cMB.DefaultCellStyle.Alignment = 'MiddleRight'
    $grid.Columns.Add($cMB) | Out-Null

    if ($ehZip) {
        $cXin = New-Object System.Windows.Forms.DataGridViewTextBoxColumn
        $cXin.HeaderText = 'XML dentro'; $cXin.Name = 'XmlDentro'; $cXin.FillWeight = 10
        $cXin.DefaultCellStyle.Alignment = 'MiddleRight'
        $grid.Columns.Add($cXin) | Out-Null
    }

    $cMod = New-Object System.Windows.Forms.DataGridViewTextBoxColumn
    $cMod.HeaderText = 'Modificado'; $cMod.Name = 'Modificado'; $cMod.FillWeight = 14
    $grid.Columns.Add($cMod) | Out-Null

    $cPasta = New-Object System.Windows.Forms.DataGridViewTextBoxColumn
    $cPasta.HeaderText = 'Pasta'; $cPasta.Name = 'Pasta'; $cPasta.FillWeight = 36
    $grid.Columns.Add($cPasta) | Out-Null

    # Coluna de botao "Abrir" no fim da tabela
    $cAbrir = New-Object System.Windows.Forms.DataGridViewButtonColumn
    $cAbrir.HeaderText = ''; $cAbrir.Name = 'Acao'; $cAbrir.Text = 'Abrir'
    $cAbrir.UseColumnTextForButtonValue = $true
    $cAbrir.FillWeight = 8; $cAbrir.FlatStyle = 'Standard'
    $grid.Columns.Add($cAbrir) | Out-Null
}

function Fill-Grid($res, [bool]$ehZip) {
    Build-Columns $ehZip
    $grid.Rows.Clear()
    foreach ($r in $res.Rows) {
        if ($ehZip) {
            $i = $grid.Rows.Add($r.Arquivo, $r.TamanhoMB, $r.XmlDentro, $r.Modificado, $r.Pasta)
        } else {
            $i = $grid.Rows.Add($r.Arquivo, $r.TamanhoMB, $r.Modificado, $r.Pasta)
        }
        $grid.Rows[$i].Tag = (Join-Path $r.Pasta $r.Arquivo)
    }
}

# ===========================================================================
# Eventos
# ===========================================================================
$btnProcurar.Add_Click({
    $dlg = New-Object System.Windows.Forms.FolderBrowserDialog
    $dlg.Description = 'Escolha a pasta (local ou da rede) para escanear'
    $dlg.ShowNewFolderButton = $false
    if ($txtPasta.Text -and (Test-Path -LiteralPath $txtPasta.Text)) { $dlg.SelectedPath = $txtPasta.Text }
    if ($dlg.ShowDialog() -eq 'OK') { $txtPasta.Text = $dlg.SelectedPath }
})

$btnAbrirPasta.Add_Click({
    $p = $txtPasta.Text
    if ($p -and (Test-Path -LiteralPath $p)) { Start-Process explorer.exe $p }
    else { [System.Windows.Forms.MessageBox]::Show('Caminho invalido ou inexistente.', 'Abrir no Explorer', 'OK', 'Warning') | Out-Null }
})

function Open-RowInExplorer([int]$rowIndex) {
    if ($rowIndex -lt 0) { return }
    $full = $grid.Rows[$rowIndex].Tag
    if ($full -and (Test-Path -LiteralPath $full)) {
        Start-Process explorer.exe ('/select,"{0}"' -f $full)
    } else {
        [System.Windows.Forms.MessageBox]::Show('Nao encontrei mais esse caminho.', 'Abrir', 'OK', 'Warning') | Out-Null
    }
}

$grid.Add_CellDoubleClick({
    param($s, $e)
    Open-RowInExplorer $e.RowIndex
})

# Clique no botao "Abrir" da coluna de acao
$grid.Add_CellClick({
    param($s, $e)
    if ($e.RowIndex -lt 0 -or $e.ColumnIndex -lt 0) { return }
    if ($grid.Columns[$e.ColumnIndex].Name -eq 'Acao') {
        Open-RowInExplorer $e.RowIndex
    }
})

$btnEscanear.Add_Click({
    $path = $txtPasta.Text.Trim()
    if (-not $path) { [System.Windows.Forms.MessageBox]::Show('Informe ou escolha uma pasta.', 'Varredura', 'OK', 'Warning') | Out-Null; return }
    if (-not (Test-Path -LiteralPath $path)) { [System.Windows.Forms.MessageBox]::Show('Pasta nao encontrada (ou rede/VPN fora do ar).', 'Varredura', 'OK', 'Warning') | Out-Null; return }

    $alvo = if ($rbZip.Checked) { 'zip' } else { 'xml' }

    Set-Rodando $true
    $btnExportar.Enabled = $false
    $lblResumo.Text = ('Escaneando "{0}" (modo {1})... isso pode demorar em discos grandes.' -f $path, $alvo)
    $script:inicio = Get-Date

    $script:rs = [runspacefactory]::CreateRunspace()
    $script:rs.Open()
    $script:ps = [powershell]::Create()
    $script:ps.Runspace = $script:rs
    [void]$script:ps.AddScript($ScanScript).AddArgument($path).AddArgument($alvo)
    $script:handle = $script:ps.BeginInvoke()
    $timer.Start()
})

$timer.Add_Tick({
    if (-not $script:handle) { $timer.Stop(); return }
    $seg = [int]((Get-Date) - $script:inicio).TotalSeconds
    if (-not $script:handle.IsCompleted) {
        $lblResumo.Text = ('Escaneando... {0}s decorridos (a janela continua respondendo).' -f $seg)
        return
    }

    $timer.Stop()
    $res = $null
    try { $res = $script:ps.EndInvoke($script:handle) | Select-Object -First 1 }
    catch { [System.Windows.Forms.MessageBox]::Show('Erro no scan: ' + $_.Exception.Message, 'Varredura', 'OK', 'Error') | Out-Null }
    finally {
        if ($script:ps) { $script:ps.Dispose() }
        if ($script:rs) { $script:rs.Close(); $script:rs.Dispose() }
        $script:ps = $null; $script:rs = $null; $script:handle = $null
    }

    Set-Rodando $false
    if ($null -eq $res) { $lblResumo.Text = 'Scan terminou sem resultado.'; return }

    $ehZip = $rbZip.Checked
    $script:ultimo = $res
    Fill-Grid $res $ehZip
    $btnExportar.Enabled = ($res.Total -gt 0)

    if ($ehZip) {
        $lblResumo.Text = ('{0} zip(s) com XML  |  {1} XML dentro  |  {2} MB  |  {3} pastas visitadas  |  {4} inacessiveis  |  {5}s' -f `
            $res.Total, $res.TotalXmlDentro, $res.TotalMB, $res.Dirs, $res.Inacessiveis, $seg)
    } else {
        $lblResumo.Text = ('{0} XML soltos  |  {1} MB  |  {2} pastas visitadas  |  {3} inacessiveis  |  {4}s' -f `
            $res.Total, $res.TotalMB, $res.Dirs, $res.Inacessiveis, $seg)
    }
})

$btnExportar.Add_Click({
    if (-not $script:ultimo -or $script:ultimo.Total -le 0) { return }
    $alvo = if ($rbZip.Checked) { 'zip' } else { 'xml' }
    $outDir = Join-Path $PSScriptRoot 'relatorios'
    if (-not (Test-Path $outDir)) { New-Item -ItemType Directory -Path $outDir -Force | Out-Null }
    $stamp = (Get-Date).ToString('yyyy-MM-dd_HHmm')
    $csv = Join-Path $outDir ("{0}_gui_{1}.csv" -f $alvo, $stamp)
    $script:ultimo.Rows |
        Select-Object Pasta, Arquivo, TamanhoMB, TamanhoBytes, XmlDentro, Modificado |
        Export-Csv -LiteralPath $csv -NoTypeInformation -Encoding UTF8
    $lblResumo.Text = 'Exportado: ' + $csv
    Start-Process explorer.exe ('/select,"{0}"' -f $csv)
})

$form.Add_FormClosing({
    try {
        $timer.Stop()
        if ($script:ps) { $script:ps.Dispose() }
        if ($script:rs) { $script:rs.Close(); $script:rs.Dispose() }
    } catch { }
})

# Colunas iniciais (modo zip)
Build-Columns $true

[void]$form.ShowDialog()
