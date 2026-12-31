//! Frame submission timing. No estimate of scanout, input latency or CPU/GPU attribution.
use crate::profile::Mode;
use std::collections::BTreeMap;

pub const FOCUS: u32 = 11;
pub const ACCESS: u32 = 12;
pub const TRACE: u32 = 13;
pub const SAMPLE: u32 = 14;
pub const LOSS: u32 = 15;
pub const MULTIPLE: u32 = 16;
pub const FORMAT: u32 = 17;
pub const BUSY: u32 = 18;

pub fn reason(code: u32) -> &'static str {
    match code{
        FOCUS=>"LMU was not in focus or the window changed. Repeat in practice without switching apps.",
        ACCESS=>"Windows denied ETW access. Keep protection enabled. You can import a permitted PresentMon CSV instead.",
        TRACE=>"No usable DXGI trace. Keep protection enabled. Try a permitted PresentMon CSV.",
        SAMPLE=>"Need at least 55 seconds and 500 valid intervals, without a gap over 500 ms. Avoid menus and loading.",
        LOSS=>"Windows reported lost trace data. Repeat the test or import a clean log.",
        MULTIPLE=>"Ambiguous swap chains or multiple LMU processes. Use a single game window and a single run.",
        FORMAT=>"Use a PresentMon CSV with Application, ProcessID, SwapChainAddress and MsBetweenPresents, comma separators and decimal points.",
        BUSY=>"A benchmark session is already running. Wait for it to finish.",
        _=>"Benchmark failed or cancelled. No settings were changed.",
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stats {
    pub fps: f64,
    pub p95: f64,
    pub p99: f64,
}

impl Stats {
    pub fn from_ms(mut data: Vec<f64>) -> Result<Self, u32> {
        if data.len() < 500
            || data.len() > 60000
            || data.iter().any(|&v| !v.is_finite() || v <= 0. || v > 500.)
        {
            return Err(SAMPLE);
        }
        let total: f64 = data.iter().sum();
        if !(55000.0..=125000.0).contains(&total) {
            return Err(SAMPLE);
        }
        data.sort_unstable_by(f64::total_cmp);
        let percentile = |p: usize| data[(p * data.len()).div_ceil(100) - 1];
        let s = Self {
            fps: 1000. * data.len() as f64 / total,
            p95: percentile(95),
            p99: percentile(99),
        };
        if s.fps < 8. || s.fps >= 510. || s.p95 < 1. || s.p99 > 127.5 {
            return Err(SAMPLE);
        }
        Ok(s)
    }
    // A tagged, bounded exit status carries the three measurements out of the
    // elevated collector. It takes no file paths or user-defined commands.
    pub fn encode(self) -> u32 {
        0x50000000
            | ((self.fps * 2.).round() as u32) << 18
            | ((self.p95 * 4.).round() as u32) << 9
            | (self.p99 * 4.).round() as u32
    }
    pub fn decode(code: u32) -> Result<Self, u32> {
        if code >> 28 != 5 {
            return Err(code);
        }
        let s = Self {
            fps: ((code >> 18) & 1023) as f64 / 2.,
            p95: ((code >> 9) & 511) as f64 / 4.,
            p99: (code & 511) as f64 / 4.,
        };
        if !(8.0..=510.).contains(&s.fps) || s.p95 < 1. || s.p99 < s.p95 {
            return Err(SAMPLE);
        }
        Ok(s)
    }
    pub fn profile(self) -> Option<Mode> {
        if self.fps < 50. || self.p95 >= 25. {
            Some(Mode::Performance)
        } else if self.fps < 59. || self.p95 > 18. {
            Some(Mode::Race)
        } else {
            None
        }
    }
    pub fn summary(self) -> String {
        let mode = match self.profile() {
            Some(Mode::Performance) => {
                "Performance (8 cars, 2 headlights). Check night visibility."
            }
            Some(_) => "Race (10 cars).",
            None if self.p99 > 33.33 => "Keep settings. Isolated stalls need a repeat test.",
            None => "Keep current settings. Near the 60 FPS target.",
        };
        format!(
            "{:.1} FPS avg   |   p95 {:.2} ms   |   p99 {:.2} ms\r\n{}",
            self.fps, self.p95, self.p99, mode
        )
    }
}
pub fn dominant(mut groups: BTreeMap<u64, Vec<i64>>, hz: i64) -> Result<Stats, u32> {
    if hz <= 0 {
        return Err(TRACE);
    }
    let (&id, _) = groups.iter().max_by_key(|(_, v)| v.len()).ok_or(TRACE)?;
    let v = groups.remove(&id).ok_or(TRACE)?;
    if groups.values().any(|other| other.len() * 2 >= v.len()) {
        return Err(MULTIPLE);
    }
    let mut frames = Vec::new();
    for pair in v.windows(2) {
        let diff = pair[1].checked_sub(pair[0]).ok_or(SAMPLE)?;
        frames.push(diff as f64 * 1000. / hz as f64);
    }
    Stats::from_ms(frames)
}

pub fn parse_csv(text: &str) -> Result<Stats, u32> {
    if text.len() > 32 * 1024 * 1024 {
        return Err(FORMAT);
    }
    let mut lines = text.trim_start_matches('\u{feff}').lines();
    let clean = |v: &str| v.trim().trim_matches('"').to_owned();
    let fields = lines
        .next()
        .ok_or(FORMAT)?
        .split(',')
        .map(clean)
        .collect::<Vec<_>>();
    let field = |name: &str| {
        fields
            .iter()
            .position(|v| v.eq_ignore_ascii_case(name))
            .ok_or(FORMAT)
    };
    let (a, p, c, t) = (
        field("Application")?,
        field("ProcessID")?,
        field("SwapChainAddress")?,
        field("MsBetweenPresents")?,
    );
    let mut pid = None;
    let mut groups = BTreeMap::<String, Vec<f64>>::new();
    for line in lines.filter(|x| !x.trim().is_empty()) {
        let row: Vec<_> = line
            .split(',')
            .map(|s| s.trim().trim_matches('"'))
            .collect();
        if row.len() != fields.len() {
            return Err(FORMAT);
        }
        if !matches!(
            row[a].to_ascii_lowercase().as_str(),
            "le mans ultimate.exe" | "lemansultimate.exe" | "lmu.exe"
        ) {
            continue;
        }
        let process = row[p].parse::<u32>().map_err(|_| FORMAT)?;
        if process == 0 || pid.replace(process).is_some_and(|old| old != process) {
            return Err(MULTIPLE);
        }
        if row[c].is_empty() || row[c].len() > 32 || groups.len() > 32 {
            return Err(FORMAT);
        }
        let times = groups.entry(row[c].into()).or_default();
        if times.is_empty() && matches!(row[t], "" | "NA" | "0" | "0.0000") {
            continue;
        }
        times.push(row[t].parse::<f64>().map_err(|_| FORMAT)?);
    }
    let mut ordered: Vec<_> = groups.into_values().collect();
    ordered.sort_by_key(Vec::len);
    let main = ordered.pop().ok_or(FORMAT)?;
    if ordered.last().is_some_and(|v| v.len() * 2 >= main.len()) {
        return Err(MULTIPLE);
    }
    Stats::from_ms(main)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn target() {
        for (ms, expected) in [
            (16.66667, None),
            (18.5, Some(Mode::Race)),
            (26., Some(Mode::Performance)),
        ] {
            let s = Stats::from_ms(vec![ms; (60000. / ms) as usize]).unwrap();
            let rounded = Stats::decode(s.encode()).unwrap();
            assert_eq!(rounded.profile(), expected);
            assert!((rounded.fps - s.fps).abs() <= 0.25);
        }
        assert!(Stats::decode(0xc0000005).is_err());
    }
    #[test]
    fn tail() {
        let mut frames = vec![15.; 3500];
        frames.extend(vec![50.; 100]);
        let s = Stats::from_ms(frames).unwrap();
        assert_eq!((s.p95, s.p99, s.profile()), (15., 50., None));
        let mut sustained = vec![14.; 3300];
        sustained.extend(vec![30.; 300]);
        assert_eq!(
            Stats::from_ms(sustained).unwrap().profile(),
            Some(Mode::Performance)
        );
    }
    #[test]
    fn invalid() {
        for x in [0., f64::NAN, -1., f64::INFINITY, 501.] {
            let mut frames = vec![17.; 3500];
            frames[99] = x;
            assert!(Stats::from_ms(frames).is_err())
        }
        assert!(Stats::from_ms(vec![17.; 1900]).is_err());
        assert!(Stats::from_ms(vec![17.; 9100]).is_err());
    }
    #[test]
    fn qpc() {
        let mut v = BTreeMap::new();
        v.insert(20, (0..3001).map(|i| i * 200000).collect());
        v.insert(30, vec![1, 2, 3]);
        assert_eq!(dominant(v.clone(), 10_000_000).unwrap().fps, 50.);
        v.insert(40, vec![1; 2000]);
        assert_eq!(dominant(v, 10_000_000), Err(MULTIPLE));
    }
    #[test]
    fn presentmon() {
        let log="\u{feff}Application,ProcessID,SwapChainAddress,MsBetweenPresents\r\nOther.exe,11,0xF,8.0\r\n".to_string()+&"\"Le Mans Ultimate.exe\",10,0xB,25.0\r\n".repeat(2400);
        assert_eq!(parse_csv(&log).unwrap().fps, 40.);
        assert!(parse_csv(&log.replace("Le Mans Ultimate", "Other")).is_err());
        assert_eq!(parse_csv(&(log + "LMU.exe,32,0xB,25.0")), Err(MULTIPLE));
        assert!(parse_csv("Application,FrameTime\nLMU.exe,10").is_err());
    }
}
