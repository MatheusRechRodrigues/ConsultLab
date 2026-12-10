<#
.SYNOPSIS
    Interface grafica (janela) para o Mover XML.

    Escolha a pasta da empresa (origem) e o destino pelos seletores, confira
    na tela e mova. Por seguranca comeca em SIMULACAO (nada e movido); marque
    "Executar de verdade" para mover. Nomes repetidos sao sobrescritos.

    v3: por padrao TODOS os XML da origem vao soltos (sem subpastas) para
    <Destino>\<Pasta no destino>. Ex.: origem PERFETTO - GRUPO -> tudo junto
    em <Destino>\PERFETTO - GRUPO.
    Marcando "Uma pasta por subpasta da origem", cada pasta de 1o nivel da
    origem vira uma pasta no destino (ex.: origem TESTE DOS XML DE PASTAS ->
    <Destino>\PERFETTO - GRUPO, <Destino>\ORDETECH...), tudo solto dentro.

.NOTES
    powershell -ExecutionPolicy Bypass -STA -File .\Move-Xml-GUI.ps1
#>

# --- Captura TUDO (inclusive erros em vermelho) em logs\transcript.txt ---
$__logdir = Join-Path $PSScriptRoot 'logs'
try { if (-not (Test-Path $__logdir)) { New-Item -ItemType Directory -Path $__logdir -Force | Out-Null }; Start-Transcript -LiteralPath (Join-Path $__logdir 'transcript.txt') -Force | Out-Null } catch {}

# Erros viram terminantes para caírem no try/catch e serem gravados no log
$ErrorActionPreference = 'Stop'

Add-Type -AssemblyName System.Windows.Forms
Add-Type -AssemblyName System.Drawing
[System.Windows.Forms.Application]::EnableVisualStyles()

# --- Registrador de erros: grava qualquer excecao em logs\erro_*.txt ---
$script:ErroLogDir = Join-Path $PSScriptRoot 'logs'
function Log-Erro($ex) {
    try {
        if (-not (Test-Path $script:ErroLogDir)) { New-Item -ItemType Directory -Path $script:ErroLogDir -Force | Out-Null }
        $f = Join-Path $script:ErroLogDir ("erro_" + (Get-Date -Format 'yyyy-MM-dd_HHmmss') + ".txt")
        ($ex | Out-String) | Out-File -LiteralPath $f -Encoding UTF8
        [System.Windows.Forms.MessageBox]::Show(("Ocorreu um erro:`n`n" + $ex.Message + "`n`nDetalhe salvo em:`n" + $f), 'Erro', 'OK', 'Error') | Out-Null
    } catch {}
}
[System.Windows.Forms.Application]::SetUnhandledExceptionMode([System.Windows.Forms.UnhandledExceptionMode]::CatchException)
[System.Windows.Forms.Application]::add_ThreadException({ param($s, $e) Log-Erro $e.Exception })
[AppDomain]::CurrentDomain.add_UnhandledException({ param($s, $e) Log-Erro ([Exception]$e.ExceptionObject) })

