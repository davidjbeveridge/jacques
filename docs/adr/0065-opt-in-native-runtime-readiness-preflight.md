# ADR 0065: opt-in native runtime readiness preflight

## Status

Accepted for prerequisite diagnosis only.

## Decision

`scripts/preflight-native-runtime.sh` provides a closed
`jacques-native-runtime-readiness/v1` text or JSON report for selected iOS, Android,
or both targets. It exits successfully only when every selected prerequisite
passes, fails closed when one is unavailable or malformed, and rejects invalid
arguments.

The iOS route reads only the host class, active developer-tool selection,
Xcode/Simulator availability, an available iPhone simulator, CocoaPods,
Node/npm, and the locked Expo fixture's declared inputs. The Android route
reads only the checked-in Compose Gradle-wrapper prerequisite, JDK 17, explicit
Android SDK paths and tools, an available AVD and matching system image, and
the fixture's pinned Android/Compose values.

The report contains only fixed check IDs and `pass`/`fail` statuses. It does
not expose paths, device identifiers or names, tool versions, environment
values, raw subprocess output, or discovered configuration.

The script must never install software, change the active Xcode directory,
invoke Expo/CocoaPods/Gradle builds, create an AVD, boot a simulator/emulator,
use adb, launch an application, connect to a device, kill a process, access the
network, or mutate the workspace. The standard foundation gate validates only
its argument and output contract; it does not require a ready native runtime.

## Consequences

The preflight makes the remaining native-runtime blockers concrete and
repeatable without confusing environment readiness with build, runtime,
accessibility, or conformance evidence. A passing report is necessary before a
future native runtime slice, but it grants no authority and proves no
application behavior.
