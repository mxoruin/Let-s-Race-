# Step 1, build 58

The race HUD's FPS Counter shows a half-second sample and decimal MB for the APK plus verified catalog files. Saved Off settings still apply. The capture harness hides variable telemetry on both builds.

Android 14 ARM64 translation on Lavapipe, 1200×540. One 120-frame moving replay per build from 168.6 to 273.0 metres. Both APKs used the new HUD and the same three cars (49,077,064 bytes). The baseline driver process ended before reporting results, so the baseline was collected from the Android process log and screencap.

| Metric | Baseline | Shared templates |
|---|---:|---:|
| Mean ms | 352.15 | 350.31 |
| FPS from mean | 2.84 | 2.85 |
| P95 ms | 421.27 | 402.24 |
| Signed APK bytes | 30,648,594 | 30,640,402 |
| City draws per view | 13 | 9 |

City samples contained 1600, 1558, 1362 and 1102 instances on both runs. Towers, wires and roofs share the box mesh. Walls, windows and stripes share the quad. Other city shapes including lamps retain their dedicated instance batches. District lists still determine membership. Trees, track signs, fence posts and garage props already share mesh and material handles through Bevy batching. Curved road strips and deformable rails remain chunk meshes.

The final PNGs matched exactly. The timing difference is too small to establish a speedup. The 180 ms emulator budget remains unmet.
