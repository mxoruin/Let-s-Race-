"""Freeze a deterministic native race on an installed Android emulator build."""
import argparse
import math
import os
from pathlib import Path
import subprocess
import time

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("--seconds", type=float, default=0)
parser.add_argument("--drift",action="store_true",help="Apply a 350 ms right-hand drift entry before the selected frame")
parser.add_argument("--serial", default=os.environ.get("ANDROID_SERIAL","emulator-5554"))
parser.add_argument("--avd", help="Boot this AVD headlessly if the selected emulator is offline")
parser.add_argument("--apk", type=Path, help="Install or update the preview before capture")
parser.add_argument("--out", type=Path)
parser.add_argument("--profile", action="store_true", help="Enable RaceProfile pass timings in Android logcat")
parser.add_argument("--fast", action="store_true", help="Request 60 Fast without changing saved preferences")
parser.add_argument("--compare-resolve", action="store_true", help="Compare stock and direct output on the same frozen scene")
parser.add_argument("--probe-pause",action="store_true",help="Measure queue drain before presentation on a paused snapshot")
parser.add_argument("--ao",action="store_true",help="Show ambient visibility only")
parser.add_argument("--audit-layers", action="store_true", help="Measure the full scene and isolate each layer before saving")
parser.add_argument("--drive-probe", action="store_true", help="Advance one physics tick per frame and time 120 moving frames")
parser.add_argument("--verify-shadows", action="store_true", help="Check static depth reuse and redraw during the moving probe")
parser.add_argument("--verify-culling", action="store_true", help="Check main and mirror instance ranges over moving city windows")
parser.add_argument("--verify-preload", action="store_true", help="Require a complete Pine Ridge cache before capture and no track cache misses")
parser.add_argument("--max-mean-ms", type=float, help="Fail after capture if the direct path exceeds this frame budget")
args = parser.parse_args()
if args.verify_culling and not args.drive_probe:
    parser.error("--verify-culling requires --drive-probe")
if args.verify_shadows and not args.drive_probe:
    parser.error("--verify-shadows requires --drive-probe")
if args.drive_probe and (args.audit_layers or args.compare_resolve or args.probe_pause or args.ao):
    parser.error("Run the moving test separately")
if args.max_mean_ms is not None and (not (args.compare_resolve or args.drive_probe) or not math.isfinite(args.max_mean_ms) or args.max_mean_ms <= 0):
    parser.error("--max-mean-ms needs --compare-resolve or --drive-probe and a finite positive budget")
if args.audit_layers and (args.compare_resolve or args.probe_pause or args.ao):
    parser.error("Run the layer audit separately from other probes.")
if args.ao and (args.compare_resolve or args.probe_pause):
    parser.error("Capture the AO debug view separately from benchmarks.")
if args.probe_pause and args.compare_resolve:
    parser.error("Run pause and resolve tests separately")
if args.compare_resolve and args.profile:
    parser.error("Pass queries perturb the comparison. Run --profile separately.")
if not 0 <= args.seconds <= 600:
    parser.error("seconds must be between 0 and 600")
frame = round(args.seconds * 60)
target = args.out or Path(f"race-frame-{frame}.png")
package = "io.letsrace.game"


def adb(*cmd, raw=False, timeout=30):
    data = subprocess.check_output(["adb","-s",args.serial,*cmd],timeout=timeout)
    return data if raw else data.decode(errors="replace").strip()


def wait_for(check, reason, seconds=120):
    end = time.monotonic() + seconds
    while time.monotonic() < end:
        if result := check():
            return result
        time.sleep(0.5)
    raise SystemExit(reason)


if args.avd and args.serial not in subprocess.check_output(["adb","devices"],text=True):
    port = args.serial.removeprefix("emulator-")
    if not port.isdecimal():
        parser.error("--avd requires an emulator serial")
    subprocess.Popen(["emulator","-avd",args.avd,"-port",port,"-no-window","-no-audio",
                      "-gpu","lavapipe","-no-snapshot"],stdout=subprocess.DEVNULL,
                     stderr=subprocess.STDOUT,start_new_session=True)
adb("wait-for-device",timeout=120)
wait_for(lambda: adb("shell","getprop","sys.boot_completed")=="1","Android boot timeout")
if args.apk:
    adb("install","--no-incremental","-r",str(args.apk),timeout=180)
adb("shell","am","start","-S","-n",package+"/.RaceActivity",
    "--ez","capture_ao",str(args.ao).lower(),
    "--ez","audit_layers",str(args.audit_layers).lower(),
    "--ez","drive_probe",str(args.drive_probe).lower(),
    "--ez","compare_resolve",str(args.compare_resolve).lower(),
    "--ez","probe_pause",str(args.probe_pause).lower(),
    "--ez","capture_fast",str(args.fast).lower(),
    "--ez","profile_render",str(args.profile).lower(),
    "--ei","capture_frame",str(frame),"--ei","capture_drift",str(int(args.drift)))
pid = wait_for(lambda: adb("shell","pidof "+package+" || true"),"Game did not start",20)


def ready():
    if adb("shell","pidof "+package+" || true") != pid:
        raise SystemExit("Game exited before capture. Check adb logcat.")
    log = adb("logcat","-d","--pid="+pid)
    marker = f"LR_CAPTURE_READY frame={frame} "
    return next((line for line in reversed(log.splitlines()) if marker in line),None)


