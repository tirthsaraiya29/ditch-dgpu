#!/usr/bin/env bash
set -Eeuo pipefail

ROOT="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
MODE="debug"
BUILD_ENGINE=1
for arg in "$@"; do
  case "$arg" in
    debug|release) MODE="$arg" ;;
    --no-engine) BUILD_ENGINE=0 ;;
    *) echo "Usage: ./build.sh [debug|release] [--no-engine]" >&2; exit 2 ;;
  esac
done
GRADLE_VERSION="9.9.4"
GRADLE_HOME_DIR="${GRADLE_USER_HOME:-$HOME/.gradle}/bootstrap/gradle-$GRADLE_VERSION"
GRADLE_BIN="$GRADLE_HOME_DIR/bin/gradle"

fail() { echo "ERROR: $*" >&2; exit 1; }
info() { printf '\n==> %s\n' "$*"; }

command -v java >/dev/null 2>&1 || fail "JDK 17 or newer is required. Install a JDK and put java on PATH."
JAVA_VERSION="$(java -version 2>&1 | sed -n '1s/.*version "\([0-9]*\).*/\1/p')"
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
[[ -n "$SDK_ROOT" && -d "$SDK_ROOT" ]] || fail "Android SDK not found. Install Android SDK Platform 37.2 (compileSdk) and Build Tools 35.0.0, then set ANDROID_HOME or ANDROID_SDK_ROOT."
export ANDROID_HOME="$SDK_ROOT"
export ANDROID_SDK_ROOT="$SDK_ROOT"

if [[ ! -d "$SDK_ROOT/platforms/android-37.2" || ! -d "$SDK_ROOT/build-tools/35.0.0" ]]; then
  if [[ -x "$SDK_ROOT/cmdline-tools/latest/bin/sdkmanager" ]]; then
    info "Installing Android SDK Platform 37.2 and Build Tools 35.0.0"
    "$SDK_ROOT/cmdline-tools/latest/bin/sdkmanager" --sdk_root="$SDK_ROOT" "platforms;android-37.2" "build-tools;35.0.0" "platform-tools"
  else
    fail "Android SDK Platform 37.2 or Build Tools 35.0.0 is missing and sdkmanager was not found at cmdline-tools/latest/bin/sdkmanager."
  fi
fi

if [[ ! -x "$GRADLE_BIN" ]]; then
  info "Bootstrapping Gradle $GRADLE_VERSION"
  mkdir -p "$(dirname "$GRADLE_HOME_DIR")"
  ARCHIVE="$(mktemp -t ditch-gradle-XXXXXX.zip)"
  trap 'rm -f "$ARCHIVE"' EXIT
  if command -v curl >/dev/null 2>&1; then
    curl -fL --retry 3 "https://services.gradle.org/distributions/gradle-$GRADLE_VERSION-bin.zip" -o "$ARCHIVE"
    EXPECTED_SHA="$(curl -fsSL --retry 3 "https://services.gradle.org/distributions/gradle-$GRADLE_VERSION-bin.zip.sha256" | tr -d '[:space:]')"
  elif command -v wget >/dev/null 2>&1; then
    wget -O "$ARCHIVE" "https://services.gradle.org/distributions/gradle-$GRADLE_VERSION-bin.zip"
    EXPECTED_SHA="$(wget -qO- "https://services.gradle.org/distributions/gradle-$GRADLE_VERSION-bin.zip.sha256" | tr -d '[:space:]')"
  else
    fail "curl or wget is required to download Gradle."
  fi
  ACTUAL_SHA="$( (sha256sum "$ARCHIVE" 2>/dev/null || shasum -a 256 "$ARCHIVE") | awk '{print $1}')"
  [[ -n "$EXPECTED_SHA" && "$ACTUAL_SHA" == "$EXPECTED_SHA" ]] || fail "Gradle archive SHA-256 verification failed."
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

