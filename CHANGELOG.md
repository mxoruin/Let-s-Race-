## 0.1.49 • Ambient contact shading

- Add two-slice GTAO with a depth and normal guided filter. Extend the sampling radius around the vehicle and soften the four tyre contacts.
- Apply visibility to diffuse sky lighting only. Fuse ambient subtraction with ACES on compatible Android surfaces. Phone frame times remain unverified.
- Connected preview with an extractable asset credential. Downloaded cars are for non-commercial use only.

## 0.1.48 • City visibility and streaming

- Cache city bounds and fallen petals, update changed instance ranges and skip trees fully hidden by solid buildings in the camera view.
- Preserve road shader coordinates on damaged chunk reloads and keep petals aligned across laps. Phone FPS remains unverified.
- Connected preview with an extractable asset credential. Downloaded cars are for non-commercial use only.

## 0.1.47 • Sakura avenues

- Replace procedural trees with instanced Sakura by Jogoss and three oak variants by DJMaesen, CC BY 4.0. Add windblown and settled petals, tyre wear and gritty road edges.
- Rear lamps respond to braking and exhaust glow follows engine load. Phone FPS remains unverified.
- Connected preview with an extractable asset credential. Downloaded cars are for non-commercial use only.

## 0.1.46 • Android depth bandwidth

- Let the GPU discard the single race camera's depth buffer after opaque and masked draws when no later pass needs it. Keep depth testing, shadows, HDR, lighting and resolution unchanged.
- Retain Bevy's standard path for transparent or transmissive draws, skyboxes, custom viewports and sampled depth. Actual bandwidth savings and phone FPS depend on the driver and device.
- Connected preview with an extractable asset credential. Downloaded cars are for non-commercial use only.

## 0.1.45 • Circuit shading and car mesh cleanup

- Bake strip normals when creating track chunks and rebuilding dented barriers. Remove 5,256 repeated BMW race triangles, 3,377 Divo and 2,254 Countach. Keep all vertices and rendering settings.
- Pause with FPS enabled to measure queue drain and residual presentation separately. Physical phone FPS remains unverified.
- Connected preview with an extractable asset credential. Downloaded cars are for non-commercial use only.

## 0.1.44 • Direct HDR output

- Combine ACES and native HUD drawing on compatible RGBA8 sRGB surfaces. Keep full-size half-float scene rendering and the standard fallback.
- Add a repeatable comparison. Frozen emulator frame time averaged 197.30 ms standard and 188.48 ms direct. Phone performance remains unverified.
- Connected preview with an extractable asset credential. Downloaded cars are for non-commercial use only.

## 0.1.43 • Presentation timing

- Restore the default frame queue depth. Graphics → Frame Rate → 60 Fast requests low-latency presentation with a 60 FPS limiter. Switch back to 60 FPS for FIFO if tearing appears.
- PRES measures presentation and view cleanup inside REN. Physical device gains remain unverified.
- Connected preview with an extractable asset credential. Downloaded cars are for non-commercial use only.

## 0.1.42 • Android frame buffering and city materials

- Request a maximum frame latency of three with FIFO presentation. Android can clamp this request. Check input latency and frame pacing on hardware.
- Combine city normal, height and ambient occlusion into one filtered lookup. Brick and glass add 0.67 MiB to the material array. Preserve geometry, resolution and filtering.
- Connected preview with an extractable asset credential. Downloaded cars are for non-commercial use only.

## 0.1.41 • Android frame pacing

- Fix missing startup car texture coordinates. Request the selected frame rate on Android 11+ surfaces. Reserve GPU pass queries for GPU (restart) or explicit profiling runs.
- Pause with FPS enabled to inspect refresh rate, target, limiter sleep, window acquisition and render-thread timings. Phone performance remains unverified.
- Connected preview with an extractable asset credential. Downloaded cars are for non-commercial use only.

## 0.1.40 • Android frame timing

