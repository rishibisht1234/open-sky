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
- **Mouse move:** Soft parallax shift across sky, clouds, and mountains; gently parts meadow grass, sways wildflowers, rustles the hero tree canopy, nudges clouds, and swirls dandelion seeds & butterflies
- **Click / Space:** Context-aware soft ripple — bursts dandelion seeds in the sky, puffs clouds, shakes loose fluttering leaves from the tree canopy, sends a wave ripple with pastel petals across the meadow, or summons a shooting star at night
- **Scroll wheel / Sky bar drag:** Smoothly scrub time of day from Dawn → Noon → Golden Hour → Night
- **1 / 2 / 3 / 4** (or glass pills / **Left & Right** arrows): Glide smoothly between Dawn, Noon, Golden Hour, and Night
- **B** (or Wind pill): Cycle **Calm → Breeze → Gust**
- **H** (or **Zen** pill): Hide/show the frosted-glass HUD for pure zen mode
