# LMU Lowend Optimizer 0.2.1

[**Download EXE**](https://raw.githubusercontent.com/hidsp/lmu-lowend-optimizer/cfcd59c738b2d1e2d72231ed65420b0bbeed03b2/LMU-Lowend-Optimizer.exe) · [**Portable ZIP**](https://raw.githubusercontent.com/hidsp/lmu-lowend-optimizer/cfcd59c738b2d1e2d72231ed65420b0bbeed03b2/LMU-Lowend-Optimizer-v0.2.1-win64.zip) · [SHA-256 checksums](https://raw.githubusercontent.com/hidsp/lmu-lowend-optimizer/cfcd59c738b2d1e2d72231ed65420b0bbeed03b2/SHA256SUMS.txt)

[Source and usage](https://github.com/hidsp/lmu-lowend-optimizer/tree/v0.2.1) · [Verification report](https://github.com/hidsp/lmu-lowend-optimizer/blob/v0.2.1/VERIFICATION.md)

**Windows x64 · Restore and status fix**

- Fix a false Restore conflict after single-precision conversion of Garage Car Detail. Other conflicting edits remain protected.
- Separate active backup status from preview counts. Show how many saved graphics edits still match.
- Explain why unsupported numeric quality settings were skipped.

Close the previous utility and launch the new EXE. Keep your existing backup. With an active backup you can measure the current profile. Restore only if you want to undo it or start a new automatic tune.

**Benchmark and automatic graphics profiles**

- Open a warmed practice session through Steam. In the optimizer select **Benchmark → Start test**. Leave **Auto tune** checked, confirm and approve the timing helper. Return to LMU within a minute.
- Drive for **75 seconds** without switching applications. Exit the game normally. Leave the benchmark window open for the result. It can keep your settings, apply Race or apply Performance after protection closes.
- Select **Restore** with the game closed to undo. An existing backup allows measurement only. Performance can reduce visibility to eight cars and two headlights. Check in practice before racing.
- **Import CSV** accepts a 60-second PresentMon log with MsBetweenPresents. Manual profiles and CSV analysis work without elevation.

This build distinguishes compliant and unsupported settings. The automatic path changes only recognized graphics fields. A separate read-only Windows ETW helper measures DXGI submission intervals. FPS reported here is application submission rate. No screen capture, injection, frame generation or new driver.

Twenty-four tests passed under Wine using synthetic inputs. Live Windows ETW, hardware gains, LMU and anti-cheat compatibility remain unverified. Only measure where permitted. Never disable protection.

The executable is unsigned. Verify it with `Get-FileHash .\LMU-Lowend-Optimizer.exe -Algorithm SHA256` and the checksum file.