- FPS Counter On now enables pass timing on startup. The pause screen identifies GPU measurements and CPU fallback. Select Light and restart for a counter without profiling overhead.
- Sample the single sun shadow cascade directly and simplify Fresnel math. Physical phone performance is unverified.
- Connected preview with an extractable asset credential. Downloaded cars are for non-commercial use only.

## 0.1.39 • Android course shading

- Pack course normal XY, height and ambient occlusion into one filtered lookup. Reconstruct albedo and roughness in the shader. Four extra layers cost 1.33 MiB.
- Skip shadow lookups on surfaces facing away from the sun. Keep resolution, geometry, 8× anisotropy and lighting settings unchanged. Physical device timings pending.
- Connected preview with an extractable asset credential. Downloaded cars are for non-commercial use only.

## 0.1.38 • Android rendering

- Merged the city and tyre effects into the main 3D pass. Cull offscreen instances and draw projecting facade details before walls.
- Cache instance rotations, move surface projection to vertices and skip unused rust samples. Preserve resolution, geometry, material maps, lighting and filtering.
- Connected preview with an extractable asset credential. Downloaded cars are for non-commercial use only.

## 0.1.37 • Drift handling and chase camera

- Rear slip, progressive handbrake lock, countersteer recovery and speed-sensitive camera motion. Steer into a bend, tap the handbrake and steer back to catch the slide.
- Slip-driven tyre audio, batched skid marks and spray, new tree crowns and chassis contact shadows.
- Connected preview with an extractable asset credential. Downloaded cars are for non-commercial use only.

## 0.1.36 • Surface weathering

- Broke up tiled cracks and stains across asphalt and concrete while keeping paving modules straight.
- Restricted facade rust to individual wall panels below ledges and adjusted roadside foliage highlights.
- Connected preview with an extractable asset credential. Downloaded cars are for non-commercial use only.

## 0.1.35 • Surface materials

- Seven height-derived material sets with matching albedo, normal, roughness and occlusion, mip chains and 8× anisotropic sampling.
- Added masonry, paving, aged metal, glass and asphalt details plus procedural car panel seams, fine wear and lower-body dirt.
- Connected preview with an extractable asset credential. Downloaded cars are for non-commercial use only.

## 0.1.34 • Cached city districts

- Prepare building and street instances on a background worker during loading.
- Copy cached district data in draw order when the car enters a new area. Preserve the same geometry, lighting and materials.
- Connected preview with an extractable asset credential. Downloaded cars are for non-commercial use only.

## 0.1.33 • City avenue

- One seeded city in gameplay and captures, with detailed storefronts, street lighting, cables and a layered skyline.
- Shared mesh templates and reusable GPU instance buffers. CityDraw reports submitted city copies and draws per district change.
- Connected preview with an extractable asset credential. Downloaded cars are for non-commercial use only.

## 0.1.32 • Native graphics baseline

- Linear half-float scene with a single ACES camera pass. Set LEVEL with number keys 0–9. Additional effects are reserved for later builds.
- Added deterministic replay screenshots with scripts/capture.py on a headless Android emulator.
- Connected preview with an extractable asset credential. Downloaded cars are for non-commercial use only.

## 0.1.31 • Track cache and recycling

- Prepare the circuit in a background task during loading, starting with the seven sections around the grid. Cache only the selected detail level in CPU memory.
- Reuse section and prop entities while streaming. Simplify the two farthest forward tree groups, retain near detail and restore damaged fencing on revisits.
- Connected preview with an extractable asset credential. Downloaded cars are for non-commercial use only.

## 0.1.30 • Shared scenery and engine sound

- Instance trees, posts, signs, start markings, garage lighting and furnishings with shared Bevy meshes. Cache local bounds for streaming and separate rail attachments from fixed props.
- Add three generated exhaust loops, retain the sampled shift and garage music, and avoid a second frame limiter on displays already paced by FIFO at the target. CAP shows software sleep time.
- Connected preview with an extractable asset credential. Downloaded cars are for non-commercial use only.

## 0.1.28 • Garage and blossom trees

