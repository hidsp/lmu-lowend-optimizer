#![cfg_attr(all(windows, not(test)), windows_subsystem = "windows")]
#[cfg(windows)]
mod bench_ui;
mod benchmark;
mod profile;
#[cfg(windows)]
mod system;
#[cfg(windows)]
mod trace;
#[cfg(windows)]
mod app {
    use crate::system::*;
    use windows::{
        core::{w, HSTRING, PCWSTR},
        Win32::{
            Foundation::*,
            System::{LibraryLoader::GetModuleHandleW, Threading::CreateMutexW},
            UI::{Controls::*, WindowsAndMessaging::*},
        },
    };
    unsafe fn msg(h: HWND, s: &str, style: MESSAGEBOX_STYLE) -> bool {
        MessageBoxW(h, &HSTRING::from(s), w!("LMU Lowend Optimizer"), style) == IDYES
    }
    unsafe fn mode(h: HWND) -> crate::profile::Mode {
        if IsDlgButtonChecked(h, 1006) == 1 {
            crate::profile::Mode::Performance
        } else {
            crate::profile::Mode::Race
        }
    }
    unsafe fn refresh(h: HWND) {
        let _ = SetDlgItemTextW(h, 1001, &HSTRING::from(audit(mode(h))));
    }
    unsafe fn present(h: HWND, result: Result<String, String>) {
        match result {
            Ok(text) => {
                msg(h, &text, MB_OK | MB_ICONINFORMATION);
            }
            Err(e) => {
                msg(h, &e, MB_OK | MB_ICONWARNING);
            }
        }
        refresh(h);
    }
    unsafe extern "system" fn dialog(h: HWND, code: u32, a: WPARAM, _: LPARAM) -> isize {
        match code {
            WM_INITDIALOG => {
                refresh(h);
                if let Ok(button) = GetDlgItem(h, 1005) {
                    let _ = windows::Win32::UI::Input::KeyboardAndMouse::SetFocus(button);
                    return 0;
                }
                return 1;
            }
            WM_CLOSE => {
                let _ = EndDialog(h, 0);
            }
            WM_COMMAND => match (a.0 & 0xffff) as i32 {
                2 => {
                    let _ = EndDialog(h, 0);
                }
                1003 | 1006 => refresh(h),
                1007 => {
                    crate::bench_ui::open(h);
                    refresh(h);
                }
                1004 => {
                    if msg(
                        h,
                        "Restore the graphics and Windows settings from the active backup?",
                        MB_YESNO | MB_ICONQUESTION | MB_DEFBUTTON2,
                    ) {
                        present(h, rollback())
                    }
                }
                1005 => match Job::prepare(IsDlgButtonChecked(h, 1002) == 1, mode(h)) {
                    Ok((job, changes)) => {
                        let caution = if mode(h) == crate::profile::Mode::Performance {
                            "Performance may hide nearby cars and lights. Check visibility in practice first.\r\n\r\n"
                        } else {
                            ""
                        };
                        let prompt=format!("{caution}Apply these changes?\r\n\r\n{changes}\r\n\r\nA backup will be created in %LOCALAPPDATA%\\LmuLowendOptimizer. Keep the game closed until this finishes.");
                        if msg(h, &prompt, MB_YESNO | MB_ICONQUESTION | MB_DEFBUTTON2) {
                            present(h, job.commit())
                        }
                    }
                    Err(e) => present(h, Err(e)),
                },
                _ => return 0,
            },
            _ => return 0,
        }
        1
    }
    pub unsafe fn run() {
        let Ok(lock) = CreateMutexW(None, false, w!("Local\\LMULowendOptimizer01")) else {
            return;
        };
        if GetLastError() == ERROR_ALREADY_EXISTS {
            msg(
                HWND::default(),
                "An optimizer window is already open.",
                MB_OK,
            );
            return;
        }
        let instance = GetModuleHandleW(None).unwrap_or_default();
        let _ = InitCommonControlsEx(&INITCOMMONCONTROLSEX {
            dwSize: std::mem::size_of::<INITCOMMONCONTROLSEX>() as u32,
            dwICC: ICC_STANDARD_CLASSES,
        });
        if DialogBoxParamW(
            HINSTANCE(instance.0),
            PCWSTR(101 as *const u16),
            None,
            Some(dialog),
            LPARAM(0),
        ) == -1
        {
            msg(
                HWND::default(),
                "The application dialog could not be opened.",
                MB_OK | MB_ICONERROR,
            );
        }
        let _ = CloseHandle(lock);
    }
}
fn main() {
    #[cfg(windows)]
    if std::env::args_os()
        .nth(1)
        .is_some_and(|s| s == "--measure-lmu")
    {
        let result = unsafe { trace::run() };
        std::process::exit(result.map(|s| s.encode()).unwrap_or_else(|e| e) as i32);
    }
    if profile::verify_sample().is_err() {
        std::process::exit(2)
    }
    #[cfg(windows)]
    unsafe {
        app::run()
    }
}
