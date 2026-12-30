@echo off
rem Construye nexo en Windows. Solo hacen falta las Build Tools de Visual Studio. Queda en hecho\nexo.exe.
rem   construir.cmd             tarda un par de minutos: el compilador de C lo optimiza entero
rem   construir.cmd --rapido    sin optimizar, en segundos: para probar un cambio
rem La semilla es este mismo compilador, de la ultima version, ya pasado a C. Hace el de este codigo, y ese se hace a si mismo.
setlocal
cd /d "%~dp0"
set "RAPIDO="
if /i "%~1"=="--rapido" set "RAPIDO=--debug"
where cl >nul 2>nul && goto listo
set "BUSCA=%ProgramFiles(x86)%\Microsoft Visual Studio\Installer\vswhere.exe"
set "VS="
if exist "%BUSCA%" for /f "usebackq delims=" %%i in (`"%BUSCA%" -latest -products * -property installationPath`) do set "VS=%%i"
set "ENTORNO=vcvars64.bat"
if /i "%PROCESSOR_ARCHITECTURE%"=="ARM64" set "ENTORNO=vcvarsarm64.bat"
if not exist "%VS%\VC\Auxiliary\Build\%ENTORNO%" (
  echo No encuentro el compilador de C. Instala las Build Tools de Visual Studio, con la parte de C++.
  exit /b 1
)
call "%VS%\VC\Auxiliary\Build\%ENTORNO%" >nul
:listo
if not exist hecho mkdir hecho
set "NEXO_INTERNO=1"
set "NEXO_STD=%CD%\std"
set "NEXO_RT=%CD%\rt"
echo 1 de 3: la semilla
powershell -NoProfile -Command "$ErrorActionPreference='Stop'; $de=[IO.File]::OpenRead((Resolve-Path 'semilla\nexo.c.gz')); $a=[IO.File]::Create((Join-Path (Get-Location) 'hecho\semilla.c')); (New-Object IO.Compression.GZipStream($de,[IO.Compression.CompressionMode]::Decompress)).CopyTo($a); $a.Close()" || exit /b 1
cl /nologo /std:c11 /utf-8 /w /MT /Od /Fohecho\semilla.obj hecho\semilla.c /Fehecho\semilla.exe /link ws2_32.lib || exit /b 1
echo 2 de 3: el de este codigo
hecho\semilla.exe build --debug --no-hot nexo\main.n -o hecho\etapa.exe || exit /b 1
echo 3 de 3: otra vez, con el mismo
hecho\etapa.exe build %RAPIDO% --no-hot nexo\main.n -o hecho\nexo.exe || exit /b 1
del /q hecho\semilla.* hecho\etapa.* 2>nul
set "NEXO_INTERNO="
set "NEXO_STD="
set "NEXO_RT="
hecho\nexo.exe version --verbose
