@echo off
setlocal EnableExtensions
title VIctory-NVIDIA-BR (Super-Foxhound r31)
cd /d "%~dp0"
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0scripts\launch-br.ps1" -Mode menu %*
endlocal
