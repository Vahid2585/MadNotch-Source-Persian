# Hasil: dist\MadNotch.exe dan dist\MadNotch-Setup.exe
$ErrorActionPreference = 'Stop'
Set-Location $PSScriptRoot
$target = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { "$PSScriptRoot\target" }
New-Item -ItemType Directory -Force dist | Out-Null
cargo build --release -p madnotch; if ($LASTEXITCODE) { throw 'build aplikasi gagal' }
Copy-Item "$target\release\madnotch.exe" dist\MadNotch.exe -Force
cargo build --release -p madnotch-setup; if ($LASTEXITCODE) { throw 'build installer gagal' }
Copy-Item "$target\release\madnotch-setup.exe" dist\MadNotch-Setup.exe -Force
