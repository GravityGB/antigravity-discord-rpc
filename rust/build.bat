@echo off
setlocal
set "PATH=%USERPROFILE%\.cargo\bin;%SystemRoot%\system32;%SystemRoot%"

where cargo >nul 2>&1
if errorlevel 1 (
    echo Error: Rust toolchain ^(cargo^) not found.
    echo Install Rust from https://rustup.rs/
    pause
    exit /b 1
)

echo Stopping running AntigravityRPC-Rust if active...
taskkill /F /IM AntigravityRPC-Rust.exe >nul 2>&1

echo Building AntigravityRPC-Rust ^(release^)...
pushd "%~dp0"
cargo build --release
if errorlevel 1 (
    popd
    echo Build failed!
    pause
    exit /b 1
)
popd

copy /Y "%~dp0target\release\AntigravityRPC-Rust.exe" "%~dp0AntigravityRPC-Rust.exe" >nul
echo Build succeeded: %~dp0AntigravityRPC-Rust.exe
endlocal
