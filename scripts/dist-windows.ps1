# Release build of the Windows desktop app into dist/ (x86_64-pc-windows-msvc): $name.zip (the exe, LICENSE, README)
# and the standalone $name.exe. Not code-signed unless WINDOWS_SIGN_PFX (a certificate file) and
# WINDOWS_SIGN_PASSWORD are set (signtool from the Windows SDK). The exe is a GUI program: it has no console, so
# --version prints only where the caller reads the process's output (a pipe or a redirect). Build paths are remapped
# out of the binary.
$ErrorActionPreference = "Stop"
Set-Location (Join-Path $PSScriptRoot "..")
$root = (Get-Location).Path
$m = [regex]::Match((Get-Content Cargo.toml -Raw), '(?ms)^\[workspace\.package\].*?^version = "([^"]+)"')
if (-not $m.Success) { throw "no workspace version in Cargo.toml" }
$ver = $m.Groups[1].Value
$t = "x86_64-pc-windows-msvc"
$env:CARGO_TARGET_DIR = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { Join-Path $root "target" }
$env:RUSTFLAGS = "$env:RUSTFLAGS --remap-path-prefix=$root=C:\build\monitor --remap-path-prefix=$env:USERPROFILE=C:\Users\user"
# C code in dependencies (aws-lc) records its source path in assertions: have cl.exe trim the build prefixes.
$cargoHome = if ($env:CARGO_HOME) { $env:CARGO_HOME } else { Join-Path $env:USERPROFILE ".cargo" }
$env:CFLAGS = "$env:CFLAGS /d1trimfile:$root\ /d1trimfile:$cargoHome\ /d1trimfile:$env:USERPROFILE\"
cargo build --release --locked --manifest-path desktop/Cargo.toml --target $t
if ($LASTEXITCODE -ne 0) { throw "cargo build failed" }
$name = "monitor-$ver-$t"
$exe = Join-Path $env:CARGO_TARGET_DIR "$t\release\monitor.exe"
New-Item -ItemType Directory -Force dist | Out-Null
$stage = Join-Path ([IO.Path]::GetTempPath()) "$name"
Remove-Item -Recurse -Force $stage -ErrorAction SilentlyContinue
New-Item -ItemType Directory -Force $stage | Out-Null
Copy-Item $exe (Join-Path $stage "songnotes-monitor.exe")
Copy-Item LICENSE, README.md $stage
if ($env:WINDOWS_SIGN_PFX) {
  $signtool = Get-ChildItem "C:\Program Files (x86)\Windows Kits\10\bin\*\x64\signtool.exe" | Sort-Object FullName | Select-Object -Last 1
  & $signtool.FullName sign /f $env:WINDOWS_SIGN_PFX /p $env:WINDOWS_SIGN_PASSWORD /fd SHA256 /tr http://timestamp.digicert.com /td SHA256 (Join-Path $stage "songnotes-monitor.exe")
  if ($LASTEXITCODE -ne 0) { throw "signtool failed" }
  Write-Host "signing: certificate"
} else {
  Write-Host "signing: none (not Authenticode signed)"
}
$out = & (Join-Path $stage "songnotes-monitor.exe") --version | Out-String
Write-Host $out
if (-not $out.Contains($ver)) { throw "--version does not report $ver" }
Copy-Item (Join-Path $stage "songnotes-monitor.exe") "dist\$name.exe" -Force
Remove-Item "dist\$name.zip" -ErrorAction SilentlyContinue
Compress-Archive -Path $stage -DestinationPath "dist\$name.zip"
Get-ChildItem dist | Format-Table Name, Length
