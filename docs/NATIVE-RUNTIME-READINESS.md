# Native runtime readiness

## Purpose

Run the opt-in, read-only preflight before attempting React Native iOS or
Compose Android runtime evidence:

```bash
bash scripts/preflight-native-runtime.sh --target all --format text
bash scripts/preflight-native-runtime.sh --target ios --format json
```

It exits:

- `0` when every selected prerequisite is ready.
- `1` when one or more prerequisite checks fail.
- `2` for invalid arguments.

The JSON result is the closed
`jacques-native-runtime-readiness/v1` shape. It emits only check IDs and
`pass`/`fail` status; it deliberately omits absolute paths, device names or
identifiers, versions, environment values, and child-command output.

This is availability evidence only. It does not install software, select an
Xcode directory, create or boot a simulator/emulator, invoke CocoaPods, run
Gradle or Expo, start Metro, build, install, launch, connect to a device, or
prove accessibility, interaction, or conformance.

## iOS / React Native

The preflight requires:

1. A Darwin host with a full selected Xcode installation, not Command Line
   Tools.
2. The iPhoneSimulator SDK and at least one available iPhone simulator.
3. CocoaPods, Node, and npm.
4. The locked Expo fixture's declared dependencies, iOS scripts, and bundle
   identifier.

To make this target ready, install and select full Xcode, install an iOS
simulator runtime in Xcode, make CocoaPods available, then re-run the
preflight. Those are user/environment actions; this repository does not
perform them.

## Android / Compose

The preflight requires:

1. A checked-in executable Gradle 8.9 wrapper for `fixtures/compose`, including
   its wrapper JAR and properties. This is intentionally a current repository
   blocker.
2. JDK 17.
3. An explicit `ANDROID_SDK_ROOT` with API 35, Build Tools 34.0.0, command-line
   tools, platform tools, an emulator, one available AVD, and the
   host-appropriate Android 35 Google APIs system image.
4. The fixture's pinned AGP 8.7.3, Kotlin/Compose compiler 2.1.21,
   compile/target SDK 35, and enabled Compose build feature.

AGP 8.7 documents Gradle 8.9, JDK 17, Build Tools 34.0.0, and API 35 as its
compatibility baseline. See the [official AGP 8.7 release
notes](https://developer.android.com/build/releases/agp-8-7-0-release-notes).

Making Android ready requires an explicit reviewed Gradle-wrapper slice plus
the user-managed JDK, SDK, system image, and AVD installation. The preflight
will not create or change any of them.

## Next runtime evidence

Passing this preflight authorizes no build by itself. The next reviewed slices
must separately add:

- fresh-copy native compilation;
- simulator/emulator launch and cleanup;
- deterministic state/interaction evidence;
- native accessibility assertions; and
- explicit scope and conformance limits.
