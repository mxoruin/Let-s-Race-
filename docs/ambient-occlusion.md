# Ambient visibility

The Android renderer uses one screen-space GTAO effect. The opaque and cutout phases write HDR colour, diffuse sky contribution with a contact mask, octahedral world normals and reverse-Z depth. The material shaders keep headlight beams, clearcoat, sunlight, emissions, rain and atmospheric haze out of the diffuse sky contribution.

The horizon shader runs at half width and half height. It integrates two bidirectional slices with taps at 4.5, 15, 50 and 93 cm. Near the player a fifth tap at 2.1 m extends coverage inside a 3 m falloff. The ordinary radius is 1 m. Projected sample offsets use the camera projection. The shader rejects samples outside the radius in view space. A nine-tap joint bilateral reconstruction checks the local tangent plane and normal agreement. No frame history or random jitter is used.

Rounded chassis and tyre footprints follow the moving vehicle. The player is the only moving solid vehicle in solo mode. Spray and petals use blended non-depth-writing geometry. Screen-space visibility cannot recover occluders outside the view or hidden behind the first surface.

Each group of four adjacent output pixels shares the same nine horizon samples. A reconstruction pass decodes each neighbouring normal once, evaluates four independent sets of depth and normal weights, and stores the results in RGBA order (top left, top right, bottom left, bottom right). Odd image dimensions clamp the unused lanes at the boundary. The extra RGBA16F attachment requires 1,296,000 bytes at 1200×540 before driver padding.

The direct Android path subtracts the occluded diffuse sky term during ACES. Other output formats use a subtractive blend in HDR before tone mapping. The depth attachment must be stored. Additional memory and bandwidth are required even when few surfaces are occluded.

## Reproduce

Use the same installed preview, car, camera and emulator resolution for both captures.

```sh
python3 scripts/capture.py --seconds 6 --ao --out dist/visibility49.png
python3 scripts/capture.py --seconds 6 --compare-resolve --out dist/scene49.png
```

The AO preview hides the HUD and uses a contrast curve for inspection. The benchmark alternates two output paths with AO enabled, using three rounds of 40 frames per path with 12 warm-up frames per switch. Comparing to the 0.1.48 capture estimates the effect cost across separate runs. The test measures a frozen scene and cannot establish sustained phone performance.

## Measured frame time

Android 14 emulator, Lavapipe software rendering, 1200×540, 168.6 m, BMW M4. All values below are milliseconds on the direct output path.

| Variant | Mean | P95 by round |
|---|---:|---|
| 0.1.48 without GTAO | 287.87 | 367.16, 309.13, 316.25 |
| Separate GTAO composite | 339.83 | 369.21, 380.32, 368.11 |
| 0.1.49 fused composite | 341.20 | 371.19, 380.13, 368.87 |
| Rejected empty-neighbourhood shortcut | 344.66 | 404.17, 427.76, 382.81 |

The fused path saves an HDR pass but did not show a reliable timing win over the separate pass. The released preview cost 18.5% more frame time than the previous build in these runs, equivalent to about 15.6% lower throughput. Physical Android GPU timing, moving-lap P95 and missed presentation deadlines remain unverified.
