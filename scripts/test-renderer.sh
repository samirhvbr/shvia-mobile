#!/usr/bin/env bash
# Runs on an isolated Linux CI runner. Only install the offline debug fixture.
set -euo pipefail

: "${RUNNER_TEMP:?This check needs a disposable runner}"
[[ "$RUNNER_ENVIRONMENT" == github-hosted ]]
export PATH="$ANDROID_HOME/cmdline-tools/latest/bin:$ANDROID_HOME/platform-tools:$ANDROID_HOME/emulator:$ANDROID_HOME/build-tools/$BUILD_TOOLS:$PATH"
export ANDROID_AVD_HOME="$RUNNER_TEMP/renderer-avd"
export ANDROID_SERIAL=emulator-5554
mkdir -p "$ANDROID_AVD_HOME"
image='system-images;android-35;google_apis;x86_64'

cd src-tauri/gen/android
./gradlew -PofflineRendererTest=true :app:assembleUniversalDebug :app:assembleUniversalDebugAndroidTest \
  -x :app:rustBuildUniversalDebug -x :app:rustBuildX86_64Debug --no-daemon
apk=app/build/outputs/apk/universal/debug/app-universal-debug.apk
test_apk=app/build/outputs/apk/androidTest/universal/debug/app-universal-debug-androidTest.apk
aapt2 dump badging "$apk" > "$RUNNER_TEMP/app.txt"
grep "^package: name='cloud.blue3.shvia.dev'" "$RUNNER_TEMP/app.txt"
grep "^native-code: 'x86_64'" "$RUNNER_TEMP/app.txt"
if grep -Fq "android.permission.INTERNET" "$RUNNER_TEMP/app.txt"; then
  echo "::error::Refusing to run an Android test with Internet access"
  exit 1
fi
test -f "$test_apk"

sdkmanager "emulator" "$image"
if [[ ! -w /dev/kvm ]]; then
  sudo chgrp "$(id -gn)" /dev/kvm
  sudo chmod g+rw /dev/kvm
fi
emulator -accel-check
adb start-server
echo no | avdmanager create avd -n renderer -k "$image"
emulator -avd renderer -port 5554 -accel on -no-window -no-audio -no-snapshot \
  -no-boot-anim -gpu swiftshader -memory 3072 -cores 2 > "$RUNNER_TEMP/emulator.log" 2>&1 &
pid=$!
trap 'kill "$pid" 2>/dev/null || true' EXIT
for ((i=0; i<120; i++)); do
  if ! kill -0 "$pid" 2>/dev/null; then
    tail -50 "$RUNNER_TEMP/emulator.log"
    exit 1
  fi
  if [[ $(adb shell getprop sys.boot_completed 2>/dev/null | tr -d '\r') == 1 ]]; then break; fi
  sleep 2
done
[[ $(adb shell getprop sys.boot_completed | tr -d '\r') == 1 ]]
adb shell input keyevent 82
adb shell dumpsys webviewupdate | grep 'Current WebView package'
adb install -t "$apk"
adb install -t "$test_apk"
adb logcat -c
adb shell am instrument -w -e waitForActivitiesToComplete false -e class cloud.blue3.shvia.RendererExitTest \
  cloud.blue3.shvia.dev.test/androidx.test.runner.AndroidJUnitRunner | tee "$RUNNER_TEMP/renderer.txt"
adb logcat -d -s ShviaRendererTest:I | tee "$RUNNER_TEMP/pages.txt"
if ! grep -Fq 'OK (1 test)' "$RUNNER_TEMP/renderer.txt"; then
  adb logcat -d -s AndroidRuntime:E chromium:E RustPanic:E TestRunner:I | tail -100
  exit 1
fi
# A skipped test or a network-enabled fixture must not satisfy the offline check.
test "$(grep -Fc 'Local ShvIA document loaded' "$RUNNER_TEMP/pages.txt")" -eq 2
grep -Fq 'Replacement WebView ready' "$RUNNER_TEMP/pages.txt"
