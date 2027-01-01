# Wet road rendering audit

The Android 14 emulator uses ARM64 translation and Lavapipe on a two-vCPU host. The test freezes Pine Ridge at tick 360, 168.6 m, with the imported BMW. The screen is 1200×540 and the reflection is 600×270. This measures rendering a fixed view. Moving through chunks invalidates the shadow cache more often. Test moving laps on a phone separately.

Run these commands on the installed build with the same model cached.

```sh
python3 scripts/capture.py --seconds 6 --audit-layers --out layers.png
python3 scripts/capture.py --seconds 6 --compare-resolve --max-mean-ms 180 --out full.png
```

The first command measures median frame intervals over 15 frames after six settling frames per step. Each step omits one workload. The fragment probe scissors opaque draws to one pixel and leaves other passes running. Costs overlap and cannot be summed. Only the second command checks the release budget. It uses three direct-output rounds of 40 frames each after 12 warm-up frames per switch.

| Probe | Before sharing shadows (ms) | Shared shadows and early depth (ms) |
|---|---:|---:|
| Full scene at start | 515.51 | 368.15 |
| Omit reflection | 360.64 | 319.23 |
| Omit trees from camera draws | 429.05 | 319.02 |
| Omit car | 466.28 | 349.52 |
| Omit city | 440.99 | 320.16 |
| Omit shadows | 384.22 | 390.89 |
| Scissor opaque draws | 244.73 | 131.65 |
| Full scene at end | 509.09 | 395.30 |

Turning off the mirror also bypasses two-view shadow reuse. The difference therefore includes both effects. The main and reflected cameras use one directional depth texture. Streaming, rail changes and camera movement beyond the anchor tolerance invalidate reuse. The vehicle uses its own moving contact footprint. A second change culls trees behind reflected tower foundations, bounds reflected shading to rays reaching the road with extra blur padding, and skips bilateral weights for empty AO kernels.

The original wet road build averaged 526.76 ms on stock output. Compare stock to stock for the optimization delta. The direct path also needed a fix so the secondary camera no longer reset its status.

| Final output | Mean ms | Round P95 ms |
|---|---:|---|
| Stock | 351.49 | 439.44, 379.28, 367.41 |
| Direct | 355.31 | 381.66, 408.61, 409.26 |

Stock frame time fell by 33.3%. Neither path met 180 ms. The direct screenshot had normalized RMSE 0.000175 against the initial scene. This checks only one view and cannot rule out artifacts at other angles or during shadow refreshes.
