@echo off
rem Reorganiza por empresa os XML que a v1 jogou numa pasta so.
rem Escolha o log da rodada, confira a simulacao e responda S para mover.
powershell -NoProfile -ExecutionPolicy Bypass -STA -File "%~dp0Reorganizar-Por-Empresa.ps1"
pause
