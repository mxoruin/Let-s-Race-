# Pine Ridge rendering audit, 0.1.48

The last reported phone result was 32 FPS, about 31.25 ms per frame. Sustaining 55 FPS needs 18.18 ms or less and 60 FPS needs 16.67 ms. The earlier 34.2 ms phone sample includes a 25.3 ms present span within 28.9 ms of render work. Those numbers overlap. Present can wait for prior work or display scheduling. The screenshot does not isolate a particular shader or prove a frame cap.

## What changed

- The camera previously submitted trees behind solid buildings. Reject only cylinders entirely inside a tower's projected outline, behind the face and between its vertical limits. Leave the light's caster list alone. This assumes opaque box towers, unit tree scale and yaw-only rotation.
- City geometry already used instanced draws. A single visibility change used to compact and upload all visible groups. Cache the bounds once per district, reserve each kind's full capacity and coalesce changed ranges with gaps up to 64 records. This trades more reserved buffer space and potentially more queue writes for fewer copies.
- A synthetic check ran 2,000 frames with 13 groups of 256 records, one visibility flip per frame and a district reset every 50 frames. Replaying the writes reproduced the fully compacted visible lists in order. Transfers counted 279,245 records versus 3,986,988 with full repacking. This workload specifically tests sparse changes. Real turns may change many groups at once.
- Each planted bank reuses 15 stationary petals while nine falling petals still animate. Wrap the sample index before checking the planting cadence. A lap is 8,448 m, which leaves an 8 m remainder at 20 m spacing. Check every 4 m for agreement on consecutive laps.
- Damaged chunks now restore the road-specific vertex channels for grime, tyre tracks and barrier normals on reload.

## Android comparison

Run `python3 scripts/capture.py --apk PATH --seconds 6 --compare-resolve --out frame.png` on each build with the same cached car. Android 14 ARM translation with Lavapipe at 1200×540 renders tick 360, 168.6 m. Each output path gets three rounds of 40 frames after discarding 12 warm-up frames per switch. This frozen view cannot measure streaming, steering or thermal performance on a phone.

Both builds submitted 1,511 city instances in 13 city draws. In 0.1.48 the settled camera list retained 21 out of 54 frustum-visible trees. The other 33 were behind buildings.

| Output | 0.1.47 mean ms | 0.1.48 mean ms | 0.1.47 round P95 ms | 0.1.48 round P95 ms |
|---|---:|---:|---|---|
| Stock | 310.29 | 297.11 | 436.52, 364.18, 349.49 | 357.14, 420.26, 309.81 |
| Direct | 304.98 | 287.87 | 336.89, 351.89, 357.88 | 367.16, 309.13, 316.25 |

The final PNGs matched byte for byte. Direct output took 5.6% less time on average in this run. Round variability was substantial and some P95 samples worsened. Repeat with physical Android hardware over a moving lap including city, cliffs and a collision before drawing conclusions about the 60 FPS goal.
