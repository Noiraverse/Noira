@echo off
rem Builds Noira's compiler with the one from the version before.
rem
rem   bootstrap.bat                    stage 0 builds stage 1, that builds stage 2, and that builds stage 3
rem   bootstrap.bat verify             also starts from the Rust compiler, which has to lead to the same stage 2
rem   bootstrap.bat verify COMPILER    the same with another compiler that has nothing to do with stage 0
rem
rem The golden rule: never accept a noira.exe unless two unrelated compilers lead to the same bytes from the same
rem source. Stage 2 = stage 3 alone doesn't show that, because a backdoor can copy itself into every compiler it builds.
rem
rem Stage 1 is only compiler\first.noira, which leaves out what stage 0 may not understand yet. The others are all of it.
rem
rem Every tool of Windows is named with its folder, so that no other program with its name can take its place.
setlocal
cd /d "%~dp0" || exit /b 1
set "tools=%SystemRoot%\System32"
set "out=build\bootstrap"
if "%~1"=="" goto start
if "%~1"=="verify" goto start
echo usage: bootstrap.bat [verify [COMPILER]] 1>&2
exit /b 2

:start
set "version="
set "address="
set "sha256="
for /f "usebackq eol=# tokens=1,* delims==" %%a in ("stage0") do set "%%a=%%b"
if not defined version goto no_stage0
if not defined address goto no_stage0
if not defined sha256 goto no_stage0
set "stage0=build\stage0\noira-%version%.exe"
if not exist build\stage0 mkdir build\stage0 || exit /b 1
if exist "%stage0%" goto have_stage0
echo stage 0: getting %address%
"%tools%\curl.exe" --fail --silent --show-error --location --proto =https --output "%stage0%" "%address%"
if errorlevel 1 (
  echo can't get stage 0. You can also put it at %stage0% yourself. 1>&2
  exit /b 1
)

:have_stage0
call :hash "%stage0%"
if /i not "%hash%"=="%sha256%" (
  echo stage 0 is not the compiler that the file `stage0` names, so it was not started. 1>&2
  echo   expected %sha256% 1>&2
  echo   found    %hash% 1>&2
  echo Delete %stage0% to get it again. 1>&2
  exit /b 1
)
echo stage 0: noira %version%, %hash%

rem Nothing from an earlier build may be left.
if exist "%out%" rmdir /s /q "%out%"
if exist "%out%" exit /b 1
mkdir "%out%" || exit /b 1
call :build "%stage0%" stage1 first || exit /b 1
call :build "%out%\stage1.exe" stage2 main || exit /b 1
call :build "%out%\stage2.exe" stage3 main || exit /b 1
"%tools%\fc.exe" /b "%out%\stage2.exe" "%out%\stage3.exe" >nul
if errorlevel 1 (
  echo stage 2 and stage 3 differ, so the compiler doesn't build itself correctly. 1>&2
  exit /b 1
)
call :hash "%out%\stage2.exe"
set "stage2=%hash%"
echo stage 2 = stage 3
if "%~1"=="" goto done

if "%~2"=="" (
  echo check 1: built by the Rust compiler
  cargo run -q -- build compiler\first.noira --out "%out%\check1.exe" >nul
) else (
  echo check 1: built by %2
  %2 build compiler\first.noira --out "%out%\check1.exe" >nul
)
if errorlevel 1 (
  echo can't build check 1. 1>&2
  exit /b 1
)
call :build "%out%\check1.exe" check2 main || exit /b 1
"%tools%\fc.exe" /b "%out%\check2.exe" "%out%\stage2.exe" >nul
if errorlevel 1 (
  echo THE GOLDEN RULE IS BROKEN: stage 0 and the other compiler lead to different bytes from the same source. 1>&2
  echo Don't use or publish %out%\stage2.exe. 1>&2
  exit /b 1
)
echo check 2 = stage 2, so both ways lead to the same compiler

:done
echo %stage2%  %out%\stage2.exe
exit /b 0

:no_stage0
echo the file `stage0` needs a version, an address and a sha256. 1>&2
exit /b 1

rem Builds compiler\%3.noira with the compiler in %1, as %2.
:build
%1 build compiler\%3.noira --out "%out%\%2.exe" >nul
if errorlevel 1 goto build_failed
if not exist "%out%\%2.exe" goto build_failed
echo %2: built by %~nx1
exit /b 0
:build_failed
echo %~nx1 can't build %2. 1>&2
exit /b 1

rem Puts the SHA-256 of %1 in `hash`. The other lines that certutil writes have a colon.
:hash
set "hash="
for /f "delims=" %%h in ('%tools%\certutil.exe -hashfile %1 SHA256 ^| %tools%\findstr.exe /v ":"') do set "hash=%%h"
if defined hash set "hash=%hash: =%"
exit /b 0
