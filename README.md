# LMU Lowend Optimizer

A portable benchmark and graphics tuner for **Le Mans Ultimate on Windows x64**. It finds the Steam installation, previews two graphics profiles and backs up the original settings before applying changes. Aimed at systems with limited CPU time, memory or GPU headroom.

**[Download the Windows executable](https://raw.githubusercontent.com/hidsp/lmu-lowend-optimizer/cfcd59c738b2d1e2d72231ed65420b0bbeed03b2/LMU-Lowend-Optimizer.exe)** · [Release notes and checksums](https://github.com/hidsp/lmu-lowend-optimizer/releases/tag/v0.2.1) · [Verification](VERIFICATION.md)

> Experimental preview. The executable is unsigned. Tests used a synthetic installation under Wine. Actual Windows hardware, the current game build and anti-cheat compatibility still need validation. No FPS gain is promised.

## Upgrading from 0.2.0

Close the old utility and start the new EXE. Keep the existing backup folder. **Backup active** shows the recorded profile and how many previously changed graphics fields still match their targets. The Windows count only reflects saved entries. **Preview** describes the selected profile and any remaining changes. It may show zero while earlier edits are still active. Leave the backup in place to benchmark the current settings. Use Restore with LMU closed if you want to undo the earlier changes and enable a new automatic tune.

The garage detail target 0.01 can be stored in a longer single-precision representation. Restore now handles this exact conversion while protecting other edits. A skipped numeric level means the file did not supply a usable mapping for that control.

## Automatic tuning for a 60 Hz display

1. Open a practice session through Steam. Let the track load and warm up. Use the same grid, weather, camera and route for repeat runs. Only measure where permitted.
2. Open **Benchmark** and leave **Auto tune** checked. Press **Start test**. Confirm and approve the timing helper in the Windows UAC prompt. Switch back to LMU within 60 seconds.
3. Drive continuously for **75 seconds**. The first eight seconds after focus are excluded, then the app samples for 60 seconds. Changing focus during the sample cancels it. Do not pause or open a menu.
4. Exit LMU normally. Keep the benchmark window open. The optimizer waits for the game and protection to close, then waits another five seconds. It rereads the settings, saves a backup and applies the selected graphics changes. The report includes the result and changes. Close the dialog to cancel a pending tune.
5. Check traffic and headlights in practice. For a second run with the new profile, use the same test. An active backup enables measurement only. Restore before applying another profile.

**What gets measured.** The helper subscribes to Microsoft-Windows-DXGI using a temporary Windows ETW session filtered to the foreground LMU PID and Present start events. It uses QPC timestamps and the busiest swap chain, excluding DXGI test calls. The average is the number of intervals divided by elapsed time. The 95th and 99th percentiles use nearest ranks. These measure application submissions. Frames can be dropped, queued or displayed later. The numbers cannot determine wheel latency, displayed FPS or the exact CPU/GPU bottleneck. A menu, frame cap, or unrepresentative session can distort the recommendation.

| First matching condition | Action |
|---|---|
| Under 50 FPS average or p95 at least 25 ms | Performance |
| Under 59 FPS average or p95 over 18 ms | Race |
| Otherwise | Keep current settings. A high p99 alone suggests a repeat test |

These thresholds are heuristics around the 16.67 ms target. The helper returns average FPS in 0.5 FPS steps and percentiles in 0.25 ms steps. An invalid sample, ambiguous swap chains, lost trace events or missing settings prevent automatic changes. The helper accepts no configuration paths. Only the normal user process can apply this profile. Benchmark mode never changes Windows preferences.

**Import CSV** works without elevation. Pick a trusted 60-second PresentMon CSV with Application, ProcessID, SwapChainAddress and MsBetweenPresents. Use an English header, comma separators, decimal points and one LMU process. Generic CSV quoting with embedded commas is unsupported. Only a continuous interval of 55 to 125 seconds with at least 500 valid intervals, no pause over 500 ms and a dominant swap chain is accepted. Logs are read locally. Do not share full logs or backups publicly.

**Security and scope.** The executable is unsigned. Live measurement starts a second copy of this executable with the fixed timing-only argument and requests elevation to control ETW. This is an optional diagnostic with unverified anti-cheat compatibility. Keep all security features enabled. No capture, DLL injection, process modification, game hooks, new driver, external tool download or permanent service is involved. Closing the dialog cancels auto tune. A running helper stops by itself after its bounded test or focus loss. If permission is denied, use manual review or a permitted CSV.

## Manual profile without a live test

1. Start LMU once through Steam to create its settings. Exit normally and wait for Steam sync to finish.
2. Run the downloaded EXE from a separate local folder. Keep your usual Windows account. Manual review does not require elevation, Python or PowerShell.
3. Read the counts and scroll through the report. Leave **Performance** off for Race. Enable it for the more aggressive practice profile. The optional Windows checkbox is off by default and affects the entire current account.
4. Choose **Review and apply**, read the exact values, then confirm. Keep LMU closed until the operation finishes.
5. Close the optimizer. Launch through Steam, check traffic visibility and mirrors in practice, and compare the same session twice. Use **Restore** after exiting if you prefer the original profile.

The optimizer refuses changes while it detects LMU, the protected launcher or Easy Anti-Cheat. Let them close normally. Do not disable protection. If Windows blocks the executable, keep your security controls in place.

## Scope of the profile

Only already present, recognized scalar fields in `UserData/player/Settings.JSON` are eligible. The parser accepts UTF-8 with or without a BOM. Exact rules live in [profile.rs](src/profile.rs).

### What the report means

**Proposed** lists exact substitutions. **Already within limits** means the recognized values meet the selected caps. **Skipped** lists candidate fields with unsupported formats. Zero changes does not prove that the entire game is optimized. Unlisted controls are outside the profile. Only the separate benchmark measures presentation timing.

| Existing graphics control | Race | Performance |
|---|---|---|
| Max Visible Vehicles or Visible Vehicles | Cap 10 | Cap 8 |
| Extra Visible Vehicles (non-driving views) | Cap 15 | Cap 5 |
| Garage Car Detail | Cap 0.01 | Cap 0.01 |
| Motion blur | Off | Off |
| Shadow quality, reflections, post and special effects with supported labels | Low | Low |
| Opponent and texture detail with supported labels | Medium | Low |
| Max Headlights | Unchanged | Cap 2 |
| Special FX, Soft Particles | Unchanged | Cap 1, 0 respectively |
| Pitcrew Detail Level, Wind and Crowd Motion | Unchanged | Cap 1, disable motion |
| Supported circuit, track, shadow detail and plural reflection names | Unchanged | Low |

**Performance trades visibility for reduced work.** Test starts, mirrors and headlights in practice before racing. Prefer Race if traffic pops in or night visibility suffers. No preset increases a recognized lower setting. Extra vehicles and garage changes may have little impact when driving. Use the same grid, weather and camera when comparing frame times.

The [official LMU performance guide](https://guide.lemansultimate.com/hc/en-gb/articles/15769559223439-Performance-Optimization-Guide) discusses visible vehicles, garage detail and graphics settings. The guide recommends 10 to 15 visible cars. The more aggressive limits are experimental and draw on [community reports about graphics keys](https://community.lemansultimate.com/index.php?threads/fps-optimization-tips-for-being-able-to-play-on-any-computer.434/). They are not official presets. Field names and representations can vary by build.

The app reads the root and the exact sections `Graphic Options`, `Graphics Options`, `Graphics` and `Video Options`. General numeric quality levels require an unambiguous sibling description such as `Shadows#` containing both the current and target labels, for example `1=Low 2=Medium 3=High`. Only explicitly supported keys such as Special FX and Soft Particles have direct numeric caps. Unknown formats are skipped. A skipped setting can be adjusted in the game menu. Resolution, wheel settings, force feedback, sound, replay settings and shader files are left untouched.

**Optional Windows settings.** Only existing 0/1 DWORD values are eligible under the current user. GameDVR HistoricalCaptureEnabled and AppCaptureEnabled are set to 0 and GameBar AutoGameModeEnabled to 1 where applicable. These preferences can affect recording in other games. Windows versions and policies may ignore them. No new registry keys, background processes, services or scheduled tasks are installed.

## Backup and recovery

Backups and the active transaction journal live in `%LOCALAPPDATA%\LmuLowendOptimizer`. Keep them private. They can contain the game configuration and your local installation path. The app does not upload data.

- The original file is saved byte for byte before the first change. A temporary file beside the settings file is used for Windows file replacement.
- Restore reverts only the fields changed by this profile. If the game has not rewritten the document, the original bytes are recovered. Changes to other fields survive a restore.
- If a touched field has changed independently, automatic restore stops. The backup and journal are retained for review. Previously recorded Windows values are restored when the transaction can proceed.
- Only one active profile is allowed. Version 0.2 can restore the original 0.1 journal using its previous rules. Use the new executable for restoring new profiles. Restore before applying another. Keep the backup folder until you have checked the result.
- If the automatic path fails, close the game and compare the matching `before-*.json` backup with the current settings before any manual recovery. A full file replacement can erase newer settings.

Discovery checks local Steam libraries for app 2399420. Multiple installations, inaccessible directories, unsupported formats and conflicting settings can prevent changes. There is no process memory access, injection, automatic app termination, game priority change, disk cache modification or pagefile adjustment.

## Build and verification

In an x64 Visual Studio developer shell with Rust and Windows SDK resource tools installed, run the following.

```powershell
cargo build --locked --release --target x86_64-pc-windows-msvc
cargo test --locked --release --target x86_64-pc-windows-msvc
```

The published preview was cross-compiled using Rust 1.90 and LLVM-MinGW. See [verification](VERIFICATION.md) and [third-party notices](THIRD_PARTY.txt). Independent community project. No affiliation with the game developer, Steam or any anti-cheat vendor.
