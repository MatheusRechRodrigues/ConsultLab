<#
.SYNOPSIS
    Janela para o Limpar Pastas Vazias. Escolha a pasta, confira na tela e
    remova as subpastas vazias. Comeca em SIMULACAO (nada e apagado).

.NOTES
    powershell -ExecutionPolicy Bypass -STA -File .\Limpar-Vazias-GUI.ps1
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

$LimparScript = {
    param([string]$Raiz0, [bool]$Executar, [bool]$IncluirRaiz, [string]$LogDir)

    $raiz = [System.IO.Path]::GetFullPath($Raiz0).TrimEnd('\')
    $problemas = New-Object System.Collections.Generic.List[object]
    $todasDirs = New-Object System.Collections.Generic.List[string]
    $temArquivo = New-Object 'System.Collections.Generic.HashSet[string]'

    $marcar = {
        param($dir)
        $cur = $dir.TrimEnd('\')
        while ($true) {
            [void]$temArquivo.Add($cur.ToLower())
            if ($cur.Length -le $raiz.Length) { break }
            $pai = [System.IO.Path]::GetDirectoryName($cur)
            if (-not $pai -or $pai.TrimEnd('\').Length -lt $raiz.Length) { break }
            $cur = $pai.TrimEnd('\')
        }
    }

    $pilha = New-Object System.Collections.Generic.Stack[string]; $pilha.Push($raiz)
    while ($pilha.Count -gt 0) {
        $dir = $pilha.Pop()
        if ($dir.TrimEnd('\').ToLower() -ne $raiz.ToLower()) { $todasDirs.Add($dir.TrimEnd('\')) }
        try { foreach ($s in [System.IO.Directory]::EnumerateDirectories($dir)) { $pilha.Push($s) } }
        catch { $problemas.Add([pscustomobject]@{ Caminho=$dir; Motivo=$_.Exception.Message }); & $marcar $dir; continue }
        try { $tem=$false; foreach ($f in [System.IO.Directory]::EnumerateFiles($dir)) { $tem=$true; break }; if ($tem) { & $marcar $dir } }
        catch { $problemas.Add([pscustomobject]@{ Caminho=$dir; Motivo=$_.Exception.Message }); & $marcar $dir }
    }

    $removiveis = @($todasDirs | Where-Object { -not $temArquivo.Contains($_.ToLower()) } | Sort-Object { ($_ -split '\\').Count } -Descending)
    if ($IncluirRaiz -and -not $temArquivo.Contains($raiz.ToLower())) { $removiveis += $raiz }

    $rows = New-Object System.Collections.Generic.List[object]
    foreach ($d in $removiveis) {
        if ($Executar) {
            try { [System.IO.Directory]::Delete($d, $false); $rows.Add([pscustomobject]@{ Pasta=$d; Status='removida' }) }
            catch { $problemas.Add([pscustomobject]@{ Caminho=$d; Motivo="Falha: $($_.Exception.Message)" }) }
        } else { $rows.Add([pscustomobject]@{ Pasta=$d; Status='seria removida' }) }
    }

    $logPath=''
    try {
        if (-not (Test-Path $LogDir)) { New-Item -ItemType Directory -Path $LogDir -Force | Out-Null }
        $stamp=(Get-Date).ToString('yyyy-MM-dd_HHmm'); $tag= if($Executar){'executado'}else{'simulacao'}
        $slug=((Split-Path $raiz -Leaf) -replace '[^\w\-]','_')
        $logPath=Join-Path $LogDir "limpeza_${slug}_${tag}_$stamp.csv"
        if ($rows.Count -gt 0) { $rows | Export-Csv -LiteralPath $logPath -NoTypeInformation -Encoding UTF8 }
        if ($problemas.Count -gt 0) { $problemas | ForEach-Object { "{0}`t{1}" -f $_.Caminho,$_.Motivo } | Set-Content -LiteralPath (Join-Path $LogDir "problemas_${slug}_$stamp.txt") -Encoding UTF8 }
    } catch {}

    [pscustomobject]@{ Rows=$rows.ToArray(); Total=$rows.Count; Analisadas=$todasDirs.Count; Problemas=$problemas.Count; LogPath=$logPath }
}

# ===========================================================================
$form = New-Object System.Windows.Forms.Form
$form.Text='Limpar Pastas Vazias - Consult'
$form.Size=New-Object System.Drawing.Size(900,620); $form.StartPosition='CenterScreen'
$form.MinimumSize=New-Object System.Drawing.Size(720,480); $form.Font=New-Object System.Drawing.Font('Segoe UI',9)

$lbl=New-Object System.Windows.Forms.Label; $lbl.Text='Pasta a limpar:'; $lbl.AutoSize=$true; $lbl.Location=New-Object System.Drawing.Point(14,18); $form.Controls.Add($lbl)
$txtPasta=New-Object System.Windows.Forms.TextBox; $txtPasta.Location=New-Object System.Drawing.Point(120,15); $txtPasta.Size=New-Object System.Drawing.Size(640,24); $txtPasta.Anchor='Top,Left,Right'; $form.Controls.Add($txtPasta)
$btnProcurar=New-Object System.Windows.Forms.Button; $btnProcurar.Text='Procurar...'; $btnProcurar.Location=New-Object System.Drawing.Point(768,14); $btnProcurar.Size=New-Object System.Drawing.Size(110,26); $btnProcurar.Anchor='Top,Right'; $form.Controls.Add($btnProcurar)

$chkExecutar=New-Object System.Windows.Forms.CheckBox; $chkExecutar.Text='Apagar de verdade'; $chkExecutar.AutoSize=$true; $chkExecutar.Location=New-Object System.Drawing.Point(230,54); $chkExecutar.ForeColor=[System.Drawing.Color]::FromArgb(176,0,32); $form.Controls.Add($chkExecutar)
$chkRaiz=New-Object System.Windows.Forms.CheckBox; $chkRaiz.Text='Incluir a propria pasta raiz se ficar vazia'; $chkRaiz.AutoSize=$true; $chkRaiz.Location=New-Object System.Drawing.Point(400,54); $form.Controls.Add($chkRaiz)

$btnRodar=New-Object System.Windows.Forms.Button; $btnRodar.Text='Rodar'; $btnRodar.Location=New-Object System.Drawing.Point(14,50); $btnRodar.Size=New-Object System.Drawing.Size(120,32)
$btnRodar.BackColor=[System.Drawing.Color]::FromArgb(0,120,170); $btnRodar.ForeColor=[System.Drawing.Color]::White; $btnRodar.FlatStyle='Flat'; $form.Controls.Add($btnRodar)

$prog=New-Object System.Windows.Forms.ProgressBar; $prog.Location=New-Object System.Drawing.Point(660,54); $prog.Size=New-Object System.Drawing.Size(218,22); $prog.Style='Marquee'; $prog.MarqueeAnimationSpeed=0; $prog.Anchor='Top,Right'; $form.Controls.Add($prog)

$lblResumo=New-Object System.Windows.Forms.Label; $lblResumo.AutoSize=$false; $lblResumo.Location=New-Object System.Drawing.Point(14,92); $lblResumo.Size=New-Object System.Drawing.Size(864,22); $lblResumo.Anchor='Top,Left,Right'
$lblResumo.Text='Modo SIMULACAO (nada sera apagado). Escolha a pasta e clique Rodar.'; $lblResumo.ForeColor=[System.Drawing.Color]::FromArgb(0,120,0); $form.Controls.Add($lblResumo)

$grid=New-Object System.Windows.Forms.DataGridView; $grid.Location=New-Object System.Drawing.Point(14,118); $grid.Size=New-Object System.Drawing.Size(864,452); $grid.Anchor='Top,Bottom,Left,Right'
$grid.ReadOnly=$true; $grid.AllowUserToAddRows=$false; $grid.RowHeadersVisible=$false; $grid.SelectionMode='FullRowSelect'; $grid.AutoSizeColumnsMode='Fill'; $grid.BackgroundColor=[System.Drawing.Color]::White; $form.Controls.Add($grid)
$cP=New-Object System.Windows.Forms.DataGridViewTextBoxColumn; $cP.HeaderText='Pasta vazia'; $cP.FillWeight=82; $grid.Columns.Add($cP)|Out-Null
$cS=New-Object System.Windows.Forms.DataGridViewTextBoxColumn; $cS.HeaderText='Status'; $cS.FillWeight=18; $grid.Columns.Add($cS)|Out-Null

$script:ps=$null;$script:handle=$null;$script:rs=$null;$script:inicio=$null;$script:execAtual=$false
$script:logDir=Join-Path $PSScriptRoot 'logs'
$timer=New-Object System.Windows.Forms.Timer; $timer.Interval=300

function Set-Rodando([bool]$on){ $btnRodar.Enabled=-not $on; $btnProcurar.Enabled=-not $on; $chkExecutar.Enabled=-not $on; $chkRaiz.Enabled=-not $on; if($on){$prog.MarqueeAnimationSpeed=30}else{$prog.MarqueeAnimationSpeed=0} }

$btnProcurar.Add_Click({ $dlg=New-Object System.Windows.Forms.FolderBrowserDialog; if($txtPasta.Text -and (Test-Path -LiteralPath $txtPasta.Text)){$dlg.SelectedPath=$txtPasta.Text}; if($dlg.ShowDialog() -eq 'OK'){$txtPasta.Text=$dlg.SelectedPath} })
$chkExecutar.Add_CheckedChanged({ if($chkExecutar.Checked){ $lblResumo.Text='ATENCAO: modo EXECUCAO - as pastas vazias serao APAGADAS.'; $lblResumo.ForeColor=[System.Drawing.Color]::FromArgb(176,0,32) } else { $lblResumo.Text='Modo SIMULACAO (nada sera apagado).'; $lblResumo.ForeColor=[System.Drawing.Color]::FromArgb(0,120,0) } })

$btnRodar.Add_Click({
  try {
    $p=$txtPasta.Text.Trim()
    if(-not $p -or -not (Test-Path -LiteralPath $p)){ [System.Windows.Forms.MessageBox]::Show('Escolha uma pasta valida.','Limpar','OK','Warning')|Out-Null; return }
    $exec=$chkExecutar.Checked
    if($exec){ $r=[System.Windows.Forms.MessageBox]::Show("Vai APAGAR as subpastas vazias de:`n$p`n`nContinuar?",'Confirmar','YesNo','Warning'); if($r -ne 'Yes'){return} }
    Set-Rodando $true; $script:execAtual=$exec; $script:inicio=Get-Date
    $lblResumo.Text=('{0}...' -f $(if($exec){'Apagando'}else{'Simulando'})); $lblResumo.ForeColor=[System.Drawing.Color]::FromArgb(60,60,60)
    $script:rs=[runspacefactory]::CreateRunspace(); $script:rs.Open(); $script:ps=[powershell]::Create(); $script:ps.Runspace=$script:rs
    [void]$script:ps.AddScript($LimparScript).AddArgument($p).AddArgument([bool]$exec).AddArgument([bool]$chkRaiz.Checked).AddArgument($script:logDir)
    $script:handle=$script:ps.BeginInvoke(); $timer.Start()
  } catch { Set-Rodando $false; Log-Erro $_.Exception }
})

$timer.Add_Tick({
  try {
    if(-not $script:handle){ $timer.Stop(); return }
    $seg=[int]((Get-Date)-$script:inicio).TotalSeconds
    if(-not $script:handle.IsCompleted){ $lblResumo.Text=('Processando... {0}s' -f $seg); return }
    $timer.Stop(); $res=$null
    try{ $res=$script:ps.EndInvoke($script:handle)|Select-Object -First 1 }catch{ [System.Windows.Forms.MessageBox]::Show('Erro: '+$_.Exception.Message,'Limpar','OK','Error')|Out-Null }
    finally{ if($script:ps){$script:ps.Dispose()}; if($script:rs){$script:rs.Close();$script:rs.Dispose()}; $script:ps=$null;$script:rs=$null;$script:handle=$null }
    Set-Rodando $false
    if($null -eq $res){ $lblResumo.Text='Terminou sem resultado.'; return }
    $grid.Rows.Clear(); foreach($r in $res.Rows){ $grid.Rows.Add($r.Pasta,$r.Status)|Out-Null }
    $verbo= if($script:execAtual){'REMOVIDAS'}else{'seriam removidas'}
    $lblResumo.Text=('{0}: {1} pastas vazias | analisadas {2} | problemas {3} | {4}s   [log: {5}]' -f $verbo,$res.Total,$res.Analisadas,$res.Problemas,$seg,$res.LogPath)
    $lblResumo.ForeColor= if($script:execAtual){[System.Drawing.Color]::FromArgb(176,0,32)}else{[System.Drawing.Color]::FromArgb(0,120,0)}
  } catch { $timer.Stop(); Set-Rodando $false; Log-Erro $_.Exception }
})

$grid.Add_CellDoubleClick({ param($s,$e); if($e.RowIndex -lt 0){return}; $pp=$grid.Rows[$e.RowIndex].Cells[0].Value; $par=Split-Path $pp -Parent; if($par -and (Test-Path -LiteralPath $par)){ Start-Process explorer.exe $par } })
$form.Add_FormClosing({ try{ $timer.Stop(); if($script:ps){$script:ps.Dispose()}; if($script:rs){$script:rs.Close();$script:rs.Dispose()} }catch{} })

[void]$form.ShowDialog()