- Warm and cool garage lights, an original looping lobby instrumental, a music slider and a sampled gear change. Engine voicing follows the selected car.
- Roadside cherry blossoms share the existing terrain batch.
- Connected preview with an extractable asset credential. Downloaded cars are for non-commercial use only.

## 0.1.27 • Race entry

- Hold the scene cover through six settled render frames so streamed cliff geometry can reach the renderer. A five-second fallback prevents an indefinite wait.
- Includes brighter terrain, cached rain and the flat road lighting optimization.
- Connected preview with an extractable asset credential. Downloaded cars are for non-commercial use only.

## 0.1.26 • Race start and dusk visibility

- Keep the transition opaque until two render frames with no pending pipelines, with a two-second fallback. Use a dark clear colour during scene changes.
- Retain the brighter terrain and cached rain from 0.1.25. Compute the flat asphalt's diffuse sky sample once when creating the scene.
- Connected preview with an extractable asset credential. Downloaded cars are for non-commercial use only.

## 0.1.25 • Dusk visibility

- Lift indirect lighting on roads, trees and cliffs while retaining sky exposure and car paint.
- Use a scrolling rain tile and sample asphalt grain from the existing noise texture.
- Connected preview with an extractable asset credential. Downloaded cars are for non-commercial use only.

## 0.1.24 • Android installer compatibility

- Android extracts the compressed ARM64 library during installation. Allow extra free storage for extraction.
- Gradle now packages preview assets directly. The package ID and signing key are unchanged so existing installs can update in place.
- Connected preview with an extractable asset credential. Downloaded cars are for non-commercial use only.

## 0.1.23 • Wet road and headlight performance

- Cache the ground beam profile and use a repeating wet surface lookup shared with tyre audio. Skip rain calculations outside visible streaks.
- Added optional GPU timings in the pause footer. Choose Graphics → FPS Counter → GPU (restart), apply and fully restart. Switch back and restart after measuring.
- Connected preview with an extractable asset credential. Downloaded cars are for non-commercial use only.

## 0.1.22 • Android installation

- Fresh APK signed with the same preview key using both v2 and v3. Android 10 or later with ARM64 support is required.
- Install over your existing version to preserve downloaded cars and settings. Gameplay and rendering are unchanged from 0.1.21.
- Connected preview with an extractable asset credential. Downloaded cars are for non-commercial use only.

## 0.1.21 • Dusk performance

- Apply the same ACES Fitted curve directly in opaque shaders to avoid a full-screen floating-point intermediate and tone mapping pass.
- Stream headlight pose through a persistent 16-byte GPU buffer. Skip lighting outside the beam and reflection lookups on dry asphalt.
- Retain the dusk HDRI, headlights, rain, shadow range, car detail and display resolution.
- Connected preview with an extractable asset credential. Downloaded cars are for non-commercial use only.

## 0.1.20 • Dusk lighting

- Qwantani Sunset (Pure Sky) from Poly Haven lights the outdoor circuit and supplies reflections. Sun colour, direction and shadows follow the panorama.
- HDR rendering with ACES Fitted tone mapping and twin dipped headlights that follow the car.
- Connected preview with an extractable asset credential. Downloaded cars are for non-commercial use only.

## 0.1.19 • Ember clearcoat

- Choose Paint → Ember for a red metallic base with a clearcoat layer. Garage strip lights and sunset reflections move with the car and viewing angle.
- Correct the Countach body material and preserve imported panel normals on garage and race meshes. Tyres and carbon trim stay outside the coat mask.
- Native Bevy shader with precomputed environment maps. No additional scene cameras.
- Connected preview with an extractable asset credential. Downloaded cars are for non-commercial use only.

## 0.1.18 • Rendering and frame diagnostics

- Separate vehicle, background and track shader variants. Draw the background after opaque geometry and remove redundant tree triangles. Prepare the next road and cliff section on a worker thread.
- Preserve resolution, shadow settings, car geometry, wet roads, weather and cliff detail. Optimize native game code for runtime speed.
- Enable FPS Counter and pause after 30 driving frames for frame times. Optional render diagnostics and an Android presentation timing script are documented in the README.
- Connected preview with an extractable asset credential. Downloaded cars are for non-commercial use only.