print(wait_for(ready,"Capture timed out. Check installed build and asset downloads.",180))
if args.drive_probe:
    def drive():
        time.sleep(2)
        lines = adb("logcat","-d","--pid="+pid).splitlines()
        return next((row for row in lines if "LR_DRIVE " in row),None)
    result = wait_for(drive,"Moving test timed out",240)
    print(result,flush=True)
    mean = float(result.split("LR_DRIVE mean=")[1].split()[0])
    if args.verify_culling:
        rows = [line.split("CityDraw ")[1] for line in adb("logcat","-d","--pid="+pid).splitlines() if "CityDraw " in line]
        saved = submitted = 0
        for row in rows:
            counts = dict(pair.split("=") for pair in row.split())
            main, mirror, union = (int(counts[key]) for key in ("main", "mirror", "union"))
            if not (0 < min(main, mirror) <= max(main, mirror) <= union <= main + mirror):
                raise SystemExit(f"Invalid city ranges: {row}")
            submitted += main + mirror
            saved += 2 * union - main - mirror
        if len(rows) < 2 or not saved:
            raise SystemExit("Expected distinct camera ranges across multiple city windows")
        print(f"City samples={len(rows)} submitted={submitted} skipped_vs_union={saved}")
    if args.verify_shadows:
        rows = [line.split("LR_SUN ")[1] for line in adb("logcat","-d","--pid="+pid).splitlines() if "LR_SUN " in line]
        if not rows:
            raise SystemExit("Missing shadow counters")
        print("Shadow cache", rows[-1])
        counts = dict(pair.split("=") for pair in rows[-1].split())
        if int(counts["reuse"]) <= 0 or int(counts["redraw"]) <= 0:
            raise SystemExit("Expected both reuse and refresh while driving")
if args.audit_layers:
    def costs():
        time.sleep(2)
        lines = adb("logcat","-d","--pid="+pid).splitlines()
        rows = [line.split("LR_COST ")[1] for line in lines if "LR_COST " in line]
        return rows if len(rows) >= 8 else None
    print(*wait_for(costs,"Layer audit timed out",360),sep="\n",flush=True)
if args.probe_pause:
    def probe():
        return next((row for row in adb("logcat","-d","--pid="+pid).splitlines() if "LR_PAUSE_PROBE" in row),None)
    print(wait_for(probe,"Pause probe timed out",60))
if args.compare_resolve:
    def results():
        time.sleep(3)
        lines = adb("logcat","-d","--pid="+pid).splitlines()
        rows = [line.split("LR_AB ")[1] for line in lines if "LR_AB " in line]
        if any("unavailable" in row for row in rows):
            raise SystemExit("Direct output unavailable. Check the surface format and logs.")
        return rows if len(rows) >= 6 else None
    rounds = wait_for(results,"Comparison timed out",360)
    print(*rounds,sep="\n",flush=True)
    direct = [dict(pair.split("=") for pair in row.split()) for row in rounds if "stock=false" in row]
    if sorted(int(row["round"]) for row in direct) != [1, 2, 5]:
        raise SystemExit("Missing or repeated direct rounds")
    mean = sum(float(row["mean"]) for row in direct) / 3
    print(f"Direct mean over 120 frames {mean:.2f} ms", flush=True)
previous = None


def stable_png():
    global previous
    windows = adb("shell", "dumpsys", "window", "windows")
    focus = [line for line in windows.splitlines() if "mCurrentFocus=" in line]
    if not focus:
        focus = adb("shell", "dumpsys window | grep mCurrentFocus || true").splitlines()
    if not any(package + "/" in line for line in focus):
        previous = None
        return None
    image = adb("exec-out","screencap","-p",raw=True)
    if image.startswith(b"\x89PNG") and image == previous:
        return image
    previous = image


png = wait_for(stable_png,"Frame did not settle. Check for system overlays.",30)
target.parent.mkdir(parents=True,exist_ok=True)
target.write_bytes(png)
print(target.resolve())
index_rows = {}
for line in adb("logcat", "-d", "--pid="+pid).splitlines():
    if "LR_INDEX " not in line:
        continue
    fields = dict(pair.split("=") for pair in line.split("LR_INDEX ")[1].split())
    totals = index_rows.setdefault(fields["kind"], [0, 0, 0, 0])
    totals[0] += 1
    for i, key in enumerate(("before", "after", "corners"), 1):
        totals[i] += int(fields[key])
for kind, (builds, before, after, corners) in sorted(index_rows.items()):
    print(f"{kind} builds={builds} stored_vertices={before}->{after} triangle_corners={corners}")
if args.verify_preload:
    lines = adb("logcat","-d","--pid="+pid).splitlines()
    def first(marker):
        for i, line in enumerate(lines):
            if marker in line:
                return i
        raise SystemExit(f"Missing preload evidence for {marker}")
    complete = first("MapReady chunks=66 ")
    # Track stats are emitted when the sender disconnects, which can
    # occur one update after the last section was accepted.
    capture = first("LR_CAPTURE_READY ")
    if not (first("TrackCache ready=66 ") < capture and
            first("CityCache ready=264 ") < complete < capture):
        raise SystemExit("Map preload order failed")
    if any("TrackCache miss " in line for line in lines):
        raise SystemExit("Unexpected track generation during capture")
    print("Preload verified for 66 chunks and 264 city windows")
if args.max_mean_ms is not None and not 0 < mean <= args.max_mean_ms:
    raise SystemExit(f"Frame budget exceeded ({args.max_mean_ms:g} ms)")
