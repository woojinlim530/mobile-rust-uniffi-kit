# MobileRust UniFFI Kit — Native iOS (Swift) + Android (Kotlin) Shared Rust Core

![MobileRust CI](https://github.com/woojinlim530/mobile-rust-uniffi-kit/actions/workflows/ci.yml/badge.svg)

A production-ready boilerplate for porting core mobile business logic, cryptography, offline sync, and fuzzy search into **one shared Rust core (`crates/mobile_core`)** consumed natively by **iOS SwiftUI (`async/await`)** and **Android Jetpack Compose (`suspend fun` Coroutines)** via **UniFFI 0.28**.

> **Interactive Architecture & FFI Explorer:** [**MobileRust Porting & Readiness Simulator**](https://woojinlim530.github.io/solo-founder-toolkit/mobile-rust-kit/)

---

## Why Engineers Use This Instead of Raw UniFFI Docs

| Trap When Porting Mobile Apps to Rust | How This Boilerplate Solves It |
|---|---|
| OpenSSL C cross-compile failures on iOS / Android NDK | **Pure-Rust crypto** (`chacha20poly1305`, `hkdf`, `hmac`, `sha2`, `getrandom`) |
| Google Play **16KB ELF page-size** rejection on Android 15+ | Automatic `-C link-arg=-Wl,-z,max-page-size=16384` in NDK build scripts & CI |
| R8 / ProGuard stripping JNA & UniFFI classes in release AABs | Pre-wired `consumer-rules.pro` keeping `com.sun.jna.**` and `uniffi.**` |
| Main-thread UI freezes or Tokio executor panics | `#[uniffi::export(async_runtime = "tokio")]` async FFI bridged cleanly to Swift & Kotlin |
| Blind debugging inside native Rust C-ABI calls | `LogSink` UniFFI `CallbackInterface` routing Rust logs directly into iOS `OSLog` and Android `Logcat` |
| `xcodebuild -create-xcframework` header modulemap errors | Automated `scripts/build_ios.sh` + GitHub Actions `macos-latest` XCFramework CI |

---

## Architecture

```
crates/mobile_core/          # Shared Rust core (cdylib + staticlib + lib)
  ├── crypto_vault.rs        # AEAD ChaCha20-Poly1305, HKDF-SHA256, HMAC-SHA256
  ├── sync_engine.rs         # Deterministic offline-first delta merge & conflict policies
  ├── search_index.rs        # In-memory tokenized fuzzy prefix search + capacity eviction
  ├── logging.rs             # Cross-FFI LogSink CallbackInterface (OSLog / Logcat)
  ├── error.rs               # Typed MobileCoreError -> Swift throws & Kotlin Exception
  └── lib.rs                 # UniFFI 0.28 scaffolding + Tokio async batch pipeline
crates/uniffi_bindgen_cli/   # Embedded uniffi-bindgen binary (no external CLI install)
ios/                         # Swift Package + MobileCoreViewModel + SwiftUI Demo
android/mobilecore-android/  # Gradle Kotlin DSL module + Coroutines Bridge + Compose Screen + R8 rules
scripts/
  ├── build_android.{sh,ps1} # NDK cross-compiler (arm64-v8a, armeabi-v7a, x86_64) w/ 16KB flags
  ├── build_ios.sh           # XCFramework builder (device + arm64/x86_64 simulator)
  └── init-mobile-crate.mjs  # Rename crate, iOS SwiftPM, & Android Gradle namespace cleanly
```

---

## Quick Verification (Run Locally in Seconds)

```bash
# 1. Run Rust unit + Tokio async integration tests
cargo test --workspace

# 2. Generate fresh Swift & Kotlin UniFFI bindings (unstripped debug host library keeps UniFFI metadata intact)
cargo build -p mobile_core
cargo run -p uniffi_bindgen_cli -- generate --library target/debug/libmobile_core.so --language swift --out-dir generated/swift
cargo run -p uniffi_bindgen_cli -- generate --library target/debug/libmobile_core.so --language kotlin --out-dir generated/kotlin

# 3. Cross-compile 16KB-aligned Android .so binaries (requires Android NDK)
./scripts/build_android.sh        # Linux/macOS
# or: .\scripts\build_android.ps1 # Windows

# 4. Build iOS XCFramework (macOS + Xcode)
./scripts/build_ios.sh
```

---

## Open-Core (MIT) vs Pro Studio Pack (`$15.20` w/ `PH20`)

- **Open-Core MIT Repo (Free):** Full Rust shared core (`crypto_vault`, `sync_engine`, `search_index`), SwiftPM & Android Gradle wrappers, build scripts, and dual-platform CI workflow (`ubuntu-latest` + `macos-latest`).
- **Pro Bundle (`$19`, `$15.20` w/ code `PH20`):** [**Get MobileRust UniFFI Pro**](https://sellerprohq.gumroad.com/l/mobile-rust-uniffi-kit/PH20) — adds the turnkey **bundled SQLite WAL + FTS5 cross-compile module**, **Production Mobile Porting Playbook** (16KB Play Store verification, R8 release hardening, App Store `PrivacyInfo.xcprivacy` + dSYM size cutting, FFI chatter patterns), and **Zero-Dep Crate Scaffolder + Prebuilt Starter Templates** packaged offline.