if [[ "$BUILD_ENGINE" -eq 1 ]]; then
  command -v cmake >/dev/null 2>&1 || fail "CMake 3.20+ is required to build the inference engine (pass --no-engine to skip)."
  info "Probing device hardware for inference engine build parameters"
  HOST_OS="$(uname -s)"
  HOST_ARCH="$(uname -m)"
  CPU_CORES="$(nproc 2>/dev/null || sysctl -n hw.ncpu 2>/dev/null || echo 4)"
  # Reserve threads on laptops to avoid saturating memory/UI during builds.
  BUILD_JOBS="$CPU_CORES"
  if [[ "$CPU_CORES" -gt 4 ]]; then BUILD_JOBS=$((CPU_CORES - 1)); fi

  MEM_MB=0
  if [[ -r /proc/meminfo ]]; then
    MEM_MB="$(awk '/MemTotal/ {printf "%d", $2/1024}' /proc/meminfo)"
  elif command -v sysctl >/dev/null 2>&1; then
    MEM_BYTES="$(sysctl -n hw.memsize 2>/dev/null || echo 0)"
    MEM_MB=$((MEM_BYTES / 1024 / 1024))
  fi
  if [[ "$MEM_MB" -gt 0 && "$MEM_MB" -lt 8192 && "$BUILD_JOBS" -gt 2 ]]; then
    BUILD_JOBS=2
  fi

  ENGINE_CMAKE_TYPE="RelWithDebInfo"
  [[ "$MODE" == "release" ]] && ENGINE_CMAKE_TYPE="Release"
  [[ "$MODE" == "debug" ]] && ENGINE_CMAKE_TYPE="Debug"

  ENGINE_FLAGS=(-DCMAKE_BUILD_TYPE="$ENGINE_CMAKE_TYPE" -DDITCH_TESTS=ON -DDITCH_NPU=ON)
  command -v ninja >/dev/null 2>&1 && ENGINE_FLAGS+=(-G Ninja)

  # Detect Vulkan SDK/headers (non-NVIDIA GPU backend).
  HAS_VULKAN=OFF
  if [[ -f /usr/include/vulkan/vulkan.h || -n "${VULKAN_SDK:-}" ]]; then
    HAS_VULKAN=ON
  fi
  ENGINE_FLAGS+=(-DDITCH_VULKAN="$HAS_VULKAN")

  # Detect SIMD capabilities without assuming widest vector is always fastest.
  HAS_AVX2=OFF
  HAS_AVX512=OFF
  HAS_NEON=OFF
  if [[ "$HOST_ARCH" == "x86_64" && -r /proc/cpuinfo ]]; then
    grep -qw avx2 /proc/cpuinfo && HAS_AVX2=ON
    grep -qw avx512f /proc/cpuinfo && HAS_AVX512=ON
  elif [[ "$HOST_ARCH" == "arm64" || "$HOST_ARCH" == "aarch64" ]]; then
    HAS_NEON=ON
  fi
  ENGINE_FLAGS+=(-DDITCH_AVX2="$HAS_AVX2" -DDITCH_AVX512="$HAS_AVX512" -DDITCH_NEON="$HAS_NEON")

  # Enable MLX flag only on Apple Silicon.
  HAS_MLX=OFF
  if [[ "$HOST_OS" == "Darwin" && "$HOST_ARCH" == "arm64" ]]; then
    HAS_MLX=ON
  fi
  ENGINE_FLAGS+=(-DDITCH_MLX="$HAS_MLX")

  echo "Detected: os=$HOST_OS arch=$HOST_ARCH cores=$CPU_CORES jobs=$BUILD_JOBS ram_mb=$MEM_MB avx2=$HAS_AVX2 avx512=$HAS_AVX512 neon=$HAS_NEON vulkan=$HAS_VULKAN mlx=$HAS_MLX"
  info "Building C/C++ inference engine ($ENGINE_CMAKE_TYPE)"
  cmake -S "$ROOT/engine" -B "$ROOT/build-engine" "${ENGINE_FLAGS[@]}"
  cmake --build "$ROOT/build-engine" --parallel "$BUILD_JOBS"
  ctest --test-dir "$ROOT/build-engine" --output-on-failure
fi

info "Building Rust workspace ($MODE)"
if [[ "$MODE" == "debug" ]]; then
  cargo build --workspace
else
  cargo build --workspace --release
fi

