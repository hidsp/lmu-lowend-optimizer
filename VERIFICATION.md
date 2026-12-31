# Verification report for v0.2.1

A Windows x64 GUI build was cross-compiled on Linux with Rust 1.90.0, LLVM-MinGW and the locked dependencies. The release executable was checked for non-system runtime DLL requirements. The test binary ran under Wine 12.0-rc2.

| Check | Result |
|---|---|
| Backup and restoration, UTF-8 BOM, CRLF and numeric spelling | Pass |
| Unrelated settings and unknown enums preserved | Pass |
| Malformed documents and duplicate candidate keys rejected | Pass |
| Independent edits preserved and same-field conflicts refused | Pass |
| Text quality levels and caps | Pass |
| Steam library parser, process names, process enumeration and file replacement | Pass |

Twenty-four automated tests passed. New coverage checks the difference between unsupported and compliant values, the Performance round trip, legacy journals and enum ambiguity. A separate GUI check used a synthetic Steam directory and a placeholder executable in a disposable Wine prefix. The test fixture was already within the original caps. Performance offered seven changes, left an unlabelled numeric shadow setting untouched and recovered the original file byte for byte after Apply and Restore. These counts apply to the fixture only. Windows account preferences were left off for this GUI test.

## Restore regression

A regression test against 0.2.0 reproduced an incorrect conflict when the saved 0.01 garage detail target was written back as a single-precision value expanded to double precision. The updated build passes the same test and rejects other nearby numbers. In a separate GUI test under Wine, the published 0.2.0 executable made three changes to a synthetic file. After the simulated numeric conversion, 0.2.1 detected all three matching edits and restored the original bytes. The preview separately reported four compliant controls and two unverified numeric levels. No live game or personal files were used.

## Timing and automatic tuning

Synthetic tests cover conversion of QPC ticks, dominant swap chain selection, percentile and preset decisions, invalid samples, mixed PIDs, malformed CSV, the event filter layout and the event decoder with test presents and unrelated records. The Windows GUI imported a synthetic 60-second PresentMon-format file with 2,400 intervals at 25 ms. It displayed 40.0 FPS and p95/p99 of 25 ms, automatically selected Performance, applied seven changes and restored the original bytes. Starting the live test without LMU correctly refused measurement. This is a pipeline test, not a game benchmark.

The live ETW and UAC path still needs native Windows validation. The decoder accepts 64-bit DXGI v0 PresentStart and PresentMultiplaneOverlayStart events. It uses only an opaque swap chain identifier and flags from the payload. Refer to the [provider event layout](https://github.com/repnz/etw-providers-docs/blob/master/Manifests-Win10-18990/Microsoft-Windows-DXGI.xml), [ETW session documentation](https://learn.microsoft.com/en-us/windows/win32/etw/controlling-event-tracing-sessions) and [PresentMon CSV reference](https://github.com/GameTechDev/PresentMon/blob/main/PresentMon/README.md).

## Reproduce the cross-build

Put LLVM-MinGW with the x86_64-w64-mingw32 tool prefix on PATH. The build script links the static unwind runtime and embeds the manifest, dialog and icon. The release build also remapped local compiler paths.

```sh
rustup target add x86_64-pc-windows-gnullvm
cargo build --target x86_64-pc-windows-gnullvm --release --locked
CARGO_TARGET_X86_64_PC_WINDOWS_GNULLVM_RUNNER=wine cargo test --target x86_64-pc-windows-gnullvm --release --locked
```

## Measure locally

Compare like-for-like runs with the same car, grid, track, weather, camera and display settings. Warm the track, keep the same frame limit and record more than one run. Compare the 95th and 99th percentiles of frame time and the share of frames over 16.67 ms for a 60 Hz target. Check for missing traffic and wheel response before keeping the profile.

The fixture is not a real user configuration. The tests do not establish Windows performance gains, EAC approval or eligibility for any particular competition.
