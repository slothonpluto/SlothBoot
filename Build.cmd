@echo off
setlocal
cd /d "%~dp0"
where cargo >nul 2>&1 || (echo Install Rust from https://rustup.rs/ & exit /b 1)
cargo test || exit /b 1
cargo build --release || exit /b 1
if not exist dist mkdir dist
copy /y "target\release\slothboot.exe" "dist\SlothBoot-Portable.exe" || exit /b 1
set "ISCC=%ProgramFiles(x86)%\Inno Setup 6\ISCC.exe"
if not exist "%ISCC%" set "ISCC=%ProgramFiles%\Inno Setup 6\ISCC.exe"
if not exist "%ISCC%" set "ISCC=%LOCALAPPDATA%\Programs\Inno Setup 6\ISCC.exe"
if exist "%ISCC%" (
  "%ISCC%" SlothBoot.iss || exit /b 1
) else (
  where ISCC >nul 2>&1
  if errorlevel 1 (
    echo Install Inno Setup 6 to create installer.
  ) else (
    ISCC SlothBoot.iss || exit /b 1
  )
)
echo Build complete. See dist.
