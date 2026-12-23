@echo off
rem Copia Nexo a %LOCALAPPDATA%\Programs\Nexo y lo anade al PATH del usuario. No necesita administrador.
rem   instalar.cmd [CARPETA] [--sin-path]
setlocal
set "AQUI=%~dp0"
set "DEST=%LOCALAPPDATA%\Programs\Nexo"
set "RUTA=1"
:args
if "%~1"=="" goto listo
if /i "%~1"=="--sin-path" (set "RUTA=0") else (set "DEST=%~f1")
shift
goto args
:listo
set "EXE=%AQUI%nexo.exe"
if not exist "%EXE%" set "EXE=%AQUI%target\release\nexo.exe"
if not exist "%EXE%" (
  echo No encuentro nexo.exe. Compilalo antes con: cargo build --release
  exit /b 1
)
if not exist "%DEST%" mkdir "%DEST%"
copy /y "%EXE%" "%DEST%\nexo.exe" >nul || (echo No puedo escribir en "%DEST%". Cierra Nexo y repite. & exit /b 1)
copy /y "%AQUI%GUIA.md" "%DEST%\" >nul
if exist "%AQUI%editor\nexo.vsix" copy /y "%AQUI%editor\nexo.vsix" "%DEST%\" >nul
xcopy /e /i /y /q "%AQUI%ejemplos" "%DEST%\ejemplos" >nul
"%DEST%\nexo.exe" version || exit /b 1
if "%RUTA%"=="0" goto fin
powershell -NoProfile -Command "$d=$env:DEST; $k=[Microsoft.Win32.Registry]::CurrentUser.OpenSubKey('Environment',$true); $p=[string]$k.GetValue('Path','','DoNotExpandEnvironmentNames'); if (($p -split ';') -notcontains $d) { $k.SetValue('Path',(($p.TrimEnd(';')+';'+$d).TrimStart(';')),'ExpandString'); [Environment]::SetEnvironmentVariable('NEXO_AVISO',$null,'User') }" || (echo No pude cambiar el PATH: anade "%DEST%" a mano. & exit /b 1)
echo Abre una consola nueva y prueba: nexo run "%DEST%\ejemplos\tareas.n"
:fin
echo Nexo esta en "%DEST%".
