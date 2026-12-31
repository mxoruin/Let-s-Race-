"""Sample the last presented game frames on the selected Android device."""
import math
import statistics
import subprocess


def surface(*args):
    return subprocess.check_output(
        ["adb", "shell", "dumpsys", "SurfaceFlinger", *args], text=True
    ).splitlines()


def intervals(rows):
    timestamps = []
    for row in rows:
        fields = row.split()
        if len(fields) != 3 or not fields[1].isdigit():
            continue
        present = int(fields[1])
        if 0 < present < 2**63 - 1 and (not timestamps or timestamps[-1] < present):
            timestamps.append(present)
    return [(b-a)/1e6 for a, b in zip(timestamps, timestamps[1:])][-100:]


if __name__ == "__main__":
    layers = [s for s in surface("--list") if s.startswith(
        "io.letsrace.game/io.letsrace.game.RaceActivity#")]
    if len(layers) != 1:
        raise SystemExit("Open the race and dismiss dialogs before sampling.")
    times = intervals(surface("--latency", layers[0]))
    if len(times) < 30:
        raise SystemExit("Insufficient SurfaceFlinger history. Try the in-game frame report.")
    mean = statistics.mean(times)
    p95 = sorted(times)[math.ceil(len(times)*.95)-1]
    print(f"{len(times)} intervals | {1000/mean:.1f} FPS | mean {mean:.2f} ms | "
          f"median {statistics.median(times):.2f} ms | P95 {p95:.2f} ms")
