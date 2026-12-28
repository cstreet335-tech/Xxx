# GameBoost

An ARM64 Android release APK with a Rust helper for rooted devices. Enter a
running game's Android package name, CPU indices, and normal scheduler nice
value; the helper applies affinity and nice settings to that package's current
threads. Apply again after the game restarts.

The app requires root (`su`) and does not work as a game-process booster on
unrooted devices. It changes neither firmware nor thermal/hardware safeguards,
does not use real-time scheduling, and cannot guarantee a particular FPS.

## Build

Install JDK 21, Rust with the `aarch64-linux-android` target, Android SDK
platform 35, build-tools 35.0.0, and NDK 27.2.12479018. Then run:

```sh
ANDROID_HOME="$HOME/Android/Sdk" \
ANDROID_SDK_ROOT="$HOME/Android/Sdk" \
./gradlew assembleRelease
```

The APK is written to `app/build/outputs/apk/release/app-release.apk`. It is
signed with Gradle's debug key for local installation/testing; use your own
release signing key before distributing it publicly. The build currently
targets `arm64-v8a`.

The Rust library APIs for affinity and nice-value changes are also available
from `src/lib.rs`.
