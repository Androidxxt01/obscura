# Obscura for Android

Native Android port of the [Obscura](https://github.com/h4ckf0r0day/obscura) headless browser engine (Rust + V8) via JNI and Kotlin.

## Structure

- `crates/obscura-android/` — Rust `cdylib` (`libobscura_android.so`) exposing thread-safe JNI bindings with a dedicated Tokio + `LocalSet` runtime thread per browser instance.
- `android/obscura-sdk/` — Android library module (`ObscuraBrowser`, `ObscuraPage`, `ObscuraConfig`, `ObscuraNative`).
- `android/app/` — Sample Material 3 Android app demonstrating navigation, JS evaluation, and HTML inspection on-device.
- `scripts/build-android.sh` — Cross-compilation script targeting `aarch64-linux-android` (`arm64-v8a`).

## Building

1. Install Android NDK (r29+) and Rust target:
   ```bash
   rustup target add aarch64-linux-android
   ```
2. Build the native Rust + V8 library (`V8_FROM_SOURCE=1` is required because `rusty_v8` does not publish prebuilt `aarch64-linux-android` archives):
   ```bash
   EXTRA_GN_ARGS="use_glib=false v8_enable_temporal_support=false" ./scripts/build-android.sh
   ```
3. Build the Android SDK & demo APK:
   ```bash
   cd android && gradle assembleDebug
   ```
