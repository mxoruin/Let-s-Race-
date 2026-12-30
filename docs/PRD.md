# LET'S RACE — Technical PRD v2.0

## 1. Product and priorities
Native offline Android 3D circuit racing game, landscape immersive fullscreen, ARM64, built from a headless Linux VM. Primary priority: sustained 60 FPS (16.67 ms frame budget). Secondary priority: realistic graphics and cockpit interiors. Responsive hybrid physics, compact UI and signed APK strictly under 100 MB are required. No WebView, Three.js, login, network dependency or advertising.

## 2. Stack
Rust, Bevy ECS and native Bevy UI, Rapier 3D, wgpu (prefer Vulkan), WGSL where necessary, GLB/glTF, KTX2/Basis textures, Serde with RON/JSON, Android Activity/JNI, Cargo NDK and Gradle. Pin compatible versions and Cargo.lock after validating a minimal Android build. Android 10+ is provisional. Use ARM64-v8a only initially.

## 3. Navigation
```text
Launch → Initial Loading → Interactive 3D Garage Lobby
                             ├─ Car selection: Bugatti / Lamborghini / BMW
                             ├─ Settings overlay
                             └─ START → Race Loading → Starting Grid
                                          → 3-2-1 Countdown → Race
                                              ├─ Pause → Resume / Settings / Restart / Lobby
                                              └─ Results → Restart / Lobby
```
No separate car selection or track selection screens. Compact mode, lap and difficulty selectors may live in the lobby. Android Back closes overlays first; confirm exiting an active race. Preserve settings and selected car. Scope scene entities to states and clean up resources on transitions.

## 4. Loading and lobby
Show branding and real loading progress; no artificial delays. Initialize renderer, input, audio and settings, preload essential garage resources, warm up essential pipelines. Handle loading errors with retry. Race loading prepares track, cars, AI, colliders and shaders before countdown.

Lobby is a real-time premium 3D garage with realistic walls, floor, ceiling, baked lighting, ambient occlusion and environment reflections. Central car preview, swipe orbit, pinch zoom, smooth camera transitions, optional cockpit preview. Top-left branding, top-right settings, left-side vehicle stats, bottom car tabs and prominent START button. No hidden cars rendered; suspend race simulation. Default lobby cap 30 FPS with optional 60 FPS.

## 5. Vehicles and assets
Three selectable vehicles: Bugatti (proposed Chiron AWD), Lamborghini (proposed Aventador AWD), BMW (proposed M4 Competition RWD). Each has distinct handling, torque and gearing, detailed exterior and cockpit, dashboard, steering wheel, independent wheels, suspension animation, brake lights, engine audio, LOD meshes and simplified colliders. Use original or appropriately licensed assets; verify rights to real-world brands and designs before distribution. Exact variants are provisional.

## 6. Gameplay
Quick Race (default), Time Trial and Free Practice. One complete closed circuit initially, six racers including player, default three laps; configurable 1/3/5 laps and Easy/Normal/Hard AI. Starting grid, countdown, ordered checkpoints, lap timing, best lap, position, wrong-way detection, track boundaries, recovery, finish validation and results. Time Trial records personal best; ghost replay optional later.

## 7. Hybrid vehicle physics
Rapier rigid chassis with four-wheel raycast suspension; fixed 60 Hz simulation, interpolated visual transforms, bounded catch-up and CCD where needed. Use simplified colliders, never detailed dynamic visual meshes. Implement torque curves, RPM, automatic/manual gearbox, reverse, drivetrain, engine braking, aerodynamic drag and downforce. Independent spring/damper, wheel load, weight transfer, longitudinal/lateral tyre forces, slip and surface friction. ABS, traction/stability control, speed-sensitive steering, counter-steer and optional drift assist. Handbrake reduces rear grip progressively; recover grip smoothly. Store mass, torque, ratios, wheel radius, steering angle, suspension and tyre tuning in per-car RON files. Do not tie physics to rendering FPS.

