#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT_DIR"

NDK_HOME="${ANDROID_NDK_HOME:-${ANDROID_NDK_ROOT:-}}"
if [ -z "$NDK_HOME" ]; then
  echo "ERROR: Set ANDROID_NDK_HOME (e.g. \$HOME/Android/Sdk/ndk/28.2.13676358)"
  exit 1
fi

HOST_OS="$(uname -s | tr '[:upper:]' '[:lower:]')"
case "$HOST_OS" in
  linux*) HOST_TAG="linux-x86_64" ;;
  darwin*) HOST_TAG="darwin-x86_64" ;;
  *) echo "Use build_android.ps1 on Windows"; exit 1 ;;
esac

TOOLCHAIN="$NDK_HOME/toolchains/llvm/prebuilt/$HOST_TAG/bin"
API_LEVEL=24

rustup target add aarch64-linux-android armv7-linux-androideabi x86_64-linux-android

# Mandatory 16KB page alignment flag for Google Play Android 15+ (2025/2026 requirement)
export RUSTFLAGS="${RUSTFLAGS:-} -C link-arg=-Wl,-z,max-page-size=16384"

declare -A TARGETS=(
  ["aarch64-linux-android"]="arm64-v8a:$TOOLCHAIN/aarch64-linux-android${API_LEVEL}-clang"
  ["armv7-linux-androideabi"]="armeabi-v7a:$TOOLCHAIN/armv7a-linux-androideabi${API_LEVEL}-clang"
  ["x86_64-linux-android"]="x86_64:$TOOLCHAIN/x86_64-linux-android${API_LEVEL}-clang"
)

JNI_OUT="android/mobilecore-android/src/main/jniLibs"
rm -rf "$JNI_OUT"

for TARGET in "${!TARGETS[@]}"; do
  IFS=":" read -r ABI CLANG_BIN <<< "${TARGETS[$TARGET]}"
  VAR_SUFFIX="${TARGET//-/_}"
  LINKER_VAR="CARGO_TARGET_${VAR_SUFFIX^^}_LINKER"
  CC_VAR="CC_${VAR_SUFFIX}"
  export "$LINKER_VAR=$CLANG_BIN"
  export "$CC_VAR=$CLANG_BIN"
  echo "==> Building $TARGET ($ABI) with 16KB page-size alignment"
  cargo build -p mobile_core --release --target "$TARGET"
  mkdir -p "$JNI_OUT/$ABI"
  cp "target/$TARGET/release/libmobile_core.so" "$JNI_OUT/$ABI/libmobile_core.so"
done

echo "==> Generating Kotlin UniFFI bindings"
unset RUSTFLAGS
cargo build -p mobile_core
HOST_SO="target/debug/libmobile_core.so"
[ "$HOST_OS" = "darwin" ] && HOST_SO="target/debug/libmobile_core.dylib"
KOTLIN_OUT="android/mobilecore-android/src/main/kotlin"
cargo run -p uniffi_bindgen_cli -- generate --library "$HOST_SO" --language kotlin --out-dir "$KOTLIN_OUT"

ls -lh "$JNI_OUT"/*/libmobile_core.so
