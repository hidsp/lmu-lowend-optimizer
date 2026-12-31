use crate::profile::{self, err, Mode, R};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File, OpenOptions},
    io::Write,
    os::windows::{fs::MetadataExt, io::AsRawHandle},
    path::{Path, PathBuf},
};
use windows::{
    core::{w, HSTRING, PCWSTR},
    Win32::{
        Foundation::*,
        Storage::FileSystem::*,
        System::{Diagnostics::ToolHelp::*, Registry::*, SystemInformation::*},
    },
};
pub fn sha(s: &str) -> String {
    format!("{:x}", Sha256::digest(s.as_bytes()))
}
pub fn unwide(v: &[u16]) -> String {
    String::from_utf16_lossy(&v[..v.iter().position(|&n| n == 0).unwrap_or(v.len())])
}
fn steam() -> Option<PathBuf> {
    unsafe {
        let mut value = [0u16; 2048];
        let mut len = 4096;
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!("Software\\Valve\\Steam"),
            w!("SteamPath"),
            RRF_RT_REG_SZ,
            None,
            Some(value.as_mut_ptr().cast()),
            Some(&mut len),
        )
        .ok()
        .ok()?;
        Some(PathBuf::from(unwide(&value)))
    }
}
fn vdf(s: &str) -> impl Iterator<Item = String> + '_ {
    s.lines().filter_map(|line| {
        let mut parts = line.split('"');
        parts.next()?;
        if !parts.next()?.eq_ignore_ascii_case("path") {
            return None;
        }
        parts.next()?;
        Some(parts.next()?.replace("\\\\", "\\"))
    })
}
fn normal(p: &Path, dir: bool) -> R<()> {
    let m = p.symlink_metadata().map_err(err)?;
    if m.file_attributes() & 0x400 != 0
        || m.is_dir() != dir
        || (!dir && (!m.is_file() || m.len() > 20 * 1024 * 1024))
    {
        return Err("Redirected path or invalid file".into());
    }
    Ok(())
}
fn checkpath(p: &Path) -> R<()> {
    let root = p
        .parent()
        .and_then(Path::parent)
        .filter(|x| {
            x.file_name()
                .is_some_and(|s| s.eq_ignore_ascii_case("UserData"))
        })
        .and_then(Path::parent)
        .ok_or("Unexpected UserData path")?;
    if !root
        .join("UserData")
        .join("player")
        .join("Settings.JSON")
        .as_os_str()
        .eq_ignore_ascii_case(p.as_os_str())
        || !root.join("Le Mans Ultimate.exe").is_file()
            && !root.join("LeMansUltimate.exe").is_file()
            && !root.join("start_protected_game.exe").is_file()
    {
        return Err("Could not verify the installed LMU executable".into());
    }
    for d in p.ancestors().skip(1) {
        normal(d, true)?
    }
    normal(p, false)?;
    let f = File::open(p).map_err(err)?;
    let mut i = BY_HANDLE_FILE_INFORMATION::default();
    unsafe {
        GetFileInformationByHandle(HANDLE(f.as_raw_handle()), &mut i).map_err(err)?;
    }
    if f.metadata().map_err(err)?.len() > 8 * 1024 * 1024 {
        return Err("Settings exceed 8 MiB".into());
    }
    if i.nNumberOfLinks != 1 {
        return Err("Multiple file links detected".into());
    }
    Ok(())
}
pub fn find() -> R<PathBuf> {
    let mut libs = vec![];
    if let Some(base) = steam() {
        if let Ok(v) = fs::read_to_string(base.join("steamapps/libraryfolders.vdf")) {
            libs.extend(vdf(&v).map(PathBuf::from))
        }
        libs.push(base)
    }
    for var in ["ProgramFiles(x86)", "ProgramFiles"] {
        if let Some(x) = std::env::var_os(var) {
            libs.push(PathBuf::from(x).join("Steam"))
        }
    }
    for c in b'C'..=b'Z' {
        let root = format!("{}:\\", c as char);
        if unsafe { GetDriveTypeW(&HSTRING::from(&root)) } == 3 {
            for lib in ["SteamLibrary", "Steam", "Program Files (x86)/Steam"] {
                libs.push(Path::new(&root).join(lib))
            }
        }
    }
    let mut choices = vec![];
    for dir in libs {
        if !dir.is_absolute() || dir.to_string_lossy().starts_with("\\\\") {
            continue;
        }
        let apps = dir.join("steamapps");
        if !apps.join("appmanifest_2399420.acf").is_file() {
            continue;
        }
        for name in ["Le Mans Ultimate", "LeMansUltimate"] {
            let p = apps
                .join("common")
                .join(name)
                .join("UserData")
                .join("player")
                .join("Settings.JSON");
            if p.is_file() {
                checkpath(&p)?;
                if let Ok(c) = fs::canonicalize(p) {
                    if !choices.iter().any(|a: &PathBuf| {
                        a.to_string_lossy()
                            .eq_ignore_ascii_case(&c.to_string_lossy())
                    }) {
                        choices.push(c)
                    }
                }
            }
        }
    }
    match choices.len(){1=>{let p=choices.remove(0);checkpath(&p)?;Ok(p)},0=>Err("No LMU Settings.JSON in a local Steam library. Start LMU once through Steam and close it.".into()),_=>Err("Multiple installs found. No changes made.".into())}
}
pub fn is_lmu(exe: &str) -> bool {
    matches!(
        exe.to_ascii_lowercase().as_str(),
        "le mans ultimate.exe" | "lemansultimate.exe" | "lmu.exe"
    )
}
pub fn processes() -> R<Vec<(u32, String)>> {
    unsafe {
        let h = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0).map_err(err)?;
        let mut e = PROCESSENTRY32W {
            dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        let mut r = Process32FirstW(h, &mut e);
        let mut rows = vec![];
        while r.is_ok() {
            rows.push((e.th32ProcessID, unwide(&e.szExeFile)));
            r = Process32NextW(h, &mut e);
        }
        let code = r.unwrap_err().code();
        let _ = CloseHandle(h);
        if rows.is_empty() || code != ERROR_NO_MORE_FILES.to_hresult() {
            return Err("Could not verify running apps".into());
        }
        Ok(rows)
    }
}
pub fn guard() -> R<()> {
    if processes()?.iter().any(|(_, name)| {
        is_lmu(name)
            || name.eq_ignore_ascii_case("start_protected_game.exe")
            || name.to_lowercase().starts_with("easyanticheat")
    }) {
        Err(
            "Exit LMU and wait for protection to close normally. Do not stop anti-cheat services."
                .into(),
        )
    } else {
        Ok(())
    }
}
pub fn audit(mode: Mode) -> String {
    let mut m = MEMORYSTATUSEX {
        dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32,
        ..Default::default()
    };
    let mut t = String::new();
    if unsafe { GlobalMemoryStatusEx(&mut m) }.is_ok() {
        let g = 1073741824.;
        t.push_str(&format!(
            "RAM   {:.1} of {:.1} GiB available     |     Process commit headroom   {:.1} GiB\r\n",
            m.ullAvailPhys as f64 / g,
            m.ullTotalPhys as f64 / g,
            m.ullAvailPageFile as f64 / g
        ));
    }
    if let Ok(rows) = processes() {
        let names = [
            "chrome.exe",
            "msedge.exe",
            "firefox.exe",
            "Discord.exe",
            "OneDrive.exe",
            "ms-teams.exe",
            "obs64.exe",
            "Telegram.exe",
            "GameBar.exe",
            "Widgets.exe",
        ];
        let apps: Vec<_> = names
            .into_iter()
            .filter(|name| rows.iter().any(|(_, s)| s.eq_ignore_ascii_case(name)))
            .collect();
        if !apps.is_empty() {
            t += &format!("Running apps   {}\r\n", apps.join(", "))
        }
    }
    match find() {
        Ok(p) => {
            let mut n = 0;
            if unsafe {
                GetDiskFreeSpaceExW(
                    &HSTRING::from(p.parent().unwrap().as_os_str()),
                    Some(&mut n),
                    None,
                    None,
                )
            }
            .is_ok()
            {
                t += &format!(
                    "LMU drive   {} GiB available. {}\r\n",
                    n >> 30,
                    if n < 75 << 30 {
                        "Below the suggested 75 GiB reserve."
                    } else {
                        ""
                    }
                )
            }
            let shown = p.to_string_lossy();
            t += &format!("{}\r\n", shown.strip_prefix(r"\\?\").unwrap_or(&shown));
            match fs::read_to_string(&p).map_err(err).and_then(|s|{
                let mut report=profile::plan(&s,mode)?.report;
                if backup_active(){
                    let state=backup_summary(&p,&s).unwrap_or_else(|e|format!("Backup check failed. {e}"));
                    report=format!("BACKUP ACTIVE   |   {state}\r\nBenchmark measures only. Restore before applying another profile.\r\n\r\n{}",report.replace("Ready for review","Preview only while a backup is active."));
                }
                Ok(report)
            }){
                Ok(report)=>t=format!("{report}\r\n\r\n{t}"),
                Err(e)=>t+=&e,
            }
        }
        Err(e) => t += &e,
    }
    t
}

// Optional per-user settings. No HKLM, service, policy or device writes.
const PREFS: [(&str, &str, u32, &str); 3] = [
    (
        r"Software\Microsoft\Windows\CurrentVersion\GameDVR",
        "HistoricalCaptureEnabled",
        0,
        "Xbox background recording",
    ),
    (
        r"Software\Microsoft\Windows\CurrentVersion\GameDVR",
        "AppCaptureEnabled",
        0,
        "Xbox clip capture",
    ),
    (
        r"Software\Microsoft\GameBar",
        "AutoGameModeEnabled",
        1,
        "Windows Game Mode",
    ),
];
fn pref(i: usize) -> R<u32> {
    unsafe {
        let (key, name, _, _) = PREFS[i];
        let mut value = 0u32;
        let mut size = 4;
        RegGetValueW(
            HKEY_CURRENT_USER,
            &HSTRING::from(key),
            &HSTRING::from(name),
            RRF_RT_REG_DWORD,
            None,
            Some((&mut value as *mut u32).cast()),
            Some(&mut size),
        )
        .ok()
        .map_err(err)?;
        if size != 4 || value > 1 {
            Err("Unexpected value".into())
        } else {
            Ok(value)
        }
    }
}
fn put(i: usize, v: u32) -> R<()> {
    unsafe {
        let (key, name, _, _) = PREFS[i];
        let mut handle = HKEY::default();
        RegOpenKeyExW(
            HKEY_CURRENT_USER,
            &HSTRING::from(key),
            0,
            KEY_SET_VALUE,
            &mut handle,
        )
        .ok()
        .map_err(err)?;
        let status = RegSetValueExW(
            handle,
            &HSTRING::from(name),
            0,
            REG_DWORD,
            Some(&v.to_le_bytes()),
        );
        let _ = RegCloseKey(handle);
        status.ok().map_err(err)?;
        if pref(i)? != v {
            return Err("Windows did not retain the change".into());
        }
        Ok(())
    }
}
#[derive(Serialize, Deserialize)]
pub struct Job {
    #[serde(default)]
    mode: Mode,
    game: String,
    original: String,
    settings: [Option<u32>; 3],
}
impl Job {
    pub fn prepare(system: bool, mode: Mode) -> R<(Self, String)> {
        guard()?;
        let path = find()?;
        let original = fs::read_to_string(&path).map_err(err)?;
        if backup_active() {
            return Err("Backup active. Use Restore before applying another profile.".into());
        }
        let p = profile::plan(&original, mode)?;
        let mut lines = p.lines;
        let mut settings = [None; 3];
        if system {
            for (i, (_, _, to, title)) in PREFS.iter().enumerate() {
                if let Ok(v) = pref(i) {
                    if v != *to {
                        settings[i] = Some(v);
                        lines.push(format!("  {title}   {v} -> {to}"))
                    }
                }
            }
        }
        if lines.is_empty() {
            return Err(
                format!("Nothing written. {}\r\n\r\nSee the list of checked and skipped settings in the main window.",p.summary),
            );
        }
        let job = Self {
            mode,
            game: path.to_string_lossy().to_string(),
            original,
            settings,
        };
        Ok((job, lines.join("\r\n")))
    }
    pub fn commit(self) -> R<String> {
        guard()?;
        let dst = journal()?;
        if dst.exists() {
            return Err("Backup active. Restore the previous profile first.".into());
        }
        let data = serde_json::to_string(&self).map_err(err)?;
        let backup = dst.with_file_name(format!("before-{}.json", stamp()?));
        safe_new(&backup, self.original.as_bytes())?;
        if fs::read_to_string(&backup).map_err(err)? != self.original {
            return Err("Backup verification failed".into());
        }
        let tmp = dst.with_file_name(format!("pending-{}.tmp", stamp()?));
        safe_new(&tmp, format!("{}\n{}", sha(&data), data).as_bytes())?;
        fs::rename(tmp, &dst).map_err(err)?;
        match self.execute(false) {
            Ok(()) => Ok(format!(
                "Applied. Launch LMU through Steam.\r\n\r\nBackup saved to\r\n{}",
                backup.display()
            )),
            Err(e) => match self.execute(true).and_then(|_| archive(&dst)) {
                Ok(()) => Err(format!("{e}\r\nChanges reverted.")),
                Err(b) => Err(format!(
                    "{e}\r\nRestore incomplete. {b}\r\nJournal retained. Retry Restore."
                )),
            },
        }
    }
    fn execute(&self, undo: bool) -> R<()> {
        guard()?;
        let path = find()?;
        if path.to_string_lossy() != self.game {
            return Err("Game location changed".into());
        }
        let current = fs::read_to_string(&path).map_err(err)?;
        let goal = if undo {
            profile::revert(&current, &self.original, self.mode)?
        } else {
            if current != self.original {
                return Err("Settings changed after preview".into());
            }
            profile::plan(&current, self.mode)?.text
        };
        if current != goal {
            replace(&path, &current, &goal)?
        }
        let mut errors = vec![];
        for (i, s) in self.settings.iter().enumerate() {
            if let Some(old) = s {
                let to = PREFS[i].2;
                if *old > 1 || *old == to {
                    return Err("Unknown journal entry".into());
                }
                let target = if undo { *old } else { to };
                let op = pref(i).and_then(|v| if v == target { Ok(()) } else { put(i, target) });
                if let Err(e) = op {
                    errors.push(e)
                }
            }
        }
        if errors.is_empty() {
            Ok(())
        } else {
            Err(errors.join("\r\n"))
        }
    }
}
fn stamp() -> R<u128> {
    Ok(std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_err(err)?
        .as_nanos())
}
fn safe_new(path: &Path, b: &[u8]) -> R<()> {
    let mut f = OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(path)
        .map_err(err)?;
    f.write_all(b).and_then(|_| f.sync_all()).map_err(err)
}
pub fn backup_active() -> bool {
    std::env::var_os("LOCALAPPDATA").is_some_and(|p| {
        PathBuf::from(p)
            .join("LmuLowendOptimizer")
            .join("active.json")
            .is_file()
    })
}
fn journal() -> R<PathBuf> {
    let d = PathBuf::from(std::env::var_os("LOCALAPPDATA").ok_or("LocalAppData unavailable")?)
        .join("LmuLowendOptimizer");
    if !d.is_absolute() {
        return Err("Unexpected LocalAppData path".into());
    }
    fs::create_dir_all(&d).map_err(err)?;
    normal(&d, true)?;
    Ok(d.join("active.json"))
}
fn archive(dst: &Path) -> R<()> {
    fs::rename(
        dst,
        dst.with_file_name(format!("restored-{}.json", stamp()?)),
    )
    .map_err(err)
}
fn backup_summary(path: &Path, current: &str) -> R<String> {
    let job = read_job(&journal()?)?;
    if job.game != path.to_string_lossy() {
        return Err("Backup belongs to a different installation.".into());
    }
    let state = profile::check_restore(current, &job.original, job.mode)?;
    let total = state.applied + state.original;
    let windows = job.settings.iter().flatten().count();
    Ok(format!(
        "{:?}   |   {}/{} graphics edits match   |   {} Windows entries saved",
        job.mode, state.applied, total, windows
    ))
}
fn read_job(j: &Path) -> R<Job> {
    if !j.is_file() {
        return Err("No active backup found.".into());
    }
    normal(j, false)?;
    let raw = fs::read_to_string(j).map_err(err)?;
    let (hash, s) = raw.split_once('\n').ok_or("Invalid journal")?;
    if hash != sha(s) {
        return Err("Damaged journal".into());
    }
    serde_json::from_str(s).map_err(err)
}
pub fn rollback() -> R<String> {
    guard()?;
    let j = journal()?;
    let job = read_job(&j)?;
    job.execute(true)?;
    archive(&j)?;
    Ok("Settings restored. Unrelated game changes were kept.".into())
}
fn replace(p: &Path, current: &str, goal: &str) -> R<()> {
    let tmp = p.with_file_name(format!("LmuLowendOptimizer-{}.tmp", stamp()?));
    safe_new(&tmp, goal.as_bytes())?;
    let result = (|| -> R<()> {
        guard()?;
        checkpath(p)?;
        if fs::read_to_string(p).map_err(err)? != current
            || fs::read_to_string(&tmp).map_err(err)? != goal
        {
            return Err("Settings changed during operation".into());
        }
        unsafe {
            ReplaceFileW(
                &HSTRING::from(p.as_os_str()),
                &HSTRING::from(tmp.as_os_str()),
                PCWSTR::null(),
                REPLACE_FILE_FLAGS(0),
                None,
                None,
            )
            .map_err(err)?;
        }
        if fs::read_to_string(p).map_err(err)? != goal {
            return Err("Write verification failed".into());
        }
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_file(tmp);
    }
    result
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn library_parser() {
        assert_eq!(
            vdf(r#"    "path"   "D:\\SteamLibrary""#).next(),
            Some(r"D:\SteamLibrary".to_owned())
        )
    }
    #[test]
    fn read_old_journal() {
        let j: Job =
            serde_json::from_str(r#"{"game":"x","original":"{}","settings":[null,null,null]}"#)
                .unwrap();
        assert_eq!(j.mode, Mode::Legacy);
    }
    #[test]
    fn names() {
        assert!(is_lmu("Le Mans Ultimate.exe"));
        assert!(!is_lmu("SomethingElse.exe"));
    }
    #[test]
    fn toolhelp() {
        assert!(!processes().unwrap().is_empty())
    }
    #[test]
    fn local_fixture() {
        let tmp = std::env::temp_dir().join(format!("Test-{}", stamp().unwrap()));
        let p = tmp.join("UserData").join("player").join("Settings.JSON");
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        let marker = tmp.join("Le Mans Ultimate.exe");
        safe_new(&marker, b"fixture").unwrap();
        let original =
            "{\r\n  \"Graphic Options\":{\"Max Visible Vehicles\":22}, \"Other\": [12,34]}\r\n";
        safe_new(&p, original.as_bytes()).unwrap();
        let path = fs::canonicalize(&p).unwrap();
        checkpath(&path).unwrap();
        let adjusted = profile::plan(original, Mode::Race).unwrap().text;
        replace(&path, original, &adjusted).unwrap();
        assert_eq!(fs::read_to_string(&p).unwrap(), adjusted);
        replace(
            &path,
            &adjusted,
            &profile::revert(&adjusted, original, Mode::Race).unwrap(),
        )
        .unwrap();
        assert_eq!(fs::read(&p).unwrap(), original.as_bytes());
        fs::remove_dir_all(&tmp).unwrap();
    }
}