## 0.1.17 • Race performance

- Keep the selected frame rate when changing scenery quality. If Low previously set your rate to 30 FPS, select 60 FPS once in Graphics.
- Use continuous foreground updates and a single frame limiter before input sampling.
- Render lighter race meshes for all three cars while retaining garage detail. Fence impacts preserve cliff meshes.
- Use hardware shadow filtering, a 768 px shadow map and 72 m range. Low and High sample cliffs every metre. Max retains half-metre spacing.
- Connected preview with an extractable asset credential. Downloaded cars are for non-commercial use only.

## 0.1.16 • Pine Ridge cliffs

- Streamed rock faces on both sides of the circuit, with three layers of geometric displacement and normals recalculated across chunk boundaries.
- A tiled tangent-space normal map adds fine fissures. Directional shadows fall across the cliffs, road and roadside scenery within 96 metres.
- Includes the connected preview garage and extractable download credential. Downloaded cars are for non-commercial use only. See Car Credits in the garage.

## 0.1.15 • Downloadable garage preview

- First launch downloads about 49 MB of GLBs. Retry interrupted transfers or use the built-in garage offline. Verified models stay available offline.
- Switch between the BMW M4 Widebody by vecarz, 2019 Bugatti Divo by Ddiaz Design (both CC BY-NC-SA 4.0) and 2021 Lamborghini Countach LPI 800-4 by Lexyc16 (CC BY-NC 4.0). Non-commercial use only.
- Mobile meshes use simplified geometry and vertex colors. Paint and collision damage remain available.
- This preview contains an extractable shared asset credential.

## 0.1.14 • Three-car garage

- Choose a BMW M4, Lamborghini Aventador or Bugatti Chiron with the garage arrows. Swipe to orbit and tap Paint to change the finish. The last selection is saved on the device.
- Original stylized 3D interpretations with individual bodywork, rims, lights, paint and glass reflections. All three use the existing handling, collision and dent systems. These are not manufacturer CAD models.
- The pause screen shows the selected car.

## 0.1.13 • Pine Ridge turns and impacts

- Steer through S-bends and 135° hairpins. Amber chevrons mark corners and red boards count down braking distances. Three forest sectors share the 8.448 km circuit.
- The car holds its world heading without steering. Steering assist reduces input sensitivity at speed. Use the brake to reverse out of a head-on impact in automatic mode.
- Drive beyond the kerb to the steel rails. Impacts slow the vehicle, dent the body and bend connected fence segments without breaking them. Damage persists across streamed chunks and laps until restart or garage.
- Includes the Victory animation and Settings flicker fix from 0.1.12.

## 0.1.12 • Victory

- Finish the final lap to reveal the native Victory reels, gold impact sweep and finish sound. Tap to continue to the timer, retry and garage actions.
- Settings now animates over the existing game frame without the separate engine blackout.
- Low graphics shortens the reels and skips the flash and sweep. Disabled system animations show the settled title immediately.

## 0.1.11 • Solo pause menu

- Pause over the track with a shaded backdrop, staggered menu, gold Resume sweep and live lap, progress and elapsed time.
- Confirm restart or exit before losing a run. Open the existing native settings from pause and return without resuming.
- Center both chevrons in the settings selectors using the same geometry as the circles.
- Low graphics skips the sweep and ripple. Android reduced motion skips transition animations.

## 0.1.10 • Pine Ridge solo

- Drive an 8.448 km circuit with streamed scenery, a matching minimap and solo progress. One lap is the default. Extra laps take longer.
- Start and exit with a gold sweep, open settings with a slide and blur on Android 12+, fade into results and push the camera on retry. Low graphics uses fades. Disabled Android animations skip page transitions.
- Share the Carbon Gold palette between Android and Bevy. Remove AI cars and the Quick Race selector.