## 8. AI and track
AI uses racing-line splines, corner speed prediction, braking, overtaking, obstacle avoidance and recovery. Same basic vehicle physics as player; expensive decisions at 10–20 Hz. Difficulty adjusts braking, speed and overtaking behaviour. Track includes asphalt, kerbs, grass, gravel, barriers, vegetation, start/finish, checkpoints, spawn/recovery points and surface metadata. Spatial chunks, frustum culling, instancing, LOD, simplified static collision and baked lighting. No open world.

## 9. Cameras and controls
Four cameras: chase (smoothed follow and collision avoidance), cockpit (realistic interior and animated wheel), hood and bumper. Switch instantly; configurable FOV, smoothing, shake and speed-based FOV. Save preference.

Three steering modes: virtual wheel, left/right buttons, accelerometer tilt with calibration, dead zone and smoothing. Common accelerator, brake, reverse, handbrake, reset, pause, camera switch and optional manual gears. Multi-touch must support simultaneous steering and pedals; input independent of render frequency. Clear held inputs on focus loss.

## 10. UI and Android
Native Bevy UI with reusable components and design tokens, compact dark translucent panels, readable typography and subtle motion. Use rasterized icons or supported vector renderer. Landscape edge-to-edge immersive fullscreen; respect cutouts and safe areas. HUD: speed, RPM, gear, position, lap, timer, best lap, minimap, wrong-way warning, countdown, pause and camera controls. Wheel bottom-left, pedals bottom-right, speed bottom-center. Avoid excessive screen obstruction. Handle pause/resume, screen lock, audio focus, GPU surface recreation, sensor lifecycle and low memory. No unnecessary permissions.

## 11. Settings
Overlay from lobby or pause. Categories: Graphics, Advanced Graphics, Controls, Camera, Audio, Gameplay, About. Auto-save, reset defaults, show unsupported features only when supported. Presets Low, High, Max; changing an individual setting selects Custom.

| Setting | Low | High | Max |
|---|---|---|---|
| Render scale | 65% | 85% | 100% |
| Texture/model quality | Low | High | Max |
| Shadows | Off | Medium | High |
| Shadow distance | Short | Medium | Long |
| Reflections | Static | Environment | Enhanced |
| Anti-aliasing | Off/Low | Medium | High |
| Ambient occlusion | Off | Low | High |
| Bloom | Off | Low | High |
| Motion blur | Off | Off | Optional |
| Particles/vegetation | Low | High | Max |
| Draw distance | Short | Medium | Long |
| Dynamic resolution | On | On | On |
| Target FPS | 60 | 60 | 60 |

### Advanced graphics
- Display: 30/60 FPS limit, 50–100% render scale, dynamic resolution, adaptive graphics, FPS counter, supported VSync options.
- Geometry: model, vehicle and environment detail Low/High/Max; LOD and draw distance Low/Medium/High.
- Textures: quality, filtering, anisotropy Off/2x/4x/8x/16x where supported.
- Lighting: quality, shadows Off/Low/Medium/High, shadow resolution 512/1024/2048, distance, contact shadows, AO, reflections.
- Post-processing: anti-aliasing, motion blur Off/Low/High, bloom, depth of field, lens flare, vignette, color grading.
- Effects: particles, tyre smoke, dust Off/Low/High; skid marks and speed effects toggles; vegetation and environmental detail/reflections.

Apply cheap changes immediately; defer expensive asset or pipeline changes to safe transitions. Keep requested and effective settings separate. Notify when adaptive protection reduces quality. Verify feature availability on selected Bevy version/backend; do not expose inert controls.

### Other settings
Controls: steering mode/sensitivity/dead zone, wheel rotation, tilt calibration, smoothing, auto acceleration, transmission, ABS, traction/stability/drift assistance, vibration, control size and opacity. Camera: FOV, smoothing, shake, sensitivity. Audio: master, engine, effects, music, opponent and environment volume, mute. Gameplay: mode, difficulty, lap count.

