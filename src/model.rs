//the incident has been promoted
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, fs, path::PathBuf};
#[derive(Default, Serialize, Deserialize, Clone, Debug)]
#[serde(default, rename_all = "camelCase")]
pub struct Event {
    pub t: u64,
    #[serde(rename = "type")]
    pub kind: String,
    pub x: i32,
    pub y: i32,
    pub dx: i32,
    pub dy: i32,
    pub button: i32,
    pub wheel: i32,
    pub vk: u16,
    pub scan_code: u16,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub extended: Option<bool>,
    pub key: Option<String>,
}
#[derive(Default, Serialize, Deserialize, Clone)]
pub struct Pos {
    pub x: i32,
    pub y: i32,
}
#[derive(Default, Serialize, Deserialize, Clone)]
#[serde(default, rename_all = "camelCase")]
pub struct Doc {
    pub format: String,
    pub app: String,
    pub created_utc: String,
    pub recording_screen: serde_json::Value,
    pub start_mouse: Option<Pos>,
    pub recording_ms: u64,
    pub events: Vec<Event>,
}
impl Doc {
    pub fn duration(&self) -> u64 {
        self.recording_ms.max(self.events.last().map_or(0, |e| e.t))
    }
    pub fn valid(&self) -> bool {
        (self.format == "clear-macro v1" || self.format.is_empty())
            && self.duration() <= 604800000
            && self.events.windows(2).all(|w| w[0].t <= w[1].t)
            && self.events.iter().all(|e| match e.kind.as_str() {
                "mouse_move" | "mouse_wheel" => true,
                "mouse_down" | "mouse_up" => (1..=5).contains(&e.button),
                "key_down" | "key_up" => (1..255).contains(&e.vk),
                _ => false,
            })
    }
}
pub const ACTIONS: [&str; 6] = ["record", "play", "stop", "click", "save", "load"];
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Debug)]
#[serde(rename_all = "PascalCase")]
pub struct Hot {
    pub key: u32,
    pub native_modifiers: u32,
}
impl Hot {
    pub fn label(self) -> String {
        let mut s = String::new();
        for (m, k) in [(2, "Ctrl+"), (1, "Alt+"), (4, "Shift+")] {
            if self.native_modifiers & m != 0 {
                s.push_str(k)
            }
        }
        s + &key_name(self.key)
    }
}
pub fn key_name(k: u32) -> String {
    match k {
        112..=135 => format!("F{}", k - 111),
        48..=57 | 65..=90 => (k as u8 as char).to_string(),
        187 => "=".into(),
        189 => "-".into(),
        8 => "Backspace".into(),
        9 => "Tab".into(),
        16 => "Shift".into(),
        17 => "Ctrl".into(),
        18 => "Alt".into(),
        33..=40 => [
            "Page Up",
            "Page Down",
            "End",
            "Home",
            "Left",
            "Up",
            "Right",
            "Down",
        ][(k - 33) as usize]
            .into(),
        45 => "Insert".into(),
        46 => "Delete".into(),
        32 => "Space".into(),
        13 => "Enter".into(),
        27 => "Esc".into(),
        _ => format!("VK{k}"),
    }
}
#[derive(Serialize, Deserialize, Clone)]
#[serde(default, rename_all = "PascalCase")]
pub struct Settings {
    pub hotkeys: BTreeMap<String, Hot>,
    pub click_interval_ms: u64,
    pub click_button: i32,
    pub experimental_design: bool,
    pub compact_mode: bool,
    pub show_events_table: bool,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            hotkeys: ACTIONS
                .into_iter()
                .zip(
                    [(118, 0), (119, 0), (121, 0), (81, 1), (187, 6), (79, 6)].map(
                        |(key, native_modifiers)| Hot {
                            key,
                            native_modifiers,
                        },
                    ),
                )
                .map(|(k, v)| (k.to_owned(), v))
                .collect(),
            click_interval_ms: 10,
            click_button: 1,
            experimental_design: false,
            compact_mode: false,
            show_events_table: true,
        }
    }
}
impl Settings {
    pub fn window_height(&self) -> f32 {
        if self.experimental_design { 680. } else { 580. }
    }

    fn dir() -> PathBuf {
        PathBuf::from(std::env::var_os("APPDATA").unwrap_or_default()).join("Relay")
    }
    pub fn load() -> Self {
        let mut cfg: Self = ["rust-settings.json", "settings.json"]
            .iter()
            .find_map(|p| serde_json::from_slice(&fs::read(Self::dir().join(p)).ok()?).ok())
            .unwrap_or_default();
        for (k, v) in Self::default().hotkeys {
            cfg.hotkeys.entry(k).or_insert(v);
        }
        cfg.click_button = cfg.click_button.clamp(1, 3);
        cfg.click_interval_ms = cfg.click_interval_ms.clamp(1, 60000);
        cfg
    }
    pub fn save(&self) -> std::io::Result<()> {
        fs::create_dir_all(Self::dir())?;
        atomic_write(
            Self::dir().join("rust-settings.json"),
            serde_json::to_vec_pretty(self)?,
        )
    }
}
pub fn atomic_write(path: impl AsRef<std::path::Path>, bytes: Vec<u8>) -> std::io::Result<()> {
    use std::io::Write;
    let path = path.as_ref();
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(std::path::Path::new("."));
    let mut tmp = tempfile::NamedTempFile::new_in(parent)?;
    tmp.write_all(&bytes)?;
    tmp.as_file().sync_all()?;
    tmp.persist(path).map_err(|e| e.error)?;
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn atomic_replace() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("macro.json");
        atomic_write(&path, b"original".to_vec()).unwrap();
        atomic_write(&path, b"new".to_vec()).unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"new");
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
    }
    #[test]
    fn legacy() {
        let d:Doc=serde_json::from_str(r#"{"format":"clear-macro v1","events":[{"type":"key_down","vk":65,"scanCode":30},{"t":31,"type":"key_up","vk":65}]}"#).unwrap();
        assert!(d.valid());
        assert_eq!(d.duration(), 31);
        assert_eq!(d.events[0].scan_code, 30);
        let restored: Doc = serde_json::from_slice(&serde_json::to_vec(&d).unwrap()).unwrap();
        assert_eq!(restored.events[0].scan_code, 30);
        assert_eq!(restored.events[0].extended, None);
        assert!(restored.valid());
    }
    #[test]
    fn reject_invalid() {
        let mut d = Doc::default();
        d.events.push(Event {
            kind: "mouse_down".into(),
            button: 7,
            ..Default::default()
        });
        assert!(!d.valid());
        d.events[0].button = 1;
        d.events[0].t = 5;
        d.events.push(Event {
            kind: "mouse_move".into(),
            ..Default::default()
        });
        assert!(!d.valid())
    }
}

#[test]
fn design_preference_is_opt_in_and_round_trips() {
    let mut settings: Settings = serde_json::from_str(r#"{"CompactMode":true}"#).unwrap();
    assert!(!settings.experimental_design);
    settings.experimental_design = true;
    let restored: Settings =
        serde_json::from_slice(&serde_json::to_vec(&settings).unwrap()).unwrap();
    assert!(restored.experimental_design && restored.compact_mode);
}
