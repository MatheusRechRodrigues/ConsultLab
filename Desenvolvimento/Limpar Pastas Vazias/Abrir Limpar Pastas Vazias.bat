@echo off
setlocal
set "LOGDIR=%~dp0logs"
if not exist "%LOGDIR%" mkdir "%LOGDIR%"
powershell -NoProfile -ExecutionPolicy Bypass -STA -File "%~dp0Limpar-Vazias-GUI.ps1" 2>"%LOGDIR%\bat_err.txt"
set EC=%ERRORLEVEL%
if not "%EC%"=="0" (
  echo.
  echo ===== OCORREU UM ERRO (codigo %EC%) =====
  type "%LOGDIR%\bat_err.txt"
  echo.
  echo Log salvo em: %LOGDIR%\bat_err.txt
  pause
)
