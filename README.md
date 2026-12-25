# Open Sky

A clean, soft, Ghibli-inspired interactive alpine horizon built with **Rust + Macroquad** (runs natively on desktop and in the browser via WebAssembly with zero extra dependencies).

## Visual Highlights
- **Smooth Dawn -> Noon -> Golden Hour -> Night:** Banding-free GPU vertex-gradient skies, soft horizon glow bloom, drifting cirrus wisps, feathered sunlit rays by day, and a luminous crescent moon with twinkling sparkle stars and shooting stars at night.
- **Painterly Clouds & Soaring Birds:** Soft, unified cumulus clouds with airy feathered edges, gentle bobbing, and curved gull-wing birds alternating between flapping and gliding.
- **Misty Alpine Mountains:** Layered gradient mountain ranges melting smoothly into valley haze, feathered snow caps, sunlit/shaded flanks, animated mist ribbons, and soft rolling foothills.
- **Living Rolling Meadow:** Traveling diagonal wind waves with sunlit grass sheen, drifting cloud shadows, tapered vertex-shaded grass blades, grounded horizon hedgerows, mossy corner river stones, delicate ferns, and pastel wildflowers.
- **Hero Tree & Atmosphere:** Smoothly jointed left-edge hero tree with dappled canopy light and tumbling leaves, silky radiating dandelion seeds, pastel meadow butterflies, warm sunlit pollen motes that turn into softly breathing fireflies after dark, and expanding click air-ripples.
- **Frosted-Glass HUD:** Seamless translucent pill bar with a smooth sliding preset indicator, draggable sky-time scrubber, Calm / Breeze / Gust wind toggle, auto-fading hint, and a pure Zen hide/restore mode.

## Controls
| Input | Action |
| --- | --- |
| **Mouse move** | Soft parallax depth shift across sky, stars, clouds, and mountains; gently parts grass with motion wake, brushes wildflowers & ferns, rustles the hero tree canopy, nudges clouds, and scatters birds, butterflies & dandelion seeds |
| **Click / Space** | Context-aware soft ripple: expands an air-ripple ring and releases dandelion seeds in the sky, puffs clouds, shakes loose fluttering leaves from the tree canopy, sends a wave ripple with pastel petals across the meadow, or summons a shooting star in the high night sky |
| **Scroll wheel / Drag sky bar** | Smoothly scrub time of day from **Dawn -> Noon -> Golden Hour -> Night** |
| **`1` / `2` / `3` / `4`** (or glass pills / **Left & Right** arrows) | Glide smoothly between **Dawn**, **Noon**, **Golden Hour**, and **Night** |
| **`B`** (or Wind pill) | Cycle wind strength: **Calm -> Breeze -> Gust** |
| **`H`** (or **Zen** pill) | Hide or show the frosted-glass HUD (click the corner `Show UI` pill to restore) |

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

> Automated deployment to GitHub Pages is configured via `.github/workflows/deploy.yml` on pushes to `main`.

## Project Structure
```text
src/
  main.rs       # App loop, smooth easing, parallax, context-aware click interactions
  palette.rs    # Time-of-day palettes, color math, GPU gradient/glow/glass mesh helpers
  sky.rs        # Sky gradient, stars, shooting stars, sun/moon, clouds, birds
  mountains.rs  # Layered misty alpine ranges, feathered snow caps, valley mist ribbons
  grass.rs      # Rolling plain, wind waves, grass ripples, tufts, flowers, ferns, rocks
  trees.rs      # Distant grove, horizon hedgerows, hero tree, falling leaf simulation
  particles.rs  # Wispy dandelion seeds, pollen/fireflies, butterflies, petals, air ripples
  hud.rs        # Frosted-glass pill bar, sky-time scrubber, wind cycle & Zen toggle
web/
  index.html    # Opaque WebGL host page for the WASM build
build-wasm.ps1  # Helper script to compile and copy open_sky.wasm into web/
```
