$ErrorActionPreference = 'Stop'
Set-Location $PSScriptRoot
$env:Path="$PWD\trails\runtime;$env:Path"
if (!$env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR="$PWD\target" }
foreach ($project in @('trails','waves')) {
  Push-Location $project
  try {
    cargo test --release --locked --target x86_64-pc-windows-gnu
    if ($LASTEXITCODE) {throw "Tests failed: $project"}
    cargo build --release --locked --target x86_64-pc-windows-gnu
    if ($LASTEXITCODE) {throw "Build failed: $project"}
  } finally { Pop-Location }
}
Copy-Item trails/runtime/*.dll "$env:CARGO_TARGET_DIR\x86_64-pc-windows-gnu\release"
