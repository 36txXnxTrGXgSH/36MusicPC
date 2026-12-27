@echo off
rem Lance 36MusicPC, en le compilant si besoin.
cd /d "%~dp0"
if not exist "target\release\36musicpc.exe" cargo build --release
start "" "target\release\36musicpc.exe"