## 12. Graphics and adaptive performance
PBR materials, normal/roughness maps, baked AO, environment lighting, optimized sunlight/shadows, wheel animation, brake lights, smoke and skid marks. No real-time ray tracing or expensive full-scene reflections. Use dynamic resolution, instancing, LOD, culling, compressed textures, pooled effects, cached resources, no unnecessary per-frame allocations, and shader warm-up. Monitor average FPS, frame-time spikes, CPU/GPU time where available, memory and Android thermal status. Reduce render scale, shadows, particles, reflections, environment detail, LOD distance and post-processing progressively; stable 30 FPS fallback only when necessary. Use hysteresis and gradual recovery, never exceed requested quality. Allow disabling adaptive graphics but retain critical thermal protections. Never change physics to compensate for GPU load.

## 13. Audio and persistence
RPM/load-dependent engine sounds, gear changes, tyres, collisions, surfaces, wind, countdown and finish cues; compressed assets and bounded simultaneous sources. Save selected vehicle, settings, best laps and statistics in app-private storage using versioned serialization, atomic replacement and corrupted-save recovery. No server.

## 14. Architecture
Cargo workspace; game_app composition root, game_core shared contracts. Independent feature plugins with acyclic dependencies. AppState: Boot, InitialLoading, Lobby, RaceLoading, Race, Results, Error. RaceState: StartingGrid, Countdown, Running, Paused, Finished. OverlayState: None, Settings, AdvancedGraphics, Pause, Confirmation. Disable inactive systems, avoid duplicate cameras/audio, release unused assets. Pipeline: input → AI → engine → suspension/tyres → physics → race progress → interpolation → camera/audio/HUD → render.

