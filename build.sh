#!/usr/bin/env bash
set -Eeuo pipefail

ROOT="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
MODE="${1:-debug}"
GRADLE_VERSION="8.11.1"
GRADLE_HOME_DIR="${GRADLE_USER_HOME:-$HOME/.gradle}/bootstrap/gradle-$GRADLE_VERSION"
GRADLE_BIN="$GRADLE_HOME_DIR/bin/gradle"

if [[ "$MODE" != "debug" && "$MODE" != "release" ]]; then
  echo "Usage: ./build.sh [debug|release]" >&2
  exit 2
fi

fail() { echo "ERROR: $*" >&2; exit 1; }
info() { printf '\n==> %s\n' "$*"; }

command -v java >/dev/null 2>&1 || fail "JDK 17 or newer is required. Install a JDK and put java on PATH."
JAVA_VERSION="$(java -version 2>&1 | sed -n '1s/.*version "\\([0-9]*\\).*/\\1/p')"
[[ -n "$JAVA_VERSION" && "$JAVA_VERSION" -ge 17 ]] || fail "JDK 17 or newer is required (detected: ${JAVA_VERSION:-unknown})."

if ! command -v cargo >/dev/null 2>&1; then
  fail "Rust/Cargo is missing. Install rustup from https://rustup.rs/ and reopen your terminal."
fi

SDK_ROOT="${ANDROID_SDK_ROOT:-${ANDROID_HOME:-}}"
if [[ -z "$SDK_ROOT" ]]; then
  for candidate in "$HOME/Android/Sdk" "$HOME/Library/Android/sdk"; do
    if [[ -d "$candidate" ]]; then SDK_ROOT="$candidate"; break; fi
  done
fi
[[ -n "$SDK_ROOT" && -d "$SDK_ROOT" ]] || fail "Android SDK not found. Install Android SDK Platform 35 and Build Tools 35.0.0, then set ANDROID_HOME or ANDROID_SDK_ROOT."
export ANDROID_HOME="$SDK_ROOT"
export ANDROID_SDK_ROOT="$SDK_ROOT"

if [[ ! -d "$SDK_ROOT/platforms/android-35" || ! -d "$SDK_ROOT/build-tools/35.0.0" ]]; then
  if [[ -x "$SDK_ROOT/cmdline-tools/latest/bin/sdkmanager" ]]; then
    info "Installing Android SDK Platform 35 and Build Tools 35.0.0"
    "$SDK_ROOT/cmdline-tools/latest/bin/sdkmanager" --sdk_root="$SDK_ROOT" "platforms;android-35" "build-tools;35.0.0" "platform-tools"
  else
    fail "Android SDK Platform 35 or Build Tools 35.0.0 is missing and sdkmanager was not found at cmdline-tools/latest/bin/sdkmanager."
  fi
fi

if [[ ! -x "$GRADLE_BIN" ]]; then
  info "Bootstrapping Gradle $GRADLE_VERSION"
  mkdir -p "$(dirname "$GRADLE_HOME_DIR")"
  ARCHIVE="$(mktemp -t ditch-gradle-XXXXXX.zip)"
  trap 'rm -f "$ARCHIVE"' EXIT
  if command -v curl >/dev/null 2>&1; then
    curl -fL --retry 3 "https://services.gradle.org/distributions/gradle-$GRADLE_VERSION-bin.zip" -o "$ARCHIVE"
  elif command -v wget >/dev/null 2>&1; then
    wget -O "$ARCHIVE" "https://services.gradle.org/distributions/gradle-$GRADLE_VERSION-bin.zip"
  else
    fail "curl or wget is required to download Gradle."
  fi
  UNPACK_DIR="$(mktemp -d)"
  unzip -q "$ARCHIVE" -d "$UNPACK_DIR"
  mkdir -p "$(dirname "$GRADLE_HOME_DIR")"
  mv "$UNPACK_DIR/gradle-$GRADLE_VERSION" "$GRADLE_HOME_DIR"
  rm -rf "$UNPACK_DIR"
fi

cd "$ROOT"
if [[ "$MODE" == "debug" ]]; then
  CARGO_PROFILE="debug"
  ANDROID_TASK="assembleDebug"
else
  CARGO_PROFILE="release"
  ANDROID_TASK="assembleRelease"
fi

info "Building Rust workspace ($MODE)"
if [[ "$MODE" == "debug" ]]; then
  cargo build --workspace
else
  cargo build --workspace --release
fi

info "Building Android application ($MODE)"
"$GRADLE_BIN" --no-daemon --stacktrace ":app:$ANDROID_TASK"

echo
echo "Build completed successfully."
echo "Rust binaries: $ROOT/target/$CARGO_PROFILE/"
if [[ "$MODE" == "debug" ]]; then
  echo "Android APK:   $ROOT/app/build/outputs/apk/debug/app-debug.apk"
else
  echo "Android APK:   $ROOT/app/build/outputs/apk/release/app-release-unsigned.apk"
  echo "NOTE: Release APK is unsigned unless a signing configuration is supplied."
fi
