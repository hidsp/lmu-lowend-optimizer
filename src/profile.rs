//! Patch only the value spans of recognised graphics controls. Never serialise the whole document.
use serde::{
    de::{MapAccess, Visitor},
    Deserialize, Deserializer,
};
use serde_json::value::RawValue;
use std::{collections::BTreeMap, fmt};
pub type R<T> = Result<T, String>;
pub fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

struct Fields<'a>(BTreeMap<String, &'a RawValue>);
impl<'de> Deserialize<'de> for Fields<'de> {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct Object;
        impl<'de> Visitor<'de> for Object {
            type Value = Fields<'de>;
            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                f.write_str("object with distinct keys")
            }
            fn visit_map<M: MapAccess<'de>>(self, mut m: M) -> Result<Self::Value, M::Error> {
                let mut fields = BTreeMap::new();
                while let Some((key, value)) = m.next_entry::<String, &'de RawValue>()? {
                    if fields.insert(key, value).is_some() {
                        return Err(serde::de::Error::custom("Duplicate key"));
                    }
                }
                Ok(Fields(fields))
            }
        }
        d.deserialize_map(Object)
    }
}
type Key = (String, String);
type Values<'a> = BTreeMap<Key, &'a str>;
fn positions(text: &str) -> R<Values<'_>> {
    let clean = text.strip_prefix('\u{feff}').unwrap_or(text);
    let _: serde_json::Value = serde_json::from_str(clean).map_err(err)?;
    let object: Fields = serde_json::from_str(clean).map_err(err)?;
    let mut fields = BTreeMap::new();
    for (section, v) in object.0 {
        if matches!(
            section.as_str(),
            "Graphic Options" | "Graphics Options" | "Graphics" | "Video Options"
        ) && v.get().starts_with('{')
        {
            let child: Fields = serde_json::from_str(v.get()).map_err(err)?;
            for (k, v) in child.0 {
                fields.insert((section.clone(), k), v.get());
            }
        } else if !v.get().starts_with(['{', '[']) {
            fields.insert((String::new(), section), v.get());
        }
    }
    Ok(fields)
}

