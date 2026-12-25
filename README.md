# Open Sky (Rust + Macroquad)

A clean, Ghibli-inspired interactive nature horizon featuring layered alpine mountains, sunlit emerald plains, wind-reactive grass blades, drifting cumulus clouds, soaring birds, floating dandelion seeds, and smooth **Dawn → Noon → Golden Hour → Night** transitions.

## Run Natively (Desktop Window)
```powershell
cargo run --release
```

## Build & Run in Browser (WebAssembly)
```powershell
.\build-wasm.ps1
cd web
python -m http.server 8080
```
Then open `http://localhost:8080`.

## Controls
- **Mouse move:** Parallax depth shift, gently parts grass blades, nudges clouds, and swirls dandelion seeds
- **Click / Space:** Release a burst of floating dandelion seeds
- **1 / 2 / 3 / 4** (or bottom pills / **Left & Right** arrows): Transition sky between Dawn, Noon, Golden Hour, and Night
- **B:** Toggle stronger mountain breeze
- **H:** Hide/show the floating pill UI for pure zen mode
