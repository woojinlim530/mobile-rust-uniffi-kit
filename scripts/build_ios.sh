#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT_DIR"

echo "==> Installing Apple Rust targets"
rustup target add aarch64-apple-ios aarch64-apple-ios-sim x86_64-apple-ios

echo "==> Building release static libraries for iOS device & simulator"
cargo build -p mobile_core --release --target aarch64-apple-ios
cargo build -p mobile_core --release --target aarch64-apple-ios-sim
cargo build -p mobile_core --release --target x86_64-apple-ios

echo "==> Building host dylib for UniFFI Swift bindgen"
cargo build -p mobile_core --release
HOST_LIB="target/release/libmobile_core.dylib"

rm -rf ios/Generated ios/Frameworks/MobileCoreFFI.xcframework
mkdir -p ios/Generated ios/Frameworks target/ios-sim-universal/release

cargo run -p uniffi_bindgen_cli -- generate \
  --library "$HOST_LIB" \
  --language swift \
  --out-dir ios/Generated

# UniFFI expects headers under a subdirectory with module.modulemap for xcframework
mkdir -p ios/Generated/headers
cp ios/Generated/*FFI.h ios/Generated/headers/
cp ios/Generated/*FFI.modulemap ios/Generated/headers/module.modulemap
cp ios/Generated/*.swift ios/Sources/MobileCoreKit/

lipo -create \
  target/aarch64-apple-ios-sim/release/libmobile_core.a \
  target/x86_64-apple-ios/release/libmobile_core.a \
  -output target/ios-sim-universal/release/libmobile_core.a

xcodebuild -create-xcframework \
  -library target/aarch64-apple-ios/release/libmobile_core.a \
  -headers ios/Generated/headers \
  -library target/ios-sim-universal/release/libmobile_core.a \
  -headers ios/Generated/headers \
  -output ios/Frameworks/MobileCoreFFI.xcframework

echo "==> Done: ios/Frameworks/MobileCoreFFI.xcframework"