## 0.1.9 • Launcher icon

- Use the supplied IconKitchen artwork for adaptive, themed and legacy Android launcher icons.

## 0.1.8 • Native launch animation and HUD refinements

- Correct the direction of horizontal garage swipes and tilt steering in both landscape orientations.

- Rolling LET'S RACE wordmark, HIOTAKU credit, shuffled messages, animated percentage and gold loading bar. Startup progress uses weighted initialization milestones and shader pipeline readiness. The animation respects disabled system animations.
- Sync Bevy's rendering resolution to the Android window when a resize notification is missed.

- Read RPM from a segmented tachometer. The steering wheel has a high-contrast rim and a center mark.
- Refresh safe-area geometry on resize. Keep tap feedback visible on short presses and isolate the pause touch from the settings button.
- Includes the Carbon Gold HUD, customizable controls, six-car Quick Race and engine, road, weather and interface sounds introduced in 0.1.7.

## 0.1.7 • Carbon Gold HUD and race audio

- Live Bevy minimap, position, lap, speed, RPM, gears and optional FPS. Quick Race adds five basic computer drivers. Time Trial stays solo.
- Wheel, steering buttons or tilt, simultaneous pedals and handbrake, camera switching and automatic or manual transmission. Use Controls to adjust layout, sensitivity and haptics.
- Original synthesized motor, transmission, tyres, wet asphalt, rail contact, rainfall, wind, menus and finish effects. Audio sliders independently adjust engine, environment and effects.
- Tested on Android 14 emulation. Physical hardware, sustained frame pacing and steering feel still need validation. Rivals follow the course without vehicle-to-vehicle collision physics.

## 0.1.6 • Track visibility and startup

- Refresh scene bounds when swapping the garage and circuit or changing scenery detail. Turning away from the garage no longer makes the renderer discard the entire track.
- Replace the Android launch icon with a matching gold loading screen. Keep the loading cover in place until the renderer has a camera and compiled pipelines.

## 0.1.5 • Evening drizzle

- Pine Ridge now has a low setting sun, soft clouds, warm horizon haze and fine animated rain.
- Scattered damp patches on the asphalt pick up sky and sunset highlights as the view changes.
- The weather is visual only. Handling and the indoor garage are unchanged.

## 0.1.4 • Pine Ridge and the garage

- Swipe across the garage to orbit the Vanta GT. Tap Paint to cycle Onyx, Ember and Ice for this session.
- Start a time trial at Pine Ridge. The original oval now has forest banks, steel rails and a wider chase view.
- Return to the garage from pause or results. The garage and track replace each other in memory.
- Early procedural art preview. Realistic vehicle interiors, full handling and device performance validation are still in development.

## 0.1.3 • Native settings

- Open Settings from the grid, pause menu or results. Switch tabs with the icon rail and tap Apply to save on this device. Closing discards unsaved edits.
- Choose scenery density and a 30 or 60 FPS cap, show live FPS, select chase, hood or bumper view and adjust field of view.
- Tune steering sensitivity, pedal and steering backgrounds, and volume for start and finish cues. Select 1, 2, 3 or 5 laps for the next run.
- This preview does not include engine audio, music, cockpit, tilt, AI or advanced lighting. Frame caps are targets.

## 0.1.2 • Edge-to-edge landscape

- Extend the game surface into the camera cutout area and hide system bars on launch and focus recovery.
- Use transparent system bars with immersive swipe controls on Android 10 and newer.

## 0.1.1 • Harbor Oval preview

- Drive an original low-poly coupe around a timed oval with assisted steering, wall drag and a chase camera.
- Use touch steering, gas, brake, pause, resume, restart and retry.
- Native Rust and Bevy on Android 10+ ARM64. Landscape, offline, no network permissions.

This early test build uses simplified handling. Full Rapier vehicle physics, additional cars, opponents, cockpit, audio, saved records, graphics settings and sustained physical-device profiling are still ahead.
