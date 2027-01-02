# Android release signing

This page covers how to create and use the permanent release key for Amalgam on
Android. A debug-signed APK is fine for testing on one phone, but every update
of the installed app (and every Play Store upload) needs the same release key.
If the key is lost, you cannot update the app; you would have to publish a new
package name.

## What the build does now

- `voxygen/android/app/build.gradle` reads the release key from
  `voxygen/android/keystore.properties`.
- Environment variables can be used instead:
  `AMALGAM_KEYSTORE_FILE`, `AMALGAM_KEYSTORE_PASSWORD`, `AMALGAM_KEY_ALIAS`,
  `AMALGAM_KEY_PASSWORD`.
- `assembleRelease` (and any other task with `release` in its name) fails at
  once when no release key is configured, when the keystore file is missing, or
  when the key is the Android debug key (`~/.android/debug.keystore` or alias
  `androiddebugkey`). It never signs a release build with the debug key.
- `keystore.properties`, `keystore/`, `*.jks` and `*.keystore` are ignored by
  `voxygen/android/.gitignore`. Never commit them.

## Create the key (once)

On the build PC, from the repository root:

```bash
export JAVA_HOME='/c/Program Files/Android/Android Studio/jbr'
python scripts/android/create_release_keystore.py
```

The script:

- runs `keytool` to create a 4096-bit RSA key valid for 10000 days,
- writes `voxygen/android/keystore/amalgam-release.jks`,
- writes `voxygen/android/keystore.properties` with the store path, alias and
  passwords,
- prints a generated password once. Save it in a password manager.

You can choose paths, alias and passwords:

```bash
python scripts/android/create_release_keystore.py \
  --store voxygen/android/keystore/amalgam-release.jks \
  --props voxygen/android/keystore.properties \
  --alias amalgam-release \
  --storepass 'use-a-strong-password' \
  --keypass 'use-a-strong-password'
```

Keep a backup of the `.jks` file and the passwords somewhere safe. Both are
required to sign future updates.

## Build a signed release APK

```bash
export ANDROID_HOME='/c/Users/David/AppData/Local/Android/Sdk'
export ANDROID_NDK_HOME="$ANDROID_HOME/ndk/29.0.14206865"
export JAVA_HOME='/c/Program Files/Android/Android Studio/jbr'
GRADLE='/c/Users/David/.gradle/wrapper/dists/gradle-9.8.0-bin/3m7h6ceboy5k31n8kzwzuxssm/gradle-9.8.0/bin/gradle.bat'

cargo ndk -t arm64-v8a -P 26 -o voxygen/android/app/src/main/jniLibs \
  build --profile android-release -p amalgam-android

"$GRADLE" --no-daemon -p voxygen/android assembleRelease
```

The output is `voxygen/android/app/build/outputs/apk/release/app-release.apk`.
Check the signer with:

```bash
"$ANDROID_HOME/build-tools/36.0.0/apksigner.bat" verify --print-certs \
  voxygen/android/app/build/outputs/apk/release/app-release.apk
```

The certificate owner should be `CN=Amalgam, ...` and must not be
`CN=Android Debug`.

## Before each release

1. Raise `versionCode` (and `versionName` if needed) in
   `voxygen/android/app/build.gradle`. Android refuses to install an update
   with the same `versionCode`.
2. Build with the same keystore as the previous release.
3. Keep the keystore and `keystore.properties` out of git and out of shared
   build logs.
