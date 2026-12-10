@echo off
rem Junta numa pasta so os XML que ficaram em subpastas dela (ex.: PERFETTO - GRUPO).
rem Escolha a pasta, confira a simulacao e responda S para mover.
powershell -NoProfile -ExecutionPolicy Bypass -STA -File "%~dp0Juntar-Subpastas.ps1"
pause
