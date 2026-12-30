# Let's Race

Offline Android circuit racer. Swipe in the garage to inspect the Vanta GT, choose its paint and start a time trial at Pine Ridge. See [the full product plan](docs/PRD.md) for future milestones.

## Play the preview

Install the signed APK from [Releases](https://github.com/pihupihunehu-droid/Let-s-Race-/releases) on Android 10+ with ARM64 and Vulkan support. Tap **Start**, hold **Gas** and use the arrows to change your line. The prototype follows the oval automatically. Counter the outward slide with right steering and ease off before turns. Riding the wall costs speed. Complete one lap for your time, then tap **Retry**.

## Project map

- `crates/game_core` models the course in meters, the car's speed and lateral motion, boundary drag and lap clock. It has no graphics dependencies.
- `crates/game_app` composes Bevy systems, the fixed 60 Hz simulation, chase camera, procedural meshes and touch UI. The simulation rate is independent of the display frame rate.
- `android` hosts the native library in an immersive landscape NativeActivity. Its Android settings dialog uses platform widgets, animation and private SharedPreferences. Bevy opens the dialog via JNI and reads applied values on focus gain. It requests no network permission.
- `scripts` packages, aligns, signs, verifies and publishes previews. Keys live outside source control.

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