fn desired(k: &str, s: &str) -> Option<&'static str> {
    let n = s.parse::<u32>().ok();
    match k {
        "Max Visible Vehicles" | "Visible Vehicles" if matches!(n, Some(11..=255)) => Some("10"),
        "Extra Visible Vehicles" if matches!(n, Some(16..=255)) => Some("15"),
        "Garage Car Detail" if s.parse::<f64>().is_ok_and(|v| v > 0.01 && v <= 1.) => Some("0.01"),
        "Motion blur" | "Motion Blur" => match s {
            "true" => Some("false"),
            "1" => Some("0"),
            _ => None,
        },
        // No assumptions about numeric enums in unknown builds.
        "Shadow Quality"
        | "Shadows"
        | "Special Effects"
        | "Post Effects"
        | "Post Processing"
        | "Road Reflection"
        | "Environment Reflection"
        | "Reflection Quality"
            if matches!(s, r#""High""# | r#""Ultra""# | r#""Medium""#) =>
        {
            Some(r#""Low""#)
        }
        "Opponent Detail" | "Texture Detail" if matches!(s, r#""High""# | r#""Ultra""#) => {
            Some(r#""Medium""#)
        }
        _ => None,
    }
}
#[derive(serde::Serialize, Deserialize, Clone, Copy, PartialEq, Debug, Default)]
pub enum Mode {
    #[default]
    Legacy,
    Race,
    Performance,
}
enum Decision {
    Edit(String),
    Keep,
    Unknown,
    Ignore,
}

fn cap(value: &str, limit: u32, max: u32) -> Decision {
    match value.parse::<u32>() {
        Ok(v) if v <= limit => Decision::Keep,
        Ok(v) if v <= max => Decision::Edit(limit.to_string()),
        _ => Decision::Unknown,
    }
}

// Only trust explicit, unambiguous in-file labels, never a guessed enum order.
fn labelled_level(value: &str, hint: Option<&str>, target: &str) -> Decision {
    let labels = ["off", "low", "medium", "high", "ultra"];
    let rank = |name: &str| labels.iter().position(|v| *v == name);
    let goal = rank(target).unwrap();
    if let Some(name) = value.strip_prefix('"').and_then(|v| v.strip_suffix('"')) {
        return match rank(&name.to_ascii_lowercase()) {
            Some(level) if level <= goal => Decision::Keep,
            Some(_) if matches!(name, "Medium" | "High" | "Ultra") => {
                Decision::Edit(if goal == 1 { r#""Low""# } else { r#""Medium""# }.into())
            }
            _ => Decision::Unknown,
        };
    }
    let Ok(cur) = value.parse::<usize>() else {
        return Decision::Unknown;
    };
    let Some(text) = hint.and_then(|s| serde_json::from_str::<String>(s).ok()) else {
        return Decision::Unknown;
    };
    let normalized = text.to_ascii_lowercase().replace('=', " = ");
    let mut keys = BTreeMap::new();
    let mut reverse = BTreeMap::new();
    let tokens: Vec<_> = normalized
        .split(|c: char| !c.is_ascii_alphanumeric() && c != '=')
        .filter(|s| !s.is_empty())
        .collect();
    for (i, &token) in tokens.iter().enumerate() {
        if token != "=" {
            continue;
        }
        let Some(n) = i
            .checked_sub(1)
            .and_then(|p| tokens[p].parse::<usize>().ok())
        else {
            return Decision::Unknown;
        };
        let Some(r) = tokens.get(i + 1).and_then(|s| rank(s)) else {
            return Decision::Unknown;
        };
        if n > 9 || keys.insert(n, r).is_some() || reverse.insert(r, n).is_some() {
            return Decision::Unknown;
        }
    }
    match (keys.get(&cur), reverse.get(&goal)) {
        (Some(&v), Some(_)) if v <= goal => Decision::Keep,
        (Some(_), Some(&n)) => Decision::Edit(n.to_string()),
        _ => Decision::Unknown,
    }
}
fn decide(mode: Mode, k: &str, v: &str, hint: Option<&str>) -> Decision {
    use Decision::*;
    if mode == Mode::Legacy {
        return desired(k, v).map_or(Ignore, |s| Edit(s.into()));
    }
    let perf = mode == Mode::Performance;
    match k {
        "Max Visible Vehicles" | "Visible Vehicles" => cap(v, if perf { 8 } else { 10 }, 255),
        "Extra Visible Vehicles" => cap(v, if perf { 5 } else { 15 }, 255),
        "Garage Car Detail" => match v.parse::<f64>() {
            Ok(x) if (0.0..=0.01).contains(&x) => Keep,
            Ok(x) if x > 0.01 && x <= 1.0 => Edit("0.01".into()),
            _ => Unknown,
        },
        "Motion Blur" | "Motion blur" => match v {
            "true" => Edit("false".into()),
            "1" => Edit("0".into()),
            "false" | "0" => Keep,
            _ => Unknown,
        },
        "Wind and Crowd Motion" if perf => match v {
            "true" => Edit("false".into()),
            "false" => Keep,
            _ => Unknown,
        },
        "Pitcrew Detail Level" if perf => cap(v, 1, 3),
        "Max Headlights" if perf => cap(v, 2, 255),
        "Special FX" if perf => cap(v, 1, 4),
        "Soft Particles" if perf => cap(v, 0, 2),
        "Opponent Detail" | "Texture Detail" => {
            labelled_level(v, hint, if perf { "low" } else { "medium" })
        }
        "Shadow Quality"
        | "Shadows"
        | "Special Effects"
        | "Post Effects"
        | "Post Processing"
        | "Road Reflection"
        | "Environment Reflection"
        | "Reflection Quality" => labelled_level(v, hint, "low"),
        "Circuit Detail"
        | "Track Detail"
        | "Shadow Detail"
        | "Road Reflections"
        | "Environment Reflections"
            if perf =>
        {
            labelled_level(v, hint, "low")
        }
        _ => Ignore,
    }
}
pub struct Plan {
    pub text: String,
    pub lines: Vec<String>,
    pub report: String,
    pub summary: String,
}
fn splice(s: &str, mut changes: Vec<(usize, usize, String)>) -> R<String> {
    changes.sort_by_key(|x| x.0);
    let mut out = s.to_string();
    for (at, len, new) in changes.into_iter().rev() {
        out.replace_range(at..at + len, &new)
    }
    positions(&out)?;
    Ok(out)
}
// Accept the exact single-precision round-trip of our garage target.
// A tolerance could silently overwrite a different, deliberately selected value.
fn matches_target(key: &str, actual: &str, target: &str) -> bool {
    if actual == target {
        return true;
    }
    key == "Garage Car Detail"
        && target == "0.01"
        && actual
            .parse::<f64>()
            .is_ok_and(|n| n == 0.01_f64 || n == f64::from(0.01_f32))
}
pub fn plan(s: &str, mode: Mode) -> R<Plan> {
    let mut changes = vec![];
    let mut lines = vec![];
    let mut kept = vec![];
    let mut skipped = vec![];
    let fields = positions(s)?;
    let mut found_cars = false;
    for ((section, key), &val) in &fields {
        let hint = fields.get(&(section.clone(), format!("{key}#"))).copied();
        let decision = decide(mode, key, val, hint);
        if matches!(key.as_str(), "Max Visible Vehicles" | "Visible Vehicles") {
            found_cars = true
        }
        let title = if section.is_empty() {
            key.clone()
        } else {
            format!("{section} / {key}")
        };
        match decision {
            Decision::Edit(new) => {
                lines.push(format!("  {title}    {val} -> {new}"));
                changes.push((val.as_ptr() as usize - s.as_ptr() as usize, val.len(), new));
            }
            Decision::Keep => {
                let shown = if key == "Garage Car Detail" && matches_target(key, val, "0.01") {
                    "0.01"
                } else {
                    val
                };
                kept.push(format!("  {title}    {shown}"))
            }
            Decision::Unknown => {
                let value = if val.parse::<i32>().is_ok() {
                    val
                } else {
                    "unrecognized format"
                };
                let why = if val.parse::<u32>().is_ok() {
                    if hint.is_some() {
                        "level mapping unclear"
                    } else {
                        "level mapping missing"
                    }
                } else {
                    "unsupported value"
                };
                skipped.push(format!("  {title}    {value}    ({why})"));
            }
            Decision::Ignore => (),
        }
    }
    let status = if !lines.is_empty() {
        "Ready for review"
    } else if kept.is_empty() {
        "No supported values found. Profile NOT verified."
    } else {
        "No edits needed for the recognized values. Skipped fields were not assessed."
    };
    let summary = format!(
        "Preview {mode:?}   |   {} changes   |   {} within limits   |   {} skipped\r\n{status}",
        lines.len(),
        kept.len(),
        skipped.len()
    );
    let mut report = summary.clone();
    if !found_cars {
        report.push_str("\r\nVisible Vehicles not found. Check Settings > Display in LMU.")
    }
    for (name, group) in [
        ("PROPOSED", &lines),
        ("SKIPPED - inspect in the game menu", &skipped),
        ("ALREADY WITHIN LIMITS", &kept),
    ] {
        if !group.is_empty() {
            report += &format!("\r\n\r\n{name}\r\n{}", group.join("\r\n"));
        }
    }
    report.push_str("\r\n\r\nOther fields and missing keys are untouched. For GPU load, test lower shadows, reflections and AA in Display.");
    Ok(Plan {
        text: splice(s, changes)?,
        lines,
        report,
        summary,
    })
}
pub struct RestoreCheck {
    pub text: String,
    pub applied: usize,
    pub original: usize,
}
pub fn revert(current: &str, before: &str, mode: Mode) -> R<String> {
    Ok(check_restore(current, before, mode)?.text)
}
pub fn check_restore(current: &str, before: &str, mode: Mode) -> R<RestoreCheck> {
    let mut original = 0;

    let old = positions(before)?;
    let now = positions(current)?;
    let mut edits = vec![];
    for (key, &v) in &old {
        let hint = old.get(&(key.0.clone(), format!("{}#", key.1))).copied();
        if let Decision::Edit(new) = decide(mode, &key.1, v, hint) {
            match now.get(key) {
                Some(actual) if *actual == v => original += 1,
                Some(actual) if matches_target(&key.1, actual, &new) => edits.push((
                    actual.as_ptr() as usize - current.as_ptr() as usize,
                    actual.len(),
                    v.to_string(),
                )),
                _ => {
                    return Err(format!(
                        "Conflict in {}. The game or user changed this setting. Backup retained.",
                        key.1
                    ))
                }
            }
        }
    }
    let applied = edits.len();
    Ok(RestoreCheck {
        text: splice(current, edits)?,
        applied,
        original,
    })
}
pub fn verify_sample() -> R<()> {
    let raw="\u{feff}{\r\n \"Graphic Options\":{\"Garage Car Detail\":0.1000,\"Max Visible Vehicles\":26,\"Motion blur\":true},\"Other\":{ \"FFB\": 0.653 } }\r\n";
    let p = plan(raw, Mode::Race)?;
    if p.lines.len() != 3
        || !plan(&p.text, Mode::Race)?.lines.is_empty()
        || revert(&p.text, raw, Mode::Race)? != raw
    {
        return Err("JSON verification failed".into());
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bytes() {
        verify_sample().unwrap()
    }
    #[test]
    fn scope() {
        for s in [
            r#"{"Controller":{"Motion Blur":1},"Shadow Quality":4,"Motion blur#":"detail"}"#,
            r#"{"Motion blur":"1","Garage Car Detail":0.0,"Max Visible Vehicles":6}"#,
            r#"{"Garage Car Detail":2,"Unknown":1,"Gear":[{"Max Visible Vehicles":25}]}"#,
        ] {
            assert_eq!(plan(s, Mode::Race).unwrap().text, s)
        }
    }
    #[test]
    fn reject() {
        for s in [
            r#"{"Max Visible Vehicles":20,"Max Visible Vehicles":15}"#,
            r#"{"Graphic Options":{"a":1,"a":2}}"#,
            "null",
            "{}[]",
            "not json",
        ] {
            assert!(plan(s, Mode::Race).is_err())
        }
    }
    #[test]
    fn merge() {
        let s = r#"{"Motion blur":1,"FFB":0.72}"#;
        assert_eq!(
            revert(r#"{"Motion blur":0,"FFB":0.89}"#, s, Mode::Race).unwrap(),
            r#"{"Motion blur":1,"FFB":0.89}"#
        );
        assert!(revert(r#"{"Motion blur":2}"#, s, Mode::Race).is_err());
    }
    #[test]
    fn text_levels() {
        let p=plan(r#"{"Graphics":{"Shadow Quality":"High","Post Effects":"Medium","Texture Detail":"Ultra","Extra Visible Vehicles":105}}"#,Mode::Race).unwrap();
        assert_eq!(p.lines.len(), 4);
        assert!(p.text.contains("15"));
        assert!(p.text.contains("Low"));
    }

    #[test]
    fn distinction() {
        let no = plan(r#"{"Graphic Options":{"Shadows":3}}"#, Mode::Performance).unwrap();
        assert!(no.summary.contains("NOT verified"));
        assert!(no.report.contains("SKIPPED"));
        let ok = plan(r#"{"Max Visible Vehicles":6}"#, Mode::Race).unwrap();
        assert!(ok.summary.contains("1 within limits"));
        assert!(!ok.summary.contains("NOT verified"));
    }
    #[test]
    fn performance_round_trip() {
        let s = r#"{"Graphic Options":{"Max Visible Vehicles":10,"Max Headlights":12,"Extra Visible Vehicles":15,"Special FX":4,"Wind and Crowd Motion":true,"Soft Particles":2,"Pitcrew Detail Level":3,"Shadows":3,"Shadows#":"Level: 0=Off 1=Low, 2=Medium 3=High","Load Opponent Cockpits":true},"Controls":{"Special FX":3},"Record Replays":true}"#;
        let p = plan(s, Mode::Performance).unwrap();
        assert_eq!(p.lines.len(), 8);
        assert!(p.text.contains(r#""Shadows":1"#));
        assert!(p.text.contains(r#""Load Opponent Cockpits":true"#));
        assert!(plan(&p.text, Mode::Performance).unwrap().lines.is_empty());
        assert_eq!(revert(&p.text, s, Mode::Performance).unwrap(), s);
    }
    #[test]
    fn legacy_rollback_ignores_new_keys() {
        let old = r#"{"Special FX":4,"Max Visible Vehicles":15,"Max Headlights":10}"#;
        let p = plan(old, Mode::Legacy).unwrap();
        assert_eq!(p.lines.len(), 1);
        let now = p.text.replace("4", "3");
        assert_eq!(
            revert(&now, old, Mode::Legacy).unwrap(),
            old.replace("4", "3")
        );
    }
    #[test]
    fn unknown_enum_or_ambiguous_hint() {
        for hint in [
            "0=Low 1=Low 3=High",
            "1=Low 3=High 3=Ultra",
            "1=Low",
            "No labels",
        ] {
            let s = format!(r#"{{"Graphics":{{"Shadows":3,"Shadows#":"{hint}"}}}}"#);
            assert_eq!(plan(&s, Mode::Performance).unwrap().text, s);
        }
    }

    #[test]
    fn garage_float_after_game_save() {
        let before = r#"{"Graphic Options":{"Garage Car Detail":0.50},"Other":1}"#;
        let stored = f64::from(0.01_f32).to_string();
        let saved = plan(before, Mode::Race)
            .unwrap()
            .text
            .replace("0.01", &stored)
            .replace(r#""Other":1"#, r#""Other":2"#);
        assert_eq!(
            revert(&saved, before, Mode::Race).unwrap(),
            before.replace(r#""Other":1"#, r#""Other":2"#)
        );
    }

    #[test]
    fn exact_garage_target_only() {
        let old = r#"{"Garage Car Detail":0.2}"#;
        for mode in [Mode::Legacy, Mode::Race, Mode::Performance] {
            for repr in ["1e-2", "0.010000", &f64::from(0.01_f32).to_string()] {
                let s = format!(r#"{{"Garage Car Detail":{repr}}}"#);
                assert_eq!(revert(&s, old, mode).unwrap(), old);
            }
            for other in [
                "0.00999",
                "0.0099999999",
                "0.010000001",
                "null",
                r#""0.01""#,
            ] {
                let s = format!(r#"{{"Garage Car Detail":{other}}}"#);
                assert!(revert(&s, old, mode).is_err());
            }
        }
        assert!(revert(r#"{"Motion blur":0.0}"#, r#"{"Motion blur":1}"#, Mode::Race).is_err());
    }
    #[test]
    fn separate_coverage_from_backup() {
        let s = r#"{"Graphic Options":{"Texture Detail":1,"Opponent Detail":0,"Motion blur":0,"Max Visible Vehicles":9,"Garage Car Detail":0.01,"Shadows":1,"Shadows#":"0=Off 1=Low 2=High"}}"#;
        let p = plan(s, Mode::Race).unwrap();
        assert_eq!(p.text, s);
        assert!(p
            .summary
            .contains("0 changes   |   4 within limits   |   2 skipped"));
        assert_eq!(p.report.matches("level mapping missing").count(), 2);
        let old = s
            .replace("0.01", "0.4")
            .replace("Vehicles\":9", "Vehicles\":18");
        let applied = plan(&old, Mode::Race).unwrap().text;
        let a = check_restore(&applied, &old, Mode::Race).unwrap();
        assert_eq!((a.applied, a.original), (2, 0));
        let b = check_restore(&old, &old, Mode::Race).unwrap();
        assert_eq!((b.applied, b.original), (0, 2));
    }
}
