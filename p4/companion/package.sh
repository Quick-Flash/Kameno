#!/usr/bin/env bash
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

# Build the companion APK: the Rust cdylib plus zgui's prebuilt Java classes
# (zgui's examples/android/package.sh, for this app). No Gradle or Java code.
#   p4/companion/package.sh [debug|release]
# Needs ANDROID_HOME (Platform 35, Build-Tools 35.0.0, NDK 28.2) and a JDK
# (keytool, for the debug signing key); defaults to ~/Android/Sdk and
# ~/.local/jdk. Install: adb install -r <printed apk>.
set -euo pipefail
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
cd "$here"
profile="${1:-debug}"
case "$profile" in debug|release) ;; *) echo 'Usage: package.sh [debug|release]' >&2; exit 2 ;; esac
export ANDROID_HOME="${ANDROID_HOME:-$HOME/Android/Sdk}"
export ANDROID_NDK_HOME="${ANDROID_NDK_HOME:-$(ls -d "$ANDROID_HOME"/ndk/* | sort -V | tail -1)}"
if ! command -v keytool >/dev/null; then
    jdk="$(ls -d "$HOME"/.local/jdk/jdk-* 2>/dev/null | sort -V | tail -1)"
    [ -n "$jdk" ] && export PATH="$jdk/bin:$PATH"
fi
zgui="$(cd "$here/../../../zgui" && pwd)"
android_jar="$ANDROID_HOME/platforms/android-35/android.jar"
build_tools="$ANDROID_HOME/build-tools/35.0.0"
llvm="$ANDROID_NDK_HOME/toolchains/llvm/prebuilt/linux-x86_64/bin"
export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER="$llvm/aarch64-linux-android29-clang"
export CC_aarch64_linux_android="$CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER"
export AR_aarch64_linux_android="$llvm/llvm-ar"
# x86_64 too, for the Android emulator.
export CARGO_TARGET_X86_64_LINUX_ANDROID_LINKER="$llvm/x86_64-linux-android29-clang"
export CC_x86_64_linux_android="$CARGO_TARGET_X86_64_LINUX_ANDROID_LINKER"
export AR_x86_64_linux_android="$llvm/llvm-ar"
args=() package=(--debug-mode)
if [[ "$profile" == release ]]; then args+=(--release) package=(); fi
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
cp "$zgui/crates/zgui-platform-winit/android/zgui.dex" "$work/classes.dex"
for pair in aarch64-linux-android:arm64-v8a x86_64-linux-android:x86_64; do
    target="${pair%%:*}" abi="${pair##*:}"
    cargo build --lib --target "$target" "${args[@]}"
    mkdir -p "$work/lib/$abi"
    cp "target/$target/$profile/libkameno_companion.so" "$work/lib/$abi/"
    "$llvm/llvm-strip" "$work/lib/$abi/libkameno_companion.so"
done
# Android installs only a newer build over the app.
build="${KAMENO_BUILD:-$(git rev-list --count HEAD)}"
"$build_tools/aapt" package -f "${package[@]}" --version-code "$build" --version-name "$build" -M android/AndroidManifest.xml -S android/res -I "$android_jar" -F "$work/app.apk"
# Uncompressed, 16 KiB-aligned native library for devices with 16 KiB pages.
python3 - "$work" <<'PY'
import pathlib, sys, zipfile
root = pathlib.Path(sys.argv[1])
with zipfile.ZipFile(root / 'app.apk', 'a') as apk:
    apk.write(root / 'classes.dex', 'classes.dex', compress_type=zipfile.ZIP_DEFLATED)
    for lib in sorted((root / 'lib').rglob('*.so')):
        apk.write(lib, str(lib.relative_to(root)), compress_type=zipfile.ZIP_STORED)
PY
mkdir -p "target/$profile/apk"
output="target/$profile/apk/kameno-companion.apk"
"$build_tools/zipalign" -f -P 16 4 "$work/app.apk" "$output"
keystore="${KAMENO_ANDROID_KEYSTORE:-$HOME/.config/kameno/android-debug.keystore}"
password="${KAMENO_ANDROID_KEYSTORE_PASSWORD:-android}"
if [[ ! -f "$keystore" ]]; then
    mkdir -p "$(dirname "$keystore")"
    keytool -genkeypair -keystore "$keystore" -storepass "$password" -keypass "$password" -alias androiddebugkey \
        -keyalg RSA -keysize 2048 -validity 10000 -dname 'CN=Android Debug,O=Android,C=US'
fi
# Local debug certificate only.
export KAMENO_ANDROID_KEYSTORE_PASSWORD="$password"
"$build_tools/apksigner" sign --ks "$keystore" --ks-pass env:KAMENO_ANDROID_KEYSTORE_PASSWORD "$output"
"$build_tools/apksigner" verify "$output"
echo "$here/$output"
