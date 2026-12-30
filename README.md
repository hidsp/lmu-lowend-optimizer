# LMU Lowend Optimizer

A portable pre-race utility for **Le Mans Ultimate on Windows x64**. It finds the Steam installation, previews a conservative graphics profile and backs up the original settings before applying changes. Aimed at systems with limited CPU time, memory or GPU headroom.

**[Download the Windows executable](https://raw.githubusercontent.com/hidsp/lmu-lowend-optimizer/02110ec67dd279c2f404d449097a011fe03e68f7/LMU-Lowend-Optimizer.exe)** · [Release notes and checksums](https://github.com/hidsp/lmu-lowend-optimizer/releases/tag/v0.1.0) · [Verification](VERIFICATION.md)

> Experimental preview. The executable is unsigned. Tests used a synthetic installation under Wine. Actual Windows hardware, the current game build and anti-cheat compatibility still need validation. No FPS gain is promised.

## First run

1. Start LMU once through Steam to create its settings. Exit normally and wait for Steam sync to finish.
2. Run the downloaded EXE from a separate local folder. Keep your usual Windows account. No installation, admin elevation, Python or PowerShell is required.
3. Check the detected path, available memory and proposed changes. The optional Windows checkbox is off by default and affects the entire current account.
4. Choose **Review and apply**, read the exact values, then confirm. Keep LMU closed until the operation finishes.
5. Close the optimizer. Launch through Steam, check traffic visibility and mirrors in practice, and compare the same session twice. Use **Restore** after exiting if you prefer the original profile.

The optimizer refuses changes while it detects LMU, the protected launcher or Easy Anti-Cheat. Let them close normally. Do not disable protection. If Windows blocks the executable, keep your security controls in place.

## Scope of the profile

Only already present, recognized scalar fields in `UserData/player/Settings.JSON` are eligible. The parser accepts UTF-8 with or without a BOM. Exact rules live in [profile.rs](src/profile.rs).

| Control | Proposed change | Reason |
|---|---|---|
| Max Visible Vehicles or Visible Vehicles | Cap at 10 | Reduce traffic rendering work. Check awareness before racing |
| Extra Visible Vehicles | Cap at 15 | Limit additional cars in non-driving views |
| Garage Car Detail | Reduce to 0.01 if currently higher and at most 1 | Lower garage detail |
| Motion blur | Disable when represented as true or 1 | Avoid additional blur |
| Shadow quality, reflections, post and special effects | Recognized text levels above Low become Low | Reduce GPU work |
| Opponent and texture detail | High or Ultra text becomes Medium | Limit graphics memory demand |

The [official LMU performance guide](https://guide.lemansultimate.com/hc/en-gb/articles/15769559223439-Performance-Optimization-Guide) discusses visible vehicles, garage detail and graphics settings. Field names and representations can vary by build. Numeric quality enums without a known mapping are skipped. A skipped setting can be adjusted in the game menu. Resolution, wheel settings, force feedback, sound, replay settings and shader files are left untouched.

**Optional Windows settings.** Only existing 0/1 DWORD values are eligible under the current user. GameDVR HistoricalCaptureEnabled and AppCaptureEnabled are set to 0 and GameBar AutoGameModeEnabled to 1 where applicable. These preferences can affect recording in other games. Windows versions and policies may ignore them. No new registry keys, background processes, services or scheduled tasks are installed.

## Backup and recovery

Backups and the active transaction journal live in `%LOCALAPPDATA%\LmuLowendOptimizer`. Keep them private. They can contain the game configuration and your local installation path. The app does not upload data.

- The original file is saved byte for byte before the first change. A temporary file beside the settings file is used for Windows file replacement.
- Restore reverts only the fields changed by this profile. If the game has not rewritten the document, the original bytes are recovered. Changes to other fields survive a restore.
- If a touched field has changed independently, automatic restore stops. The backup and journal are retained for review. Previously recorded Windows values are restored when the transaction can proceed.
- Only one active profile is allowed. Restore before applying another. Keep the backup folder until you have checked the result.
- If the automatic path fails, close the game and compare the matching `before-*.json` backup with the current settings before any manual recovery. A full file replacement can erase newer settings.

Discovery checks local Steam libraries for app 2399420. Multiple installations, inaccessible directories, unsupported formats and conflicting settings can prevent changes. There is no process memory access, injection, automatic app termination, game priority change, disk cache modification or pagefile adjustment.

## Build and verification

In an x64 Visual Studio developer shell with Rust and Windows SDK resource tools installed, run the following.

```powershell
cargo build --locked --release --target x86_64-pc-windows-msvc
cargo test --locked --release --target x86_64-pc-windows-msvc
```

The published preview was cross-compiled using Rust 1.90 and LLVM-MinGW. See [verification](VERIFICATION.md) and [third-party notices](THIRD_PARTY.txt). Independent community project. No affiliation with the game developer, Steam or any anti-cheat vendor.