## 15. Organized project structure
```text
lets-race/
├── Cargo.toml
├── Cargo.lock
├── rust-toolchain.toml
├── README.md
├── CHANGELOG.md
├── LICENSE
├── .gitignore
├── .cargo/config.toml
├── crates/
│   ├── game_app/              # Cargo.toml + src/lib.rs, main.rs, bootstrap.rs, plugins.rs
│   ├── game_core/             # states, events, resources, schedule, errors
│   ├── game_assets/           # registry, loader, preload, progress, lifecycle
│   ├── game_vehicle/          # components, config, spawn, engine, transmission,
│   │                          # drivetrain, suspension, tyres, steering, brakes,
│   │                          # assists, aerodynamics, drift, animation, telemetry
│   ├── game_physics/          # setup, timestep, collision, surfaces, interpolation, recovery
│   ├── game_track/            # config, loader, chunks, checkpoints, racing_line, spawn_points
│   ├── game_race/             # countdown, progress, laps, position, timer, results, modes/
│   ├── game_ai/               # driver, navigation, overtaking, avoidance, difficulty, recovery
│   ├── game_camera/           # chase, cockpit, hood, bumper, orbit, smoothing, collision
│   ├── game_input/            # actions, touch, steering_wheel, buttons, tilt, calibration
│   ├── game_graphics/         # renderer, materials, lighting, shadows, reflections,
│   │                          # lod, culling, instancing, particles, post_processing, quality/
│   ├── game_performance/      # frame_monitor, frame_pacing, adaptive_quality,
│   │                          # memory_monitor, thermal_monitor, shader_warmup, profiler
│   ├── game_audio/            # mixer, engine, tyres, collisions, environment
│   ├── game_lobby/            # garage, car_selection, preview, transitions
│   ├── game_settings/         # schema, defaults, validation, manager
│   ├── game_storage/          # save, load, migration, recovery
│   ├── game_platform/         # desktop.rs, android/{activity,lifecycle,fullscreen,sensors,safe_area,thermal,vibration}.rs
│   └── game_ui/
│       ├── Cargo.toml
│       └── src/
│           ├── lib.rs
│           ├── navigation.rs
│           ├── layout.rs
│           ├── theme/         # colors, typography, spacing, motion
│           ├── components/    # button, slider, toggle, selector, progress_bar, dialog, panel
│           ├── screens/       # loading/, lobby/, race_loading/, race/, results/
│           ├── overlays/      # pause.rs, confirmation.rs, settings/
│           │   └── settings/  # graphics, advanced, controls, camera, audio, gameplay
│           └── hud/           # speedometer, tachometer, minimap, race_stats, steering, pedals
├── assets/
│   ├── vehicles/
│   │   ├── bugatti/           # models/{lod0,lod1,lod2,interior,wheels}.glb, textures/, audio/, vehicle.ron
│   │   ├── lamborghini/       # same per-vehicle layout
│   │   └── bmw/               # same per-vehicle layout
│   ├── tracks/circuit_01/     # models/, chunks/, textures/, colliders/, racing_line.ron,
│   │                          # checkpoints.ron, spawn_points.ron, track.ron
│   ├── environments/         # garage/{models,textures,lighting}, skyboxes/, vegetation/
│   ├── shared/               # materials/, textures/, meshes/, particles/
│   ├── shaders/              # vehicle_paint.wgsl, glass.wgsl, skid_marks.wgsl, ui_effects.wgsl
│   ├── ui/                   # icons/, fonts/, branding/, textures/
│   ├── audio/                # music/, ui/, environment/, effects/
│   └── configs/              # graphics/{low,high,max}.ron, default_settings.ron, race_defaults.ron, performance.ron
├── android/
│   ├── settings.gradle.kts
│   ├── build.gradle.kts
│   ├── gradle.properties
│   ├── gradlew
│   ├── gradle/wrapper/
│   └── app/
│       ├── build.gradle.kts
│       ├── proguard-rules.pro
│       └── src/main/
│           ├── AndroidManifest.xml
│           ├── java/
│           ├── jniLibs/arm64-v8a/
│           ├── assets/        # generated from root assets
│           └── res/          # drawable/, mipmap/, values/
├── tools/                    # asset_pipeline/, model_optimizer/, texture_compressor/, track_validator/
├── scripts/                  # setup-vm.sh, setup-android.sh, check-environment.sh,
│                             # optimize-assets.sh, validate-assets.sh, build-debug.sh,
│                             # build-release.sh, sign-apk.sh, install-device.sh, collect-logs.sh, benchmark.sh
├── tests/                    # integration/, physics/, vehicle/, race/, navigation/, performance/
├── benchmarks/               # cpu/, physics/, rendering/, device_reports/
├── docs/                     # PRD.md, ARCHITECTURE.md, NAVIGATION.md, DESIGN_SYSTEM.md,
│                             # PHYSICS.md, GRAPHICS.md, PERFORMANCE.md, BUILD_ANDROID.md,
│                             # ASSET_GUIDELINES.md, TESTING.md
├── dist/{debug,release}/
└── target/
```
Each crate has Cargo.toml and src/lib.rs; named modules are Rust files unless marked as directories. Use mod.rs or explicit module declarations consistently. Create modules progressively, not empty scaffolding. Keep UI separate from gameplay, platform-specific code isolated, graphics configuration separate from rendering, and shared assets deduplicated. Android packaged assets and native libraries are generated, not independently maintained. Ignore build outputs and signing secrets. Register integration tests explicitly in workspace crates or test harnesses.

## 16. Performance and size budgets
60 FPS race, 30 FPS default lobby, 60 Hz physics, 10–20 Hz AI, peak RAM target 600 MB, about 200 visible draw calls and 250k visible triangles, texture memory target 150 MB, startup and race loading target 5 seconds each. These are provisional engineering budgets, not measured results.

