@echo off
setlocal
set "APP_DIR=%~dp0"
set "EXE=%APP_DIR%target\release\TYPO.exe"

if not exist "%EXE%" (
    echo [TYPO] Release binary not found. Building with Cargo...
    cargo build --release --manifest-path "%APP_DIR%Cargo.toml"
    if errorlevel 1 (
        echo [TYPO] Build failed.
        pause
        exit /b 1
    )
)

start "" "%EXE%"
exit /b 0
