# Open Sky

A clean, soft, Ghibli-inspired **explorable 3D alpine countryside** built with **Rust + Macroquad 0.4** (runs natively on desktop and in the browser via WebAssembly with zero extra dependencies). Press **`V`** anytime to toggle back to the original **2D illustrated Open Sky** fallback.

## Features
- **True 3D Free-Look World:** Walk, sprint, and fly across a sweeping `540 × 540` rolling valley basin (`WORLD_MAX_RADIUS = 195`) with smooth terrain collision, natural eye height, and 360° perspective depth.
- **Smooth Dawn -> Noon -> Golden Hour -> Night:** Banding-free GLSL ES 1.00 sky dome matching Open Sky's soft palettes, horizon glow bloom, drifting cirrus wisps, refined sunlit halo by day, and a crisp carved crescent moon with twinkling tinted stars and shooting stars at night.
- **360° Misty Alpine Mountains:** Three concentric ridged mountain rings encircling the valley with soft half-Lambert lighting, feathered gully-modulated snow caps, and atmospheric valley mist.
- **Expansive Meadow, Grass & Flora:** Chunked `340 × 340` wind-swaying 3D curved grass field (distance + frustum culled) with a lush central carpet, 180 pastel wildflower drifts with cupped 3D blossoms, and 28 mossy river-stone clusters.
- **Hero Tree & Valley Groves:** Iconic left-vista hero tree landmark with curved trunk, flared roots, sweeping boughs, and rounded wind-breathing Ghibli foliage clusters — plus ~68 distant grove trees and 26 grounded hedgerow shrubs across all 360° with soft alpha-blended contact shadows.
- **Drifting Clouds, Flocks & Living Particles:** 22 velvety multi-puff 3D cumulus clouds, 20 soaring gull-wing birds across 4 flocks, 120 ambient pollen motes that turn into softly breathing emerald-gold fireflies after dusk, 52 wispy dandelion seeds, 28 valley-following pastel butterflies with hinged flapping wings, tumbling leaves, floating petals, and expanding 3D air-ripple rings.
- **Living Countryside Village:** Cozy cream-and-timber Ghibli cottage with terracotta tiled roof, porch, mailbox, split-rail fence, glowing dusk/night windows, and chimney smoke; enlarged natural pond with Fresnel sky/moon reflections, underwater caustics, concentric ripples, wooden pier with glowing lantern, lily pads, lotus blossoms, cattails, koi, and dusk fireflies; winding stepping-stone paths and a lakeside wooden bench.
- **3 Articulated 3D Characters:** **J** (burgundy gold-embroidered salwar kameez & swaying draped dupatta) and **R** (brown zip-up hoodie, black tee, indigo jeans & messy hair) stroll together as a couple along the pond & garden path, while **M** (olive utility vest with pockets & orange badge, glasses, wristwatch & silver kara) relaxes near the wooden bench and cottage. All three have smooth GPU-transformed breathing, head turns, blinking eyes, arm/leg swing, and frosted-glass `[E]` dialogue.
- **Countryside Animals:** A golden-brown pet dog wearing a red collar & gold tag trots loyally alongside **M**; a white Pekin duck and green-headed mallard glide around the pond leaving soft wake lines; three fluffy yellow chicks hop and peck along the shoreline; and three spotted cows graze peacefully across the open valley meadows.
- **Shared Frosted-Glass HUD:** Preserved 2D overlay rendered after `set_default_camera()` with smooth sliding preset indicator, draggable sky-time scrubber, **Calm / Breeze / Gust** wind cycle, auto-fading hint, and pure Zen mode.

## Controls

### 3D Mode *(default)*
| Input | Action |
| --- | --- |
| **Click sky** / **Drag** | Lock pointer for 360° free-look (**`Esc`** releases) or drag without locking |
| **`W` / `A` / `S` / `D`** *(or arrows)* | Walk forward, left, backward, right |
| **`Space` / `Ctrl`** | Smooth free-flight upward / downward (rests at natural walking height on terrain) |
| **`Shift`** | Sprint / faster flight |
| **`E`** | Talk to nearby characters (**J**, **R**, **M**) / advance dialogue (`Esc` closes) |
| **`F`** *(or click while cursor is locked)* | Release a 3D burst of wispy dandelion seeds, pastel petals & an air-ripple ring |
| **Scroll wheel / Drag sky bar** | Smoothly scrub time of day (**Dawn -> Noon -> Golden Hour -> Night**) |
| **`1` / `2` / `3` / `4`** *(or HUD pills)* | Glide smoothly between **Dawn**, **Noon**, **Golden Hour**, and **Night** |
| **`B`** *(or Wind pill)* | Cycle **Calm -> Breeze -> Gust** (shakes loose extra leaves from nearby trees!) |
| **`H`** *(or **Zen** pill)* | Hide / show the frosted-glass HUD |
| **`G`** *(or top-right mode pill)* | Switch between **Zen** and **Experimental** modes |
| **`N`** *(or **Map** pill)* | Open / close the hand-painted **World Map** (Scroll/`+`/`-` zoom, drag pan, fog-of-war) |
| **`M`** *(or **SFX** pill)* | Mute / unmute procedural sound effects |
| **`V`** | Toggle between **3D World** and the original **2D Illustrated Scene** |

