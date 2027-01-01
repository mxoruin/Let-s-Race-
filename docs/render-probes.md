# Reproducing the Pine Ridge frame tests

Use the same installed release build, cached BMW, camera, Android 14 emulator, 1200×540 landscape surface, 240 dpi, two virtual cores and Lavapipe for comparisons.

```sh
python3 scripts/capture.py --seconds 6 --drive-probe --max-mean-ms 180 --out drive.png
python3 scripts/capture.py --seconds 6 --compare-resolve --max-mean-ms 180 --out still.png
```

Both commands save a final screenshot before returning a failure if the mean exceeds the supplied budget. Run them separately. Use the same physical phone and graphics settings for hardware comparisons. Do not equate emulator milliseconds with phone milliseconds.

The moving probe starts at 168.6 m after 32 settling frames. It advances the solo test driver one physics tick per rendered frame, discards the initial stationary interval and measures 120 real frame intervals. The final image is at 273.0 m. This fixes distance per frame, so it measures the cost of drawing changing views without simulating the wall-clock distance travelled during stalls. The frozen probe compares three rounds each of stock and direct output. See [the original audit](performance-0.1.50.md).

| Experiment | Frozen direct mean ms | Moving mean ms | Moving P95 ms |
|---|---:|---:|---:|
| Initial planar build with shared shadows | 355.31 | — | — |
| Vectorized GTAO | 349.08 | — | — |
| Vertex-derived tree bounds | 351.78 | 367.17 | 428.01 |
| Tree bounds and facade occlusion | 352.91 | 366.00 | 429.27 |
| Separate sampler for magnified surfaces | — | 375.01 | 436.65 |

The GTAO change was reverted because the difference was within round variation. The two culling runs had identical final images in both tests. The four logged district updates submitted 1613, 1751, 1614 and 1424 city parts before facade occlusion and 1600, 1558, 1362 and 1102 afterward, all in 13 draws. This reduces submitted geometry without a clear timing improvement on the emulator. The direct path and moving path both miss the release budget.

The separate sampler was reverted after the moving test. The retained build uses the original material sampling. Each moving result is one run. On the tree bounds build, Android SurfaceFlinger independently reported 369.14 ms mean and 426.15 ms P95 over 100 presentation intervals overlapping the drive. The CPU-only emulator cannot establish the phone GPU cost.
