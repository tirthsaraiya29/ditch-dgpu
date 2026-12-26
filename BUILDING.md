# Building from source

The repository includes one-command build entry points for Windows, Linux and macOS. They build the Rust workspace (core, TUI and desktop), the native Android application, and the standalone C++20/C11 inference engine (`engine/`) when present using device-aware defaults.

## Quick start

Run these commands from the repository root:

| Platform | Debug | Release |
|---|---|---|
| Windows | `build.bat debug` | `build.bat release` |
| Linux | `./build.sh debug` | `./build.sh release` |
| macOS | `./build.sh debug` | `./build.sh release` |

On Linux/macOS, if the executable bit is absent after downloading the source, run `chmod +x build.sh` once.

Omitting the mode defaults to `debug`. Any other argument is rejected.

## Prerequisites

Install these once:

- **Git** (to obtain the source).
- **Rust stable toolchain** with Cargo, installed through [rustup](https://rustup.rs/).
- **C++20 / C11 toolchain and CMake** (for the standalone inference engine in `engine/`).
  - Linux: GCC or Clang, CMake 3.20+, Ninja (optional).
  - macOS: Xcode Command Line Tools, CMake 3.20+. Apple Silicon / MLX targets apply on macOS only and are unvalidated on Linux hosts.
  - Windows: MSVC (Visual Studio Build Tools) or Clang, CMake 3.20+.
- **JDK 17 or newer**.
- **Android SDK** with Android SDK Platform 37.2 (`compileSdk`) and Android Build Tools 35.0.0.
  - Android Studio can install these through SDK Manager.
  - Alternatively, install Android command-line tools and let the script install the platform/build-tools packages when `sdkmanager` is available.
- A working internet connection on the first run, so the script can bootstrap the pinned Gradle distribution and Gradle can resolve dependencies.

Set `ANDROID_HOME` or `ANDROID_SDK_ROOT` to the SDK directory if it is not in the standard location. The scripts recognize the common default SDK locations on each platform.

Note: `build.sh` and `build.bat` currently bootstrap Gradle `9.9.4` (update this document if the pinned version in those scripts changes).

## What the scripts do

1. Validate the selected mode and required toolchains.
2. Locate the Android SDK and check for Platform 37.2 (`compileSdk`) and Build Tools 35.0.0.
3. Install Platform 37.2, Build Tools 35.0.0 and Platform Tools if missing and `sdkmanager` is available.
4. Download the pinned Gradle distribution into the user's Gradle cache if it is not already present. No system-wide Gradle installation is needed.
5. Configure, build, and test the standalone C++20/C11 engine into `build-engine/` (unless `--no-engine` is passed).
6. Build every Rust workspace member in debug or release mode.
7. Build the Android APK with the matching Gradle variant.
8. Build the desktop web UI (`apps/ditch-desktop/ui`) with `bun` (or `npm install --no-audit --no-fund`).
9. Install the `ditch`, `ditch-desktop`, `ditchd`, and (when built) `ditch-infer` binaries plus the built desktop UI assets, and configure the user service (`ditchd.service` on Linux, LaunchAgent on macOS, Startup shortcut with `--static-dir` on Windows).

The scripts stop on the first failed step and return a non-zero exit code.

## Standalone C++20/C11 engine (`engine/`)

The standalone inference engine is designed for device-aware, default-on builds without discrete NVIDIA dependencies (no CUDA, cuBLAS, or TensorRT):

- **CPU SIMD** (x86_64 / ARM64) is always enabled as the baseline and fallback backend.
- **Vulkan iGPU** is enabled by default when Vulkan headers/loader are detected, with graceful CPU fallback.
- **Apple Silicon / MLX** is a macOS unified-memory target (unvalidated on Linux hosts).
- **NPU** paths are strictly capability-gated behind runtime hardware and driver probing.
- **SSD streaming** is supported as a target memory-budgeting policy for weights exceeding available RAM.
- **Model targets:** Dense decoder, MoE, and Dory 2.0 4B (loops 1..4). No model weights are bundled on disk.

When `engine/CMakeLists.txt` is present, build and test directly with CMake:

```sh
cmake -S engine -B engine/build -DCMAKE_BUILD_TYPE=Release
cmake --build engine/build --config Release
ctest --test-dir engine/build --output-on-failure -C Release
```

For memory-safety verification on Linux, run with ASan, UBSan, and LSan (see `.github/workflows/engine-sanitizers.yml`).

## Output locations

| Component | Debug | Release |
|---|---|---|
| Rust workspace | `target/debug/` | `target/release/` |
| Standalone engine (scripts) | `build-engine/` | `build-engine/` |
| Android APK | `app/build/outputs/apk/debug/app-debug.apk` | `app/build/outputs/apk/release/app-release-unsigned.apk` |

The release Android APK is **unsigned** by default. Configure a release signing setup separately before distributing it. The build script deliberately does not generate, embed, or request keystore credentials.

## Build only one component

For focused development, the underlying commands remain available:

```sh
cargo build --workspace
cargo build --workspace --release

gradle :app:assembleDebug
gradle :app:assembleRelease
```

The scripts use a cached Gradle distribution directly; they do not require a globally installed Gradle executable.
