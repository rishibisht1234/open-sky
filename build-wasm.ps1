$ErrorActionPreference = "Stop"

Write-Host "Ensuring wasm32-unknown-unknown target is installed..."
rustup target add wasm32-unknown-unknown

Write-Host "Building Open Sky for WebAssembly (release)..."
cargo build --target wasm32-unknown-unknown --release

Copy-Item "target\wasm32-unknown-unknown\release\open_sky.wasm" "web\open_sky.wasm" -Force

Write-Host ""
Write-Host "Build complete! Serve the web folder locally to run in your browser:"
Write-Host "  cd web && python -m http.server 8080"
Write-Host "  Then open http://localhost:8080"