### Experimental Mode *(press `G`)*
| Input | Action |
| --- | --- |
| **`1` / `2` / `3` / `Q` / Scroll wheel** | Switch **Field Sidearm (Gun)**, **Meadow Recurve (Bow)**, and **Sky Conduit (Magic)** |
| **Left-click** *(hold for cadence / draw / charge)* | Fire sidearm (with blowback & casing eject), 5-stage bow draw & release, or 6-state dual-hand magic cast |
| **Right-click** *(hold)* | Precision **ADS aim & smooth FOV zoom** |
| **`R`** | Staged reload *(eject mag -> seat fresh mag -> rack slide; breaking targets also refills ammo & EN)* |
| **`Tab`** | Toggle **Arcane Orb ↔ Fireball** (on Magic), or **Gust Pulse ↔ Sun Bolt** (on Gun/Bow) |
| **`F`** *(hold & release)* | Charge and cast the active ability |
| **`T`** | Start / cancel the **45s Timed Range Challenge** (tracks Score, Streak & Best) |
| **`X`** | Full sandbox reset (targets, barrels, crates, pots, marks, burns & arrows) |
| **`Shift` + Scroll wheel** | Scrub time of day while keeping weapon wheel cycling |

### 2D Fallback Mode *(press `V`)*
All original 2D interactions remain intact: mouse parallax & grass parting, context-aware clicks (meadow wave ripples, petals, cloud puffs, tree leaf bursts, night shooting stars), `Space` seed burst, arrow keys, `1`–`4`, `B`, and `H`.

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

> All custom 3D shaders strictly target **GLSL ES 1.00** (explicit `color0 / 255.0`, matched vertex/fragment uniform precision, explicit alpha `BlendState`, tight depth ratio, and every mesh capped safely below Macroquad's 5,000-index drawcall limit) for clean compatibility across desktop OpenGL and WebGL 1/2. Automated deployment to GitHub Pages runs via `.github/workflows/deploy.yml` on pushes to `main`.

## Project Structure
```text
src/
  main.rs                 # App loop, easing, 3D/2D toggle (V), Zen/Experimental orchestration

  core/
    palette.rs            # Shared time-of-day palettes, color math, 2D gradient/glass helpers
    hud.rs                # Shared frosted-glass HUD, sky scrubber, wind cycle & Zen mode
    world_map.rs          # Hand-painted parchment Valley Map (`N`), zoom/pan & progressive fog-of-war
    camera3d.rs           # Smooth Y-up FPS camera, pointer lock + drag fallback, recoil & ADS FOV

  world/
    regions.rs            # 8 interconnected regions, Crystal Lake/pool bounds, trails & discovery
    world_landmarks3d.rs  # Cottages, windmills, fountain, ruins, crystals, waterfalls, shrine & trails
    world3d.rs            # Expanded 620x620 terrain, biome tinting, sky dome & scene orchestrator
    sky3d.rs              # 22 puffy 3D clouds, twinkling star sphere, shooting stars, 20 birds
    mountains3d.rs        # 3 concentric 360° ridged alpine mountain rings with snow & mist
    foliage3d.rs          # Batched 3D grass wind shader, cupped wildflowers, mossy river stones
    trees3d.rs            # Hero 3D tree, ~68 grove trees, hedgerows, soft contact shadows
    particles3d.rs        # World-space seeds, pollen/fireflies, butterflies, leaves, petals, rings
    house3d.rs            # Cozy cream-and-timber cottage, tiled roof, glowing windows, chimney smoke
    pond3d.rs             # Natural reflective pond, caustics, ripples, pier, koi, reeds, lotus
    village3d.rs          # Winding stepping-stone paths, wooden bench, garden beds
    animals3d.rs          # Pet dog with M, swimming pond ducks, shoreline chicks & grazing cattle
    player_body3d.rs      # Camera-relative first-person player body, hands/fingers, boots & gait

  characters/
    character_animation.rs # Idle/walk/talk animation states, blinking, waypoint agents
    characters3d.rs       # Articulated GPU-transformed 3D characters (J, R, M)
    interaction.rs        # Frosted-glass [E] interaction prompt & dialogue panel

  experimental/
    game_mode.rs          # Independent ExperienceMode (Zen/Experimental), Challenge (T), HUD & popups
    materials.rs          # 11-material property catalog, capability flags, events & reactions
    interaction_mgr.rs    # Spatial collider registry (trees, pond, cottage, props) & loop-guarded queue
    surface_fx.rs         # Persistent bullet holes/scorch marks, shards, burns & recoverable arrows
    props3d.rs            # Rolling barrels, crate stacks, pots, swinging bell/lantern, signpost, chimes
    weapons.rs            # Gun, Bow & Magic definitions, reload stages, 6-state casting & spell kinds
    weapon_animation.rs   # First-person dual-arm/hand procedural animation & reload/draw/cast poses
    weapon_view3d.rs      # Articulated sleeves/hands, sidearm, flexing recurve bow & 6 target types
    combat.rs             # Bullseyes, Sliders, Lanterns, Barrels, Crates, Dummies & hit detection
    magic.rs              # Chargeable ability tiers (Gust Pulse / Sun Bolt) & energy regen
    magic_vfx.rs          # Rotating geometric/runic 3D casting circles & dual-hand energy streams
    projectiles.rs        # GLSL ES 1.00 fire/arcane/physical layered blasts, steam, splashes & decals
    sound_fx.rs           # Spatial procedural WAV SFX (weapons, materials, bell, chimes, steam, splash)

  legacy2d/
    sky.rs                # Original 2D sky (fallback)
    mountains.rs          # Original 2D mountains (fallback)
    grass.rs              # Original 2D meadow (fallback)
    trees.rs              # Original 2D hero tree & grove (fallback)
    particles.rs          # Original 2D particles (fallback)

web/
  index.html              # Opaque WebGL host page for the WASM build
build-wasm.ps1            # Helper script to compile and copy open_sky.wasm into web/
.github/workflows/
  deploy.yml              # GitHub Actions CI build & deploy to GitHub Pages
```
