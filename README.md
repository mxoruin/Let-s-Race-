# Let's Race

### Roadside trees

- [Sakura Tree 01 - Low Poly Model](https://sketchfab.com/3d-models/sakura-tree-01-low-poly-model-147ae7d0d332456a99ec6195e9b0cd4f) by [Jogoss](https://sketchfab.com/thejogoss9), [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). Converted axes and scale, combined bark and flowers, removed unused UV sets, packed indices and replaced blended transparency with masked petals.
- [Oak trees](https://sketchfab.com/3d-models/oak-trees-d841c3bcc5324daebee50f45619e05fc) by [DJMaesen](https://sketchfab.com/bumstrum), [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). Baked transforms, resized and merged 198 meshes into three variants. The mobile tree shader uses the original base colour and alpha textures with vertex normals. It omits separate oak normal and metallic-roughness textures.

Run `python3 scripts/pack_sakura.py path/to/sakura.glb` and `python3 scripts/pack_oaks.py path/to/oak_trees.glb` to regenerate the checked-in assets from those specific exports. Each mesh and material is shared across streamed chunks for automatic Bevy instancing. Visible instances still need rasterization for each view and shadow pass.

### Race rendering checks in 0.1.45

Run `cargo run -p garage_model --example inspect -- path/to/*.glb` with the downloaded models named by asset ID. The race loader removes repeat faces sharing the same three vertex IDs after clustering. BMW went from 45,363 to 40,107 triangles, Divo from 38,568 to 35,191 and Countach from 24,476 to 22,222. All three kept their previous vertex counts. Circuit strips now carry their horizontal normal components in UV0. Rebuilding bent rails refreshes this data.

With FPS enabled, pause for a few seconds. After a second the renderer waits for submitted GPU work before presentation, discards three warm-up samples and averages twelve pairs. QUEUE includes pending work and driver synchronization. PRESENT includes view cleanup and presentation after the wait. This changes scheduling and includes the pause UI. Use the driving frame time and p95 to judge actual gameplay. Run `python3 scripts/capture.py --seconds 12 --probe-pause --out dist/probe.png` for a repeatable paused test.

Android circuit racer with offline play. The connected preview downloads the BMW M4 Widebody, Lamborghini Countach and Bugatti Divo on first launch (about 49 MB). Swipe to orbit, choose a paint finish and start a time trial at Pine Ridge. See [the full product plan](docs/PRD.md) for future milestones.

## Play the preview

Install the signed APK from [Releases](https://github.com/pihupihunehu-droid/Let-s-Race-/releases) on Android 10+ with ARM64 and Vulkan support. Gameplay defaults to one solo lap of the 8.448 km Pine Ridge course. Extra laps extend the session. Tap **Start** and hold the taller pedal. Use the wheel, arrows or tilt to steer through the bends. The vehicle holds its heading when you release steering. Red boards count down 120, 80 and 40 metres before each hairpin. Hitting a guardrail dents the car and bends the rail. Restarting or returning to the garage clears damage.

Automatic transmission reverses when you hold the brake at rest. In manual mode use **+** from neutral for first gear, or **−** at rest for reverse. Accelerate with the tall pedal in either direction. The camera button cycles chase, hood and bumper. The other upper button applies the handbrake. Pause before changing settings. Gameplay changes apply to the next start.

Controls offers Classic, Mirrored and Compact layouts, plus size, opacity, horizontal inset and vertical offset. Enable the FPS counter under Graphics. Audio uses the media stream. Master, engine, effects and environment levels are independent.

The built-in fallback cars are original procedural interpretations, with a shared handling model and collision footprint. The last car and paint selection are saved locally.

## Project map

- `android/app/src/main/res/values/colors.xml` defines the UI palette. Gradle exposes it to Android and the Rust build script generates Bevy constants from the same file.
- `transitions.rs` controls the page switch under cover, input lock, fade, speed warp and camera push. Android owns the settings animation and applies blur on API 31 and above.
- The course streams seven 128 m chunks around the player, with overlap across the lap boundary. The minimap samples the same centerline as the road.

- `crates/game_core` models the course in meters, the car's speed and lateral motion, boundary drag and lap clock. It has no graphics dependencies.
- `crates/game_app` composes Bevy systems, the fixed 60 Hz simulation, cameras, procedural meshes and touch UI. The simulation rate is independent of the display frame rate. The HUD uses a single generated icon atlas, persistent nodes, per-finger capture and live telemetry. The audio bridge sends driving data to an Android AudioTrack mixer.
- `android` hosts the native library in an immersive landscape NativeActivity. Its Android settings dialog uses platform widgets, animation and private SharedPreferences. Bevy opens the dialog via JNI and reads applied values on focus gain. The app requests internet and connectivity access for garage updates.
- `scripts` packages, aligns, signs, verifies and publishes previews. Keys live outside source control.

The launch overlay uses Android Canvas so it can animate before the first Vulkan frame. The counter tracks weighted startup milestones, including pipeline readiness, and reaches 100 when the garage renderer is ready. Joke messages are local strings. The game makes no downloads during loading.

## Build on Linux x86_64

Install JDK 17, rustup, Android command-line tools, OpenSSL and zip utilities. Rustup reads the pinned toolchain and ARM64 target from rust-toolchain.toml. Gradle uses the included wrapper.

```sh
export ANDROID_HOME="$HOME/Android/Sdk"
sdkmanager --sdk_root="$ANDROID_HOME" 'platform-tools' 'platforms;android-34' 'build-tools;34.0.0' 'build-tools;35.0.0' 'ndk;27.2.12479018'
cargo install cargo-ndk --version 3.5.4 --locked
cargo test --locked -p game_core
scripts/init-key.sh
BUILD_NUMBER=1 scripts/build.sh
adb install -r dist/release/lets-race-release.apk
adb shell am start -n io.letsrace.game/.RaceActivity
```

Run init-key once for a new signing identity. Back up the private directory at `~/.config/lets-race` securely. Updates require the same key. Set RACE_KEY_DIR to use an existing private directory containing preview.jks and password.

## Publish from the development VM

Commit reviewed changes, then run `scripts/publish.sh N` with the next unused integer build number. This runs the build and verification checks, tests launch on the connected ADB device, pushes the exact commit to main and creates a GitHub pre-release with the signed APK. Requires git write access and an authenticated GitHub CLI. Reserve stable releases for the full acceptance criteria in the PRD.

## Downloadable garage

The preview checks the v1 manifest at https://race.hiotaku.in and caches verified files in app-private storage. Partial transfers resume on retry. The garage uses the three known model IDs. The renderer simplifies the selected GLB into one mesh and samples base textures into vertex colors. New IDs need a garage slot and orientation check.

For a connected preview build, store the asset API key as a single line in `$RACE_KEY_DIR/asset-token` (default directory `~/.config/lets-race`) and set `INJECT_PREVIEW_TOKEN=1` when running the build script. The key can be extracted from the resulting APK. Use only a public, download-only development credential. Without injection, select Play offline for the built-in garage.

### Model credits

- BMW M4 Widebody by [vecarz](https://www.vecarz.com), [CC BY-NC-SA 4.0](https://creativecommons.org/licenses/by-nc-sa/4.0/). Repacked glTF and 18 textures into a GLB.
- 2019 Bugatti Divo by Ddiaz Design, [CC BY-NC-SA 4.0](https://creativecommons.org/licenses/by-nc-sa/4.0/).
- 2021 Lamborghini Countach LPI 800-4 by Lexyc16, [CC BY-NC 4.0](https://creativecommons.org/licenses/by-nc/4.0/).

All three models are for non-commercial use. Their respective licenses apply to the in-game models, including mesh simplification and paint changes.

## Frame profiling on Android

Keep the device, display refresh rate, graphics preset, camera and car fixed between runs. Give the garage and race shaders time to warm up. For each change, compare the stationary start grid, a moving run past a cliff and a fence impact. Repeat after sustained play to check for thermal throttling.

- Enable FPS Counter and pause after at least 30 driving frames. FRAME and P95 summarize the latest complete group of 30 engine intervals in milliseconds. UPD is elapsed time across the main app schedule after pacing, excluding render extraction, GPU completion and presentation. CAP measures only the software limiter's sleep. A 60 FPS frame has 16.67 ms available.
- Track streaming keeps seven sections active. The CPU cache is built in track order by a Bevy task and invalidated by a scenery detail change. Filter Android logcat for `TrackCache` to see prepared sections, estimated geometry payload and individual misses. The payload excludes allocator overhead, temporary meshes and GPU memory. Cache misses use synchronous generation to avoid holes. Damaged rail geometry is rebuilt from current joint depths, leaving cached pristine meshes unchanged.
- Inspect instancing with a frame capture at the starting grid and after a chunk boundary. Look for repeated indexed instances of the same mesh in the opaque and shadow passes. Bevy can split batches by view, material, pipeline and device limits. Each 128 m chunk owns separate groups for static props and deforming rail attachments. The garage uses four wall groups and a central bay. Road ribbons, continuous barriers and displaced cliffs retain their unique geometry.
- Run `python3 scripts/frame_times.py` during gameplay to measure presented frames on devices exposing SurfaceFlinger latency history. Compare multiple samples. The script reads up to 100 intervals.
- On and Light use the lightweight report. GPU (restart) enables GPU pass queries at startup with a CPU recording fallback. Apply and fully restart after changing profiling modes. 3D covers opaque rendering and SH covers directional shadows. Missing samples show --.
- Hz shows the Android display rate and TARGET shows the selected FPS. Android 11+ receives a surface frame rate request. WAIT repeats the limiter sleep. ACQ brackets window preparation including swapchain acquisition. REN brackets render graph execution, submission and queuing for presentation. PRES measures the present_frames span inside REN including view cleanup and queueing. It displays -- when unavailable. These render-thread wall times use the latest completed snapshot at each app sample, may include scheduling delays and overlap the app update. Do not add them together as GPU time.
- Frame Rate defaults to 60 FPS with FIFO. 60 Fast requests automatic low-latency presentation with a software cap. The driver may select immediate (possible tearing), mailbox or FIFO. FAST reports the request. Compare the same stretch three times per mode with FPS Counter On. Use scripts/capture.py --fast for a visual check.
- For a separate diagnostic run, launch `adb shell am start -S -n io.letsrace.game/.RaceActivity --ez profile_render true`, start a race, then filter `adb logcat` for `RaceProfile`. Bevy reports pass timings on supported drivers. GPU timestamps require device support. Overlapping spans cannot be summed. Use --ez profile_render false to force profiling off.
- Use [Android GPU Inspector](https://developer.android.com/agi/frame-trace/frame-profiler) to inspect draw calls and [Android frame pacing guidance](https://developer.android.com/games/sdk/frame-pacing) when CPU and GPU timings are below budget but presentation is uneven.

## Dusk lighting

[Qwantani Sunset (Pure Sky)](https://polyhaven.com/a/qwantani_sunset_puresky) by Greg Zaal and Jarod Guest, Poly Haven, CC0. The source panorama is stored at `public/dusk.hdr`. Cargo decodes the Radiance file and bakes a sky map, three GGX reflection levels and cosine-weighted diffuse lighting. The brightest sky pixel sets the sun elevation and tint. The panorama and light rotate together to face the starting straight. A local light-strip probe remains active indoors. The scene writes linear RGBA16Float. Bevy applies ACES Fitted once in the camera pass before the native HUD.

### Drift handling

The arcade model separates vehicle yaw and momentum. Steering and rear lock update twice per 60 Hz simulation tick. The handbrake releases rear grip progressively. Countersteer or ease off power to recover. Steering assist damps yaw without reading the course direction. The chase camera trails the body during slides and widens with speed. Tyre tracks and spray share one optional instanced draw with a fixed 40-tick history.

Run `python3 scripts/capture.py --seconds 3 --drift --out dist/drift.png` to replay a right-hand slide. The optional capture input is confined to the replay driver.

### Surface maps

The Android build bakes seven periodic height fields into one linear RGBA8 texture array. Each material uses two adjacent layers. The first stores albedo and height. The second stores tangent normal XY, roughness and ambient occlusion. Layers 14 through 17 pack normal XY, height and ambient occlusion for concrete, paint, asphalt and paving. Layers 18 and 19 use the same packing for brick and glass. The course and city shaders reconstruct color and estimate roughness after filtering. Nine mip levels and an 8× anisotropic sampler cover oblique surfaces. The array occupies 6,990,480 bytes before GPU alignment.

Material order is brick, concrete, coated metal, asphalt, glass, paving and automotive paint. Brick modules measure 220 × 75 mm including mortar. The 2.1 m shop entrance spans 28 courses or 5.25 paving modules of 400 mm. The build tests check periodic heights, scale and linear colour limits. Vehicle wear and seams use local coordinates shared across car models. These approximate panel locations can differ from individual imported bodywork.

### Native graphics comparisons

The 0.1.45 repeat on the same emulator, size and tick produced the following results. The direct mean moved from 188.48 to 187.85 ms, within run-to-run variation. There is no demonstrated phone speedup. The normalized RGB RMSE against the previous direct frame was 0.00366, with visible differences confined to rail shading in the amplified comparison.

| Block | Path | Mean ms | P95 ms |
|---|---|---:|---:|
| 0 | Standard | 192.77 | 214.47 |
| 1 | Direct | 187.31 | 208.92 |
| 2 | Direct | 190.39 | 217.13 |
| 3 | Standard | 196.88 | 216.13 |
| 4 | Standard | 189.12 | 206.37 |
| 5 | Direct | 185.86 | 209.25 |

The 0.1.44 Android 14 emulator run used Lavapipe software rendering at 1200×540 and tick 720 (500.3 m). Below are raw engine timings in ms, with 40 measured frames per block. Stock block 3 had a large tail spike. This sample cannot predict physical phone performance.

| Block | Path | Mean | P95 |
|---|---|---:|---:|
| 0 | Standard | 198.63 | 219.10 |
| 1 | Direct | 187.20 | 212.45 |
| 2 | Direct | 188.16 | 210.34 |
| 3 | Standard | 199.57 | 377.81 |
| 4 | Standard | 193.69 | 215.43 |
| 5 | Direct | 190.08 | 218.13 |

Run `python3 scripts/capture.py --seconds 12 --compare-resolve --out dist/compare.png` on a connected Android target with the preview installed. This freezes the same deterministic world and camera for six blocks (stock, direct, direct, stock, stock, direct). Each block discards 12 frames then records 40 real engine intervals. The report lists each mean and nearest-rank p95 in milliseconds. This isolates output work on a static view. It excludes streaming and input changes during an actual drive. Keep GPU queries disabled during comparisons.

DIR in the pause footer means the renderer samples the linear half-float scene once per pixel and draws ACES and native UI together into the RGBA8 sRGB output. STD uses Bevy's normal path on other formats, during pipeline warm-up or for a custom viewport. The direct path assumes the game's neutral grading, disabled dither and single full-screen camera. UI blending can differ by small rounding amounts because the final attachment is sRGB.

Gameplay and captures use the same seeded city. A background task caches street and building instances during startup. Every 32 metres, the renderer collects nearby districts. It tests conservative bounds against the camera frustum and refreshes the reusable GPU buffer when membership changes. Each nonempty part type gets one indexed draw in the opaque pass before the sky. Filter Android logcat for CityDraw to see city submissions when districts change. Counts can include occluded or partly visible instances and exclude the rest of the scene.

```sh
source scripts/env.sh
python3 scripts/capture.py --avd Android14 --apk dist/release/lets-race-release.apk --seconds 0 --out dist/start.png
python3 scripts/capture.py --seconds 12 --out dist/turn.png
```

Use a dedicated ARM64-capable emulator with the same resolution, settings and downloaded models. The script starts the specified AVD without a window if offline. It restarts the app, runs the test driver to the nearest 60 Hz simulation tick or finish, freezes weather time, suppresses the live FPS display, and requires two matching PNGs. Launch normally without capture extras to play. The preview asset service must be available on first install.

The paired headlight beams are evaluated in the surface shader using the vehicle position and heading. They do not render extra shadow maps. The sky and reflection maps use square-root RGB encoding with a maximum linear value of 16 for mobile filtering.
