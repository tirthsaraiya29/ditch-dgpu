# Building from source

The repository includes one-command build entry points for Windows, Linux and macOS. They build the complete Rust workspace (core, TUI and desktop) and the native Android application using the same selected build mode.

## Quick start

Run these commands from the repository root:

| Platform | Debug | Release |
|---|---|---|
| Windows | `build.bat debug` | `build.bat release` |
| Linux | `./build.sh debug` | `./build.sh release` |
| macOS | `./build.sh debug` | `./build.sh release` |

On Linux/macOS, if the executable bit is absent after downloading the source, run `chmod +x build.sh` once.

The mode is required only conceptually: omitting it defaults to `debug`. Any other argument is rejected.

## Prerequisites

Install these once:

- **Git** (to obtain the source).
- **Rust stable toolchain** with Cargo, installed through [rustup](https://rustup.rs/).
- **JDK 17 or newer**.
- **Android SDK** with Android SDK Platform 35 and Android Build Tools 35.0.0.
  - Android Studio can install these through SDK Manager.
  - Alternatively, install Android command-line tools and let the script install the platform/build-tools packages when `sdkmanager` is available.
- A working internet connection on the first run, so the script can bootstrap the pinned Gradle 8.11.1 distribution and Gradle can resolve dependencies.

Set `ANDROID_HOME` or `ANDROID_SDK_ROOT` to the SDK directory if it is not in the standard location. The scripts recognize the common default SDK locations on each platform.

## What the scripts do

1. Validate the selected mode and required toolchains.
2. Locate the Android SDK and check for Platform 35.
3. Install Platform 35, Build Tools 35.0.0 and Platform Tools if Platform 35 is missing and `sdkmanager` is available.
4. Download Gradle 8.11.1 into the user's Gradle cache if it is not already present. No system-wide Gradle installation is needed.
5. Build every Rust workspace member in debug or release mode.
6. Build the Android APK with the matching Gradle variant.

The scripts stop on the first failed step and return a non-zero exit code.

## Output locations

| Component | Debug | Release |
|---|---|---|
| Rust workspace | `target/debug/` | `target/release/` |
| Android APK | `app/build/outputs/apk/debug/app-debug.apk` | `app/build/outputs/apk/release/app-release-unsigned.apk` |

The release Android APK is **unsigned** by default. Configure a release signing setup separately before distributing it. The build script deliberately does not generate, embed, or request keystore credentials.

## Build only one component

The one-command scripts build both Rust and Android. For focused development, the underlying commands remain available:

```sh
cargo build --workspace
cargo build --workspace --release

gradle :app:assembleDebug
gradle :app:assembleRelease
```

The scripts use a cached Gradle distribution directly; they do not require a globally installed Gradle executable.
