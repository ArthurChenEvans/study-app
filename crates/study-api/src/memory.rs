//! R230: your own mnemonic systems (0–9, 00–99 or 000–999 keys, one image or person, action
//! and object each) and memory palaces (palaces hold rooms, rooms hold loci in walking order).
//! Notes to read, not reviews: nothing here is scheduled. Kept as one JSON value in the synced
//! settings, like appearance, so sync and backups carry it with no new tables.

use std::collections::HashSet;

use serde::{Deserialize, Serialize};

use crate::{ApiError, ApiResult, App};

const KEY: &str = "memory";
const MAX_BYTES: usize = 2_000_000;
const MAX_TEXT: usize = 2_000;

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq, Default)]
pub struct MemoryNotes {
    pub systems: Vec<MnemonicSystem>,
    pub palaces: Vec<Palace>,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct MnemonicSystem {
    pub id: String,
    pub name: String,
    /// How many digits a key has: 1 (0–9), 2 (00–99) or 3 (000–999).
    pub digits: u8,
    /// "single" (one image a key) or "pao" (person, action and object).
    pub mode: String,
    #[serde(default)]
    pub rule: String,
    #[serde(default)]
    pub entries: Vec<SystemEntry>,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct SystemEntry {
    pub key: String,
    /// The image, or the person in a PAO system.
    pub person: String,
    #[serde(default)]
    pub action: String,
    #[serde(default)]
    pub object: String,
    #[serde(default)]
    pub why: String,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct Palace {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub rooms: Vec<Room>,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct Room {
    pub id: String,
    pub name: String,
    /// "free" (spots you pick) or "grid54" (6 faces of 9 squares).
    pub layout: String,
    #[serde(default)]
    pub loci: Vec<Locus>,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct Locus {
    pub spot: String,
    #[serde(default)]
    pub scene: String,
    #[serde(default)]
    pub means: String,
}

fn long(text: &str) -> bool {
    text.chars().count() > MAX_TEXT
}

fn check(notes: &MemoryNotes) -> Result<(), String> {
    let mut ids = HashSet::new();
    for system in &notes.systems {
        if system.name.trim().is_empty() {
            return Err("a system needs a name".into());
        }
        if !(1..=3).contains(&system.digits) {
            return Err(format!("{} needs keys of 1, 2 or 3 digits", system.name));
        }
        if system.mode != "single" && system.mode != "pao" {
            return Err(format!("{} must be one image a key or person, action and object", system.name));
        }
        if !ids.insert(system.id.clone()) || system.id.is_empty() {
            return Err("two systems share an id".into());
        }
        let mut keys = HashSet::new();
        for entry in &system.entries {
            let digits_only = entry.key.chars().all(|c| c.is_ascii_digit());
            if entry.key.len() != system.digits as usize || !digits_only {
                return Err(format!("{} in {} isn't a {}-digit key", entry.key, system.name, system.digits));
            }
            if !keys.insert(entry.key.clone()) {
                return Err(format!("{} is in {} twice", entry.key, system.name));
            }
            if [&entry.person, &entry.action, &entry.object, &entry.why].iter().any(|text| long(text)) {
                return Err(format!("the text for {} in {} is too long", entry.key, system.name));
            }
        }
        if long(&system.name) || long(&system.rule) {
            return Err(format!("{}'s name or rule is too long", system.name));
        }
    }
    for palace in &notes.palaces {
        if palace.name.trim().is_empty() {
            return Err("a palace needs a name".into());
        }
        if !ids.insert(palace.id.clone()) || palace.id.is_empty() {
            return Err("two palaces share an id".into());
        }
        for room in &palace.rooms {
            if room.name.trim().is_empty() {
                return Err(format!("a room in {} needs a name", palace.name));
            }
            if room.layout != "free" && room.layout != "grid54" {
                return Err(format!("{} needs a free or grid layout", room.name));
            }
            if !ids.insert(room.id.clone()) || room.id.is_empty() {
                return Err("two rooms share an id".into());
            }
            if room.loci.iter().any(|locus| long(&locus.spot) || long(&locus.scene) || long(&locus.means)) {
                return Err(format!("a locus in {} is too long", room.name));
            }
        }
    }
    Ok(())
}

impl App {
    /// Your systems and palaces, empty until you add one.
    pub fn memory_notes(&self) -> ApiResult<MemoryNotes> {
        Ok(self.store.setting_value(KEY)?.and_then(|json| serde_json::from_str(&json).ok()).unwrap_or_default())
    }

    pub fn set_memory_notes(&mut self, notes: MemoryNotes) -> ApiResult<()> {
        check(&notes).map_err(ApiError::new)?;
        let json = serde_json::to_string(&notes).map_err(ApiError::new)?;
        if json.len() > MAX_BYTES {
            return Err(ApiError::new("that's too much to keep in one go, split it into fewer palaces or systems"));
        }
        Ok(self.store.set_setting_value(KEY, &json)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn anime() -> MnemonicSystem {
        MnemonicSystem {
            id: "s1".into(),
            name: "Anime digits".into(),
            digits: 1,
            mode: "pao".into(),
            rule: "Japanese reading".into(),
            entries: vec![SystemEntry { key: "1".into(), person: "Ichigo".into(), action: "cutting a strawberry".into(), object: String::new(), why: "ichi".into() }],
        }
    }

    fn home() -> Palace {
        Palace { id: "p1".into(), name: "Home".into(), rooms: vec![Room { id: "r1".into(), name: "Bedroom".into(), layout: "free".into(), loci: vec![Locus { spot: "Door".into(), scene: "Ichigo bouncing on clouds".into(), means: "126".into() }] }] }
    }

    // memory.feature: systems and palaces are kept and come back as they were
    #[test]
    fn keeps_systems_and_palaces() {
        let mut app = App::with_seed(study_store::Store::in_memory().unwrap(), 7);
        assert_eq!(app.memory_notes().unwrap(), MemoryNotes::default());
        let notes = MemoryNotes { systems: vec![anime()], palaces: vec![home()] };
        app.set_memory_notes(notes.clone()).unwrap();
        assert_eq!(app.memory_notes().unwrap(), notes);
    }

    // memory.feature: a key must have the system's number of digits, once
    #[test]
    fn refuses_bad_keys() {
        let mut app = App::with_seed(study_store::Store::in_memory().unwrap(), 7);
        let mut system = anime();
        system.entries.push(SystemEntry { key: "12".into(), person: "x".into(), action: String::new(), object: String::new(), why: String::new() });
        assert!(app.set_memory_notes(MemoryNotes { systems: vec![system], palaces: vec![] }).is_err());
        let mut twice = anime();
        twice.entries.push(twice.entries[0].clone());
        assert!(app.set_memory_notes(MemoryNotes { systems: vec![twice], palaces: vec![] }).is_err());
        let mut wide = anime();
        wide.digits = 4;
        assert!(app.set_memory_notes(MemoryNotes { systems: vec![wide], palaces: vec![] }).is_err());
    }

    #[test]
    fn refuses_unnamed_palaces_and_odd_layouts() {
        let mut app = App::with_seed(study_store::Store::in_memory().unwrap(), 7);
        let mut palace = home();
        palace.name = " ".into();
        assert!(app.set_memory_notes(MemoryNotes { systems: vec![], palaces: vec![palace] }).is_err());
        let mut odd = home();
        odd.rooms[0].layout = "spiral".into();
        assert!(app.set_memory_notes(MemoryNotes { systems: vec![], palaces: vec![odd] }).is_err());
    }
}
