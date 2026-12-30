# Verification report for v0.1.0

A Windows x64 GUI build was cross-compiled on Linux with Rust 1.90.0, LLVM-MinGW and the locked dependencies. The release executable was checked for non-system runtime DLL requirements. The test binary ran under Wine 12.0-rc2.

| Check | Result |
|---|---|
| Backup and restoration, UTF-8 BOM, CRLF and numeric spelling | Pass |
| Unrelated settings and unknown enums preserved | Pass |
| Malformed documents and duplicate candidate keys rejected | Pass |
| Independent edits preserved and same-field conflicts refused | Pass |
| Text quality levels and caps | Pass |
| Steam library parser, process names, process enumeration and file replacement | Pass |

Nine automated tests passed. A separate GUI check used a synthetic Steam directory and a placeholder executable in a disposable Wine prefix. The preview found four graphics changes. Apply and Restore recovered the original file byte for byte. An additional test applied and restored three simulated current-user preferences. Their real effects are Windows-version dependent.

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