info "Building Android application ($MODE)"
"$GRADLE_BIN" --no-daemon --stacktrace ":app:$ANDROID_TASK"

info "Installing binaries and configuring ditchd startup service"
INSTALL_BIN="$HOME/.local/bin"
INSTALL_UI="$HOME/.local/share/ditch-dgpu/ui"
mkdir -p "$INSTALL_BIN" "$INSTALL_UI"
# Replace binaries atomically to avoid Linux ETXTBSY ("Text file busy").
for bin in ditch ditch-desktop ditchd; do
  install -m 755 "$ROOT/target/$CARGO_PROFILE/$bin" "$INSTALL_BIN/$bin.new"
  mv -f "$INSTALL_BIN/$bin.new" "$INSTALL_BIN/$bin"
done
if [[ "$BUILD_ENGINE" -eq 1 && -x "$ROOT/build-engine/ditch-infer" ]]; then
  install -m 755 "$ROOT/build-engine/ditch-infer" "$INSTALL_BIN/ditch-infer.new"
  mv -f "$INSTALL_BIN/ditch-infer.new" "$INSTALL_BIN/ditch-infer"
fi
if [[ -d "$ROOT/apps/ditch-desktop/ui" ]]; then
  info "Building Desktop web UI"
  if command -v bun >/dev/null 2>&1; then
    (cd "$ROOT/apps/ditch-desktop/ui" && bun install --frozen-lockfile && bun run build)
  elif command -v npm >/dev/null 2>&1; then
    (cd "$ROOT/apps/ditch-desktop/ui" && npm install --no-audit --no-fund && npm run build)
  fi
fi
if [[ -d "$ROOT/apps/ditch-desktop/ui/dist" ]]; then
  rm -rf "$INSTALL_UI"/*
  cp -r "$ROOT/apps/ditch-desktop/ui/dist"/* "$INSTALL_UI/"
fi

if [[ "$(uname -s)" == "Linux" ]] && command -v systemctl >/dev/null 2>&1; then
  SERVICE_DIR="$HOME/.config/systemd/user"
  mkdir -p "$SERVICE_DIR"
  cat > "$SERVICE_DIR/ditchd.service" <<EOF
[Unit]
Description=Ditch dGPU local pairing and agent daemon
After=network-online.target

[Service]
ExecStart=$INSTALL_BIN/ditchd --listen 127.0.0.1:4190 --static-dir $INSTALL_UI
Restart=on-failure
RestartSec=3

[Install]
WantedBy=default.target
EOF
  systemctl --user daemon-reload >/dev/null 2>&1 || true
  systemctl --user enable ditchd.service >/dev/null 2>&1 || true
  systemctl --user restart ditchd.service >/dev/null 2>&1 || true
  echo "Configured systemd user service: ditchd.service"
elif [[ "$(uname -s)" == "Darwin" ]]; then
  PLIST_DIR="$HOME/Library/LaunchAgents"
  PLIST="$PLIST_DIR/com.ditchdgpu.ditchd.plist"
  mkdir -p "$PLIST_DIR"
  cat > "$PLIST" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>Label</key><string>com.ditchdgpu.ditchd</string>
  <key>ProgramArguments</key>
  <array>
    <string>$INSTALL_BIN/ditchd</string>
    <string>--listen</string><string>127.0.0.1:4190</string>
    <string>--static-dir</string><string>$INSTALL_UI</string>
  </array>
  <key>RunAtLoad</key><true/>
  <key>KeepAlive</key><true/>
</dict>
</plist>
EOF
  launchctl unload "$PLIST" >/dev/null 2>&1 || true
  launchctl load -w "$PLIST" >/dev/null 2>&1 || true
  echo "Configured LaunchAgent: $PLIST"
fi

echo
echo "Build completed successfully."
echo "Rust binaries: $ROOT/target/$CARGO_PROFILE/"
if [[ "$MODE" == "debug" ]]; then
  echo "Android APK:   $ROOT/app/build/outputs/apk/debug/app-debug.apk"
else
  echo "Android APK:   $ROOT/app/build/outputs/apk/release/app-release-unsigned.apk"
  echo "NOTE: Release APK is unsigned unless a signing configuration is supplied."
fi
