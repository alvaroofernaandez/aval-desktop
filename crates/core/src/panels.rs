//! Pins: references the person keeps in the "Fijados" bar (#16).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PinKind {
    Link,
    Line,
    Row,
    Table,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pin {
    pub kind: PinKind,
    pub label: String,
    pub path: Option<String>,
    pub line: Option<u32>,
}

impl Pin {
    pub fn link(label: &str, path: &str, line: u32) -> Pin {
        Pin {
            kind: PinKind::Link,
            label: label.into(),
            path: Some(path.into()),
            line: Some(line),
        }
    }
    pub fn line(label: &str) -> Pin {
        Pin {
            kind: PinKind::Line,
            label: label.into(),
            path: None,
            line: None,
        }
    }
    pub fn row(label: &str) -> Pin {
        Pin {
            kind: PinKind::Row,
            label: label.into(),
            path: None,
            line: None,
        }
    }
    pub fn table(label: &str) -> Pin {
        Pin {
            kind: PinKind::Table,
            label: label.into(),
            path: None,
            line: None,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pins {
    #[serde(default)]
    roots: BTreeMap<String, Vec<Pin>>,
}

pub struct Loaded {
    pub pins: Pins,
    pub invalid: Option<String>,
}

impl Pins {
    /// Pins `pin` under repo `root`; false when it is already there.
    pub fn add(&mut self, root: &str, pin: Pin) -> bool {
        let list = self.roots.entry(root.to_string()).or_default();
        if list
            .iter()
            .any(|p| p.kind == pin.kind && p.label == pin.label)
        {
            return false;
        }
        list.push(pin);
        true
    }

    /// "Quitar": false when there was no such pin.
    pub fn remove(&mut self, root: &str, kind: PinKind, label: &str) -> bool {
        let Some(list) = self.roots.get_mut(root) else {
            return false;
        };
        let before = list.len();
        list.retain(|p| !(p.kind == kind && p.label == label));
        let removed = list.len() != before;
        if list.is_empty() {
            self.roots.remove(root);
        }
        removed
    }

    /// The pins of `root`, oldest first.
    pub fn list(&self, root: &str) -> &[Pin] {
        self.roots.get(root).map_or(&[], Vec::as_slice)
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).unwrap_or_default()
    }

    /// `None` is a missing file. An invalid one gives no pins and says why, so
    /// the app leaves the file as it is.
    pub fn from_json(text: Option<&str>) -> Loaded {
        let Some(text) = text else {
            return Loaded {
                pins: Pins::default(),
                invalid: None,
            };
        };
        match serde_json::from_str::<Pins>(text) {
            Ok(pins) => Loaded {
                pins,
                invalid: None,
            },
            Err(why) => Loaded {
                pins: Pins::default(),
                invalid: Some(why.to_string()),
            },
        }
    }
}