| APK component | Budget (MB) |
|---|---:|
| Engine/native libraries | 25 |
| Three vehicle assets | 18 |
| Track | 15 |
| Garage | 7 |
| Shared textures | 15 |
| Audio | 8 |
| UI/Android resources | 3 |
| Reserve | 9 |
| Total | 100 |

Strip symbols, enable LTO where appropriate, remove unused engine features/assets, compress textures/audio, optimize GLB and package ARM64 only. Signed APK must be below 100 MB; reserve is not a spending target.

## 17. Linux VM build
Recommended Ubuntu 24.04, 4–8 vCPU, 8–16 GB RAM, 60 GB storage. GPU not needed for compilation. Install Rust/Cargo, SDK CLI, NDK, compatible JDK, Gradle wrapper, Cargo NDK, Git and asset tools. Prefer user-writable installation without sudo. Verify Bevy/Rapier and Android Activity/entry-point compatibility before pinning versions. Configure cdylib and Gradle packaging. Example native build (after configuration):
```bash
rustup target add aarch64-linux-android
cargo install cargo-ndk --locked
cargo ndk -t arm64-v8a -o android/app/src/main/jniLibs build -p game_app --release --lib
```
Scripts validate environment, optimize/package assets, compile, run Gradle, sign, verify size and produce dist/debug/lets-race-debug.apk and dist/release/lets-race-release.apk. Keep signing secrets outside repository. Reproducible builds and documented toolchain versions required.

## 18. Testing and acceptance
Unit tests: torque, gearing, suspension, tyres, checkpoints, lap validation, settings and save migration. Integration: navigation, car selection, race, AI, camera, settings and scene cleanup. Physical Android tests: multi-touch, tilt, fullscreen/cutouts, background/resume, screen lock, GPU recreation, audio focus, thermal and low memory. Record average FPS, 1% lows, P95/P99 frame times, CPU/GPU timing, peak RAM, battery, thermal and APK size. Run repeatable 30-minute races. Select reference mid-range device before finalizing measurable thresholds; 60 FPS target must be validated under sustained gameplay, with stable 30 FPS fallback for weaker devices. Max quality at 60 FPS is not guaranteed on every device.

Release requires native signed APK under 100 MB, fully offline landscape navigation, all three cars and cockpit views, complete track, functional AI and modes, all controls/cameras, Low/High/Max/Custom settings, persistence, adaptive quality, no reproducible major stutter/crash and successful sustained device tests.

## 19. Development roadmap
0. Validate minimal native 3D APK, touch and physical device rendering before full development.
1. Workspace, states, loading, settings and diagnostics.
2. One-car physics prototype and test track; profile 60 FPS.
3. Garage and three-car selection, orbit preview and Start.
4. Racing circuit, AI, laps, countdown and results.
5. HUD, controls, cameras, pause and settings.
6. Graphics presets, advanced settings and adaptive performance.
7. Realistic interiors, optimized materials, lighting, audio and effects.
8. CPU/GPU/memory profiling, asset compression, thermal and frame pacing.
9. Regression tests, signed APK, size validation and reproducible build documentation.

## 20. Mandatory implementation rules
Read PRD first; implement incrementally and compile/test each phase. Verify dependencies and supported rendering features. Never fabricate benchmarks. Preserve offline native architecture and separate physics from rendering. Avoid unnecessary dependencies, circular crates and duplicate assets. Maintain changelog and documentation. Use licensed assets and protect signing credentials. No online multiplayer, accounts, cloud saves, open world, ads, purchases, ray tracing or full vehicle destruction in v1.

**Golden rule: PERFORMANCE FIRST. GRAPHICS SECOND.** Optimize, downgrade or disable effects that compromise stable frame pacing.

## 21. Open decisions and limitations
Exact car variants, Android minimum version, reference test device, engine versions, asset rights and feature support require validation. Six racers, one circuit, default three laps and 30 FPS lobby are proposed defaults. Performance and size budgets are targets, not measured benchmarks. No game or APK has been built by this document.
