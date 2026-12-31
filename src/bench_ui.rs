use crate::{
    benchmark::{parse_csv, reason, Stats},
    profile::{err, R},
    system::*,
};
use std::{
    cell::Cell,
    fs::File,
    io::Read,
    path::PathBuf,
    time::{Duration, Instant},
};
use windows::{
    core::{w, HSTRING, PCWSTR, PWSTR},
    Win32::{
        Foundation::*,
        System::{LibraryLoader::GetModuleHandleW, Threading::*},
        UI::{
            Controls::{Dialogs::*, *},
            Input::KeyboardAndMouse::EnableWindow,
            Shell::*,
            WindowsAndMessaging::*,
        },
    },
};

struct Child(HANDLE);
impl Drop for Child {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}
struct Run {
    auto: bool,
    path: Option<PathBuf>,
    started: Instant,
}
enum State {
    Idle,
    Timing(Child, Run),
    Waiting(Stats, Run, Option<Instant>),
}
thread_local! {static STATE:Cell<State>=const{Cell::new(State::Idle)};}
unsafe fn output(h: HWND, text: &str) {
    let _ = SetDlgItemTextW(h, 1102, &HSTRING::from(text));
}
unsafe fn idle(h: HWND) {
    let _ = KillTimer(h, 5);
    STATE.set(State::Idle);
    for id in [1101, 1103, 1104] {
        if let Ok(button) = GetDlgItem(h, id) {
            let _ = EnableWindow(button, id != 1101 || !backup_active());
        }
    }
}
unsafe fn start_helper(h: HWND) -> R<Child> {
    let exe = std::env::current_exe().map_err(err)?;
    let path = HSTRING::from(exe.as_os_str());
    let mut launch = SHELLEXECUTEINFOW {
        cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
        hwnd: h,
        lpVerb: w!("runas"),
        lpFile: PCWSTR(path.as_ptr()),
        lpParameters: w!("--measure-lmu"),
        fMask: SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC,
        nShow: SW_SHOWNORMAL.0,
        ..Default::default()
    };
    ShellExecuteExW(&mut launch).map_err(|e| format!("Timing helper not started. {e}"))?;
    if launch.hProcess.is_invalid() {
        return Err("No timing helper handle.".into());
    }
    Ok(Child(launch.hProcess))
}
unsafe fn csv(h: HWND) -> R<Option<Stats>> {
    let mut filename = vec![0u16; 32768];
    let mut opt = OPENFILENAMEW {
        lStructSize: std::mem::size_of::<OPENFILENAMEW>() as u32,
        hwndOwner: h,
        lpstrFile: PWSTR(filename.as_mut_ptr()),
        nMaxFile: filename.len() as u32,
        lpstrFilter: w!("PresentMon CSV\0*.csv\0\0"),
        lpstrTitle: w!("Select a 60-second LMU practice run"),
        Flags: OFN_FILEMUSTEXIST | OFN_NOCHANGEDIR | OFN_DONTADDTORECENT | OFN_PATHMUSTEXIST,
        ..Default::default()
    };
    if !GetOpenFileNameW(&mut opt).as_bool() {
        return Ok(None);
    }
    let p = PathBuf::from(unwide(&filename));
    if !p.extension().is_some_and(|x| x.eq_ignore_ascii_case("csv")) || !p.is_file() {
        return Err("Select a CSV file.".into());
    }
    let mut text = String::new();
    File::open(p)
        .map_err(err)?
        .take(32 * 1024 * 1024 + 1)
        .read_to_string(&mut text)
        .map_err(err)?;
    parse_csv(&text).map(Some).map_err(|e| reason(e).to_owned())
}
unsafe fn begin(h: HWND, import: bool) -> R<()> {
    if !import && !processes()?.iter().any(|(_, name)| is_lmu(name)) {
        return Err("No running LMU found. Start a practice session through Steam, load the track and return here.".into());
    }
    let auto = IsDlgButtonChecked(h, 1101) == 1 && !backup_active();
    let path = if auto { Some(find()?) } else { None };
    let data = if import {
        match csv(h)? {
            Some(s) => Some(s),
            None => return Ok(()),
        }
    } else {
        None
    };
    let mut explanation=match data{
        Some(s)=>format!("Imported practice run\r\n{}\r\n\r\n",s.summary()),
        None=>"Allow a read-only timing helper to use Windows ETW? Only test where permitted. Anti-cheat approval is unverified.\r\n\r\nReturn to LMU within 60 seconds. Stay in the driving view for 75 seconds. Switching apps during the sample cancels it.\r\n\r\n".into(),
    };
    explanation += if auto {
        "Auto tune can lower the existing graphics controls after exit, down to 8 visible cars and 2 headlights. Verify visibility in practice. A backup is saved first. No Windows settings will change. Continue?"
    } else {
        "Measure only. No settings will change. Continue?"
    };
    if MessageBoxW(
        h,
        &HSTRING::from(explanation),
        w!("LMU benchmark"),
        MB_YESNO | MB_ICONQUESTION | MB_DEFBUTTON2,
    ) != IDYES
    {
        return Ok(());
    }
    let job = Run {
        auto,
        path,
        started: Instant::now(),
    };
    let state = if let Some(stats) = data {
        finish(h, stats, job)
    } else {
        let child = start_helper(h)?;
        output(h,"Return to LMU now. Drive for 75 seconds. The helper waits for focus, skips 8 seconds, then measures for 60 seconds.");
        State::Timing(child, job)
    };
    if matches!(state, State::Idle) {
        idle(h);
        return Ok(());
    }
    if SetTimer(h, 5, 500, None) == 0 {
        return Err("Timer failed. Automatic changes cancelled.".into());
    }
    for id in [1101, 1103, 1104] {
        if let Ok(button) = GetDlgItem(h, id) {
            let _ = EnableWindow(button, false);
        }
    }
    STATE.set(state);
    Ok(())
}
unsafe fn finish(h: HWND, stats: Stats, job: Run) -> State {
    let summary = stats.summary();
    if !job.auto || stats.profile().is_none() {
        output(h, &format!("{summary}\r\nNo changes made."));
        return State::Idle;
    }
    output(h,&format!("{summary}\r\nWaiting for LMU and protection to close normally. Leave this dialog open to apply."));
    State::Waiting(stats, job, None)
}
unsafe fn tick(h: HWND) -> R<State> {
    match STATE.replace(State::Idle) {
        State::Timing(child, job) => {
            if job.started.elapsed() > Duration::from_secs(155) {
                return Err("Timed out. No changes made.".into());
            }
            match WaitForSingleObject(child.0, 0) {
                WAIT_TIMEOUT => Ok(State::Timing(child, job)),
                WAIT_OBJECT_0 => {
                    let mut code = 0;
                    GetExitCodeProcess(child.0, &mut code).map_err(err)?;
                    let stats = Stats::decode(code).map_err(|e| reason(e).to_owned())?;
                    Ok(finish(h, stats, job))
                }
                _ => Err("Timing helper unavailable. No changes made.".into()),
            }
        }
        State::Waiting(stats, job, quiet) => {
            if job.started.elapsed() > Duration::from_secs(1800) {
                return Err(format!(
                    "{}\r\nAuto tune expired. No changes made.",
                    stats.summary()
                ));
            }
            if guard().is_err() {
                return Ok(State::Waiting(stats, job, None));
            }
            let since = quiet.unwrap_or_else(Instant::now);
            if since.elapsed() < Duration::from_secs(5) {
                return Ok(State::Waiting(stats, job, Some(since)));
            }
            if !job.auto || job.path.as_ref() != Some(&find()?) {
                return Err("Installation changed. Auto tune cancelled.".into());
            }
            let mode = stats.profile().ok_or("No tuning required.")?;
            let result = Job::prepare(false, mode).and_then(|(change, diff)| {
                change
                    .commit()
                    .map(|message| format!("{message}\r\n{diff}"))
            });
            output(
                h,
                &format!("{}\r\n{}", stats.summary(), result.unwrap_or_else(|e| e)),
            );
            Ok(State::Idle)
        }
        State::Idle => Ok(State::Idle),
    }
}
unsafe extern "system" fn dialog(h: HWND, code: u32, a: WPARAM, _: LPARAM) -> isize {
    match code {
        WM_INITDIALOG => {
            idle(h);
            let active = backup_active();
            let _ = CheckDlgButton(h, 1101, if active { BST_UNCHECKED } else { BST_CHECKED });
            output(
                h,
                if active {
                    "Backup active. Measure only. Restore the earlier profile before starting a new automatic tune."
                } else {
                    "Ready. Test only where permitted. Alternatively, import a 60-second PresentMon CSV with MsBetweenPresents."
                },
            );
            return 1;
        }
        WM_CLOSE => {
            idle(h);
            let _ = EndDialog(h, 0);
        }
        WM_TIMER if a.0 == 5 => match tick(h) {
            Ok(State::Idle) => idle(h),
            Ok(next) => STATE.set(next),
            Err(error) => {
                idle(h);
                output(h, &error);
            }
        },
        WM_COMMAND => match (a.0 & 65535) as i32 {
            2 => {
                idle(h);
                let _ = EndDialog(h, 0);
            }
            action @ (1103 | 1104) => {
                if let Err(e) = begin(h, action == 1104) {
                    idle(h);
                    output(h, &e)
                }
            }
            _ => return 0,
        },
        _ => return 0,
    }
    1
}
pub unsafe fn open(parent: HWND) {
    let _ = DialogBoxParamW(
        HINSTANCE(GetModuleHandleW(None).unwrap_or_default().0),
        PCWSTR(102 as *const u16),
        parent,
        Some(dialog),
        LPARAM(0),
    );
}
