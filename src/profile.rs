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
pub struct Plan {
    pub text: String,
    pub lines: Vec<String>,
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
pub fn plan(s: &str) -> R<Plan> {
    let mut changes = vec![];
    let mut lines = vec![];
    for ((_, key), val) in positions(s)? {
        if let Some(new) = desired(&key, val) {
            changes.push((
                val.as_ptr() as usize - s.as_ptr() as usize,
                val.len(),
                new.to_owned(),
            ));
            lines.push(format!("  {key}   {val} -> {new}"));
        }
    }
    Ok(Plan {
        text: splice(s, changes)?,
        lines,
    })
}
pub fn revert(current: &str, before: &str) -> R<String> {
    let old = positions(before)?;
    let now = positions(current)?;
    let mut edits = vec![];
    for (key, v) in old {
        if let Some(new) = desired(&key.1, v) {
            match now.get(&key) {
                Some(actual) if *actual == v => (),
                Some(actual) if *actual == new => edits.push((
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
    splice(current, edits)
}
pub fn verify_sample() -> R<()> {
    let raw="\u{feff}{\r\n \"Graphic Options\":{\"Garage Car Detail\":0.1000,\"Max Visible Vehicles\":26,\"Motion blur\":true},\"Other\":{ \"FFB\": 0.653 } }\r\n";
    let p = plan(raw)?;
    if p.lines.len() != 3 || !plan(&p.text)?.lines.is_empty() || revert(&p.text, raw)? != raw {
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
            assert_eq!(plan(s).unwrap().text, s)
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
            assert!(plan(s).is_err())
        }
    }
    #[test]
    fn merge() {
        let s = r#"{"Motion blur":1,"FFB":0.72}"#;
        assert_eq!(
            revert(r#"{"Motion blur":0,"FFB":0.89}"#, s).unwrap(),
            r#"{"Motion blur":1,"FFB":0.89}"#
        );
        assert!(revert(r#"{"Motion blur":2}"#, s).is_err());
    }
    #[test]
    fn text_levels() {
        let p=plan(r#"{"Graphics":{"Shadow Quality":"High","Post Effects":"Medium","Texture Detail":"Ultra","Extra Visible Vehicles":105}}"#).unwrap();
        assert_eq!(p.lines.len(), 4);
        assert!(p.text.contains("15"));
        assert!(p.text.contains("Low"));
    }
}