# ===========================================================================
# Logica (roda num runspace para nao travar a UI)
# ===========================================================================
$MoveScript = {
    param([string]$Origem, [string]$Destino, [string]$Empresa, [bool]$Executar, [int]$Limite, [string]$LogDir, [bool]$PorSubpasta)

    # 1a subpasta da origem onde o arquivo esta ('' = arquivo solto na raiz da origem)
    function Get-PrimeiroNivel([string]$Raiz, [string]$Arquivo) {
        $raizT = $Raiz.TrimEnd('\')
        $dir = [System.IO.Path]::GetDirectoryName($Arquivo)
        if ($dir.Length -le $raizT.Length) { return '' }
        $rel = $dir.Substring($raizT.Length).Trim('\')
        if (-not $rel) { return '' }
        return $rel.Split('\')[0]
    }

    $movidos   = New-Object System.Collections.Generic.List[object]
    $problemas = New-Object System.Collections.Generic.List[object]
    $dirs = 0; $sobrescritos = 0; $totalBytes = 0

    $destEmpresa = Join-Path $Destino $Empresa

    # coleta xmls (BFS)
    $xmls = New-Object System.Collections.Generic.List[string]
    $stack = New-Object System.Collections.Generic.Stack[string]; $stack.Push($Origem)
    while ($stack.Count -gt 0) {
        $d = $stack.Pop(); $dirs++
        try { foreach ($s in [System.IO.Directory]::EnumerateDirectories($d)) { $stack.Push($s) } }
        catch { $problemas.Add([pscustomobject]@{ Caminho=$d; Motivo=$_.Exception.Message }); continue }
        try { foreach ($f in [System.IO.Directory]::EnumerateFiles($d)) { if ([System.IO.Path]::GetExtension($f) -ieq '.xml') { $xmls.Add($f) } } }
        catch { $problemas.Add([pscustomobject]@{ Caminho=$d; Motivo=$_.Exception.Message }) }
    }
    if ($Limite -gt 0 -and $xmls.Count -gt $Limite) { $xmls = $xmls.GetRange(0, $Limite) }

    $pastasCriadas = @{}; $porEmpresa = @{}
    foreach ($src in $xmls) {
        $nome = [System.IO.Path]::GetFileName($src)
        $sub  = if ($PorSubpasta) { Get-PrimeiroNivel -Raiz $Origem -Arquivo $src } else { '' }
        $destPasta = if ($sub) { Join-Path $Destino $sub } else { $destEmpresa }
        $dst  = Join-Path $destPasta $nome
        $jaExiste = Test-Path -LiteralPath $dst
        try { $len = (New-Object System.IO.FileInfo($src)).Length } catch { $len = 0 }

        if ($Executar) {
            try {
                if (-not $pastasCriadas.ContainsKey($destPasta)) { if (-not (Test-Path -LiteralPath $destPasta)) { New-Item -ItemType Directory -Path $destPasta -Force | Out-Null }; $pastasCriadas[$destPasta] = $true }
                Move-Item -LiteralPath $src -Destination $dst -Force
            } catch { $problemas.Add([pscustomobject]@{ Caminho=$src; Motivo="Falha ao mover: $($_.Exception.Message)" }); continue }
        }
        if ($jaExiste) { $sobrescritos++ }
        $totalBytes += $len
        $chaveEmp = if ($sub) { $sub } else { $Empresa }
        $porEmpresa[$chaveEmp] = 1 + [int]$porEmpresa[$chaveEmp]
        $movidos.Add([pscustomobject]@{ Arquivo=$nome; Empresa=$chaveEmp; Sobrescrito=$(if($jaExiste){'SIM'}else{''}); Origem=$src; Destino=$dst; TamanhoBytes=$len })
    }

    # log
    $logPath = ''
    try {
        if (-not (Test-Path $LogDir)) { New-Item -ItemType Directory -Path $LogDir -Force | Out-Null }
        $stamp = (Get-Date).ToString('yyyy-MM-dd_HHmm')
        $tag = if ($Executar) { 'executado' } else { 'simulacao' }
        $slug = ($Empresa -replace '[^\w\-]', '_')
        $logPath = Join-Path $LogDir ("mover_${slug}_${tag}_$stamp.csv")
        if ($movidos.Count -gt 0) { $movidos | Select-Object Arquivo, Empresa, Sobrescrito, Origem, Destino, TamanhoBytes | Export-Csv -LiteralPath $logPath -NoTypeInformation -Encoding UTF8 }
        if ($problemas.Count -gt 0) { $problemas | ForEach-Object { "{0}`t{1}" -f $_.Caminho, $_.Motivo } | Set-Content -LiteralPath (Join-Path $LogDir ("problemas_${slug}_$stamp.txt")) -Encoding UTF8 }
    } catch { }

    [pscustomobject]@{
        Rows=$movidos.ToArray(); Total=$movidos.Count; TotalMB=[math]::Round($totalBytes/1MB,2)
        Sobrescritos=$sobrescritos; Dirs=$dirs; Problemas=$problemas.Count; DestEmpresa=$destEmpresa; LogPath=$logPath
        PorEmpresa=$porEmpresa
    }
}

# ===========================================================================
# Janela
# ===========================================================================
$form = New-Object System.Windows.Forms.Form
$form.Text = 'Mover XML - Consult'
$form.Size = New-Object System.Drawing.Size(1000, 660)
$form.StartPosition = 'CenterScreen'
$form.MinimumSize = New-Object System.Drawing.Size(820, 520)
$form.Font = New-Object System.Drawing.Font('Segoe UI', 9)

function New-Label($txt,$x,$y){ $l=New-Object System.Windows.Forms.Label; $l.Text=$txt; $l.AutoSize=$true; $l.Location=New-Object System.Drawing.Point($x,$y); $form.Controls.Add($l); return $l }

# Origem
New-Label 'Origem (1 ou + empresas):' 14 18 | Out-Null
$txtOrigem = New-Object System.Windows.Forms.TextBox
$txtOrigem.Location = New-Object System.Drawing.Point(190,15); $txtOrigem.Size = New-Object System.Drawing.Size(660,24); $txtOrigem.Anchor='Top,Left,Right'
$form.Controls.Add($txtOrigem)
$btnOrigem = New-Object System.Windows.Forms.Button
$btnOrigem.Text='Procurar...'; $btnOrigem.Location=New-Object System.Drawing.Point(858,14); $btnOrigem.Size=New-Object System.Drawing.Size(116,26); $btnOrigem.Anchor='Top,Right'
$form.Controls.Add($btnOrigem)

# Destino
New-Label 'Destino (outro disco):' 14 52 | Out-Null
$txtDestino = New-Object System.Windows.Forms.TextBox
$txtDestino.Location = New-Object System.Drawing.Point(190,49); $txtDestino.Size = New-Object System.Drawing.Size(660,24); $txtDestino.Anchor='Top,Left,Right'
$form.Controls.Add($txtDestino)
$btnDestino = New-Object System.Windows.Forms.Button
$btnDestino.Text='Procurar...'; $btnDestino.Location=New-Object System.Drawing.Point(858,48); $btnDestino.Size=New-Object System.Drawing.Size(116,26); $btnDestino.Anchor='Top,Right'
$form.Controls.Add($btnDestino)

# Empresa
New-Label 'Pasta no destino:' 14 86 | Out-Null
$txtEmpresa = New-Object System.Windows.Forms.TextBox
$txtEmpresa.Location = New-Object System.Drawing.Point(190,83); $txtEmpresa.Size = New-Object System.Drawing.Size(380,24)
$form.Controls.Add($txtEmpresa)

# Opcoes
$chkExecutar = New-Object System.Windows.Forms.CheckBox
$chkExecutar.Text='Executar de verdade (MOVER)'; $chkExecutar.AutoSize=$true; $chkExecutar.Location=New-Object System.Drawing.Point(590,85)
$chkExecutar.ForeColor=[System.Drawing.Color]::FromArgb(176,0,32)
$form.Controls.Add($chkExecutar)

$chkPorSub = New-Object System.Windows.Forms.CheckBox
$chkPorSub.Text='Uma pasta por subpasta da origem'; $chkPorSub.AutoSize=$true; $chkPorSub.Location=New-Object System.Drawing.Point(790,85)
$form.Controls.Add($chkPorSub)
$tip = New-Object System.Windows.Forms.ToolTip
$tip.SetToolTip($chkPorSub, "Desmarcado: todos os XML soltos em Destino\Pasta no destino.`nMarcado: cada pasta de 1o nivel da origem vira uma pasta no destino (ex.: origem com varios grupos/empresas).")

New-Label 'Limite teste:' 590 116 | Out-Null
$numLimite = New-Object System.Windows.Forms.NumericUpDown
$numLimite.Location=New-Object System.Drawing.Point(672,113); $numLimite.Size=New-Object System.Drawing.Size(90,24); $numLimite.Maximum=10000000; $numLimite.Value=0
$form.Controls.Add($numLimite)
(New-Label '(0 = todos)' 770 116) | Out-Null

$btnRodar = New-Object System.Windows.Forms.Button
$btnRodar.Text='Rodar'; $btnRodar.Location=New-Object System.Drawing.Point(14,112); $btnRodar.Size=New-Object System.Drawing.Size(130,34)
$btnRodar.BackColor=[System.Drawing.Color]::FromArgb(0,120,170); $btnRodar.ForeColor=[System.Drawing.Color]::White; $btnRodar.FlatStyle='Flat'
$form.Controls.Add($btnRodar)

$btnAbrirDest = New-Object System.Windows.Forms.Button
$btnAbrirDest.Text='Abrir pasta destino'; $btnAbrirDest.Location=New-Object System.Drawing.Point(152,114); $btnAbrirDest.Size=New-Object System.Drawing.Size(150,28); $btnAbrirDest.Enabled=$false
$form.Controls.Add($btnAbrirDest)

$prog = New-Object System.Windows.Forms.ProgressBar
$prog.Location=New-Object System.Drawing.Point(310,116); $prog.Size=New-Object System.Drawing.Size(270,22); $prog.Style='Marquee'; $prog.MarqueeAnimationSpeed=0
$form.Controls.Add($prog)

$lblResumo = New-Object System.Windows.Forms.Label
$lblResumo.Text='Modo SIMULACAO (nada sera movido). Escolha origem e destino e clique Rodar.'
$lblResumo.AutoSize=$false; $lblResumo.Location=New-Object System.Drawing.Point(14,154); $lblResumo.Size=New-Object System.Drawing.Size(960,22); $lblResumo.Anchor='Top,Left,Right'
$lblResumo.ForeColor=[System.Drawing.Color]::FromArgb(0,120,0)
$form.Controls.Add($lblResumo)

$grid = New-Object System.Windows.Forms.DataGridView
$grid.Location=New-Object System.Drawing.Point(14,180); $grid.Size=New-Object System.Drawing.Size(960,430); $grid.Anchor='Top,Bottom,Left,Right'
$grid.ReadOnly=$true; $grid.AllowUserToAddRows=$false; $grid.AllowUserToDeleteRows=$false; $grid.RowHeadersVisible=$false
$grid.SelectionMode='FullRowSelect'; $grid.AutoSizeColumnsMode='Fill'; $grid.BackgroundColor=[System.Drawing.Color]::White; $grid.AllowUserToResizeRows=$false
$form.Controls.Add($grid)

# colunas
$cArq=New-Object System.Windows.Forms.DataGridViewTextBoxColumn; $cArq.HeaderText='Arquivo'; $cArq.FillWeight=20; $grid.Columns.Add($cArq)|Out-Null
$cEmp=New-Object System.Windows.Forms.DataGridViewTextBoxColumn; $cEmp.HeaderText='Empresa'; $cEmp.FillWeight=16; $grid.Columns.Add($cEmp)|Out-Null
$cSob=New-Object System.Windows.Forms.DataGridViewTextBoxColumn; $cSob.HeaderText='Sobrescrito'; $cSob.FillWeight=10; $grid.Columns.Add($cSob)|Out-Null
$cOri=New-Object System.Windows.Forms.DataGridViewTextBoxColumn; $cOri.HeaderText='Origem'; $cOri.FillWeight=32; $grid.Columns.Add($cOri)|Out-Null
$cDst=New-Object System.Windows.Forms.DataGridViewTextBoxColumn; $cDst.HeaderText='Destino'; $cDst.FillWeight=26; $grid.Columns.Add($cDst)|Out-Null

# ===========================================================================
# Estado + helpers
# ===========================================================================
$script:ps=$null; $script:handle=$null; $script:rs=$null; $script:inicio=$null; $script:execAtual=$false
$script:logDir = Join-Path $PSScriptRoot 'logs'

try {
    $cfgPath = Join-Path $PSScriptRoot 'config.json'
    if (Test-Path -LiteralPath $cfgPath) {
        $cfg = Get-Content -LiteralPath $cfgPath -Raw -Encoding UTF8 | ConvertFrom-Json
        if ($cfg.destino) { $txtDestino.Text = [string]$cfg.destino }
    }
} catch {}
$timer = New-Object System.Windows.Forms.Timer; $timer.Interval=300

function Set-Rodando([bool]$on){
    $btnRodar.Enabled=-not $on; $btnOrigem.Enabled=-not $on; $btnDestino.Enabled=-not $on; $chkExecutar.Enabled=-not $on; $chkPorSub.Enabled=-not $on; $numLimite.Enabled=-not $on
    if($on){$prog.MarqueeAnimationSpeed=30}else{$prog.MarqueeAnimationSpeed=0}
}
function Pick-Folder($tb){
    $dlg=New-Object System.Windows.Forms.FolderBrowserDialog; $dlg.ShowNewFolderButton=$true
    if($tb.Text -and (Test-Path -LiteralPath $tb.Text)){$dlg.SelectedPath=$tb.Text}
    if($dlg.ShowDialog() -eq 'OK'){ return $dlg.SelectedPath }
    return $null
}

$btnOrigem.Add_Click({ $p=Pick-Folder $txtOrigem; if($p){ $txtOrigem.Text=$p; if(-not $txtEmpresa.Text){ $txtEmpresa.Text=Split-Path $p -Leaf } } })
$btnDestino.Add_Click({ $p=Pick-Folder $txtDestino; if($p){ $txtDestino.Text=$p } })
$txtOrigem.Add_Leave({ if($txtOrigem.Text -and -not $txtEmpresa.Text){ $txtEmpresa.Text=Split-Path $txtOrigem.Text.TrimEnd('\') -Leaf } })

$chkExecutar.Add_CheckedChanged({
    if($chkExecutar.Checked){ $lblResumo.Text='ATENCAO: modo EXECUCAO - os XML serao RECORTADOS da origem.'; $lblResumo.ForeColor=[System.Drawing.Color]::FromArgb(176,0,32) }
    else { $lblResumo.Text='Modo SIMULACAO (nada sera movido).'; $lblResumo.ForeColor=[System.Drawing.Color]::FromArgb(0,120,0) }
})

$btnAbrirDest.Add_Click({
    $d=$btnAbrirDest.Tag
    if($d -and (Test-Path -LiteralPath $d)){ Start-Process explorer.exe $d }
    else { [System.Windows.Forms.MessageBox]::Show('A pasta de destino ainda nao existe (rode em execucao primeiro).','Abrir','OK','Information')|Out-Null }
})

$btnRodar.Add_Click({
  try {
    $org=$txtOrigem.Text.Trim(); $dst=$txtDestino.Text.Trim(); $emp=$txtEmpresa.Text.Trim()
    if(-not $org -or -not (Test-Path -LiteralPath $org)){ [System.Windows.Forms.MessageBox]::Show('Escolha uma pasta de origem valida.','Mover XML','OK','Warning')|Out-Null; return }
    if(-not $dst){ [System.Windows.Forms.MessageBox]::Show('Escolha a pasta de destino.','Mover XML','OK','Warning')|Out-Null; return }
    if(-not $emp){ $emp=Split-Path $org.TrimEnd('\') -Leaf; $txtEmpresa.Text=$emp }

    $orgFull=[System.IO.Path]::GetFullPath($org); $dstEmp=[System.IO.Path]::GetFullPath((Join-Path $dst $emp))
    if($dstEmp.TrimEnd('\').ToLower().StartsWith($orgFull.TrimEnd('\').ToLower())){
        [System.Windows.Forms.MessageBox]::Show('O destino nao pode estar dentro da origem.','Mover XML','OK','Error')|Out-Null; return
    }

    $exec=$chkExecutar.Checked
    if($exec){
        $r=[System.Windows.Forms.MessageBox]::Show("Isto vai RECORTAR os XML de:`n$org`n`npara:`n$dstEmp`n`nOs arquivos somem da origem. Continuar?",'Confirmar MOVER','YesNo','Warning')
        if($r -ne 'Yes'){ return }
    }

    Set-Rodando $true
    $btnAbrirDest.Enabled=$false
    $script:execAtual=$exec; $script:inicio=Get-Date
    $lblResumo.Text=('{0} "{1}" ...' -f $(if($exec){'MOVENDO'}else{'Simulando'}), $org)
    $lblResumo.ForeColor=[System.Drawing.Color]::FromArgb(60,60,60)

    $script:rs=[runspacefactory]::CreateRunspace(); $script:rs.Open()
    $script:ps=[powershell]::Create(); $script:ps.Runspace=$script:rs
    [void]$script:ps.AddScript($MoveScript).AddArgument($org).AddArgument($dst).AddArgument($emp).AddArgument([bool]$exec).AddArgument([int]$numLimite.Value).AddArgument($script:logDir).AddArgument([bool]$chkPorSub.Checked)
    $script:handle=$script:ps.BeginInvoke()
    $timer.Start()
  } catch { Set-Rodando $false; Log-Erro $_.Exception }
})

$timer.Add_Tick({
  try {
    if(-not $script:handle){ $timer.Stop(); return }
    $seg=[int]((Get-Date)-$script:inicio).TotalSeconds
    if(-not $script:handle.IsCompleted){ $lblResumo.Text=('Processando... {0}s (janela continua respondendo).' -f $seg); return }
    $timer.Stop()
    $res=$null
    try { $res=$script:ps.EndInvoke($script:handle) | Select-Object -First 1 }
    catch { [System.Windows.Forms.MessageBox]::Show('Erro: '+$_.Exception.Message,'Mover XML','OK','Error')|Out-Null }
    finally { if($script:ps){$script:ps.Dispose()}; if($script:rs){$script:rs.Close();$script:rs.Dispose()}; $script:ps=$null;$script:rs=$null;$script:handle=$null }

    Set-Rodando $false
    if($null -eq $res){ $lblResumo.Text='Terminou sem resultado.'; return }

    $grid.Rows.Clear()
    foreach($r in $res.Rows){ $i=$grid.Rows.Add($r.Arquivo,$r.Empresa,$r.Sobrescrito,$r.Origem,$r.Destino); if($r.Sobrescrito -eq 'SIM'){ $grid.Rows[$i].DefaultCellStyle.BackColor=[System.Drawing.Color]::FromArgb(252,228,228) } }
    $btnAbrirDest.Tag=$res.DestEmpresa; $btnAbrirDest.Enabled=$script:execAtual

    $verbo = if($script:execAtual){'MOVIDOS'}else{'seriam movidos'}
    $nEmp = if($res.PorEmpresa){ $res.PorEmpresa.Count } else { 0 }
    $lblResumo.Text=('{0}: {1} XML | empresas {8} | {2} MB | sobrescritos {3} | pastas {4} | problemas {5} | {6}s   [log: {7}]' -f `
        $verbo,$res.Total,$res.TotalMB,$res.Sobrescritos,$res.Dirs,$res.Problemas,$seg,$res.LogPath,$nEmp)
    if($script:execAtual){ $lblResumo.ForeColor=[System.Drawing.Color]::FromArgb(176,0,32) } else { $lblResumo.ForeColor=[System.Drawing.Color]::FromArgb(0,120,0) }
  } catch { $timer.Stop(); Set-Rodando $false; Log-Erro $_.Exception }
})

$grid.Add_CellDoubleClick({ param($s,$e)
    if($e.RowIndex -lt 0){return}
    $o=$grid.Rows[$e.RowIndex].Cells[3].Value  # origem
    if($o -and (Test-Path -LiteralPath $o)){ Start-Process explorer.exe ('/select,"{0}"' -f $o) }
})

$form.Add_FormClosing({ try{ $timer.Stop(); if($script:ps){$script:ps.Dispose()}; if($script:rs){$script:rs.Close();$script:rs.Dispose()} }catch{} })

[void]$form.ShowDialog()
