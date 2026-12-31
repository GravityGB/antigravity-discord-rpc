@echo off
setlocal
set "CSC=%SystemRoot%\Microsoft.NET\Framework64\v4.0.30319\csc.exe"
if not exist "%CSC%" set "CSC=%SystemRoot%\Microsoft.NET\Framework\v4.0.30319\csc.exe"

if not exist "%CSC%" (
    echo Error: .NET Framework 4.x C# compiler ^(csc.exe^) not found.
    pause
    exit /b 1
)

echo Stopping running AntigravityRPC if active...
taskkill /F /IM AntigravityRPC.exe >nul 2>&1

echo Compiling AntigravityRPC.cs...
"%CSC%" /nologo /target:winexe /optimize+ /out:"%~dp0AntigravityRPC.exe" /r:System.Windows.Forms.dll /r:System.Drawing.dll /r:System.Core.dll "%~dp0AntigravityRPC.cs"

if errorlevel 1 (
    echo Build failed!
    pause
    exit /b 1
)

echo Build succeeded: %~dp0AntigravityRPC.exe
endlocal
