//! Preset registry — loads and manages sound presets from JSON files.
//!
//! Presets are JSON data files in `presets/{sfx,ui,ambient}/`.

use std::fs;
use std::path::{Path, PathBuf};

use crate::SoundSpec;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PresetCategory {
    Sfx,
    Ui,
    Ambient,
}

impl PresetCategory {
    pub fn as_str(&self) -> &'static str {
        match self {
            PresetCategory::Sfx => "sfx",
            PresetCategory::Ui => "ui",
            PresetCategory::Ambient => "ambient",
        }
    }

    pub fn from_str(s: &str) -> Option<Self> {
        match s.to_lowercase().as_str() {
            "sfx" => Some(PresetCategory::Sfx),
            "ui" => Some(PresetCategory::Ui),
            "ambient" => Some(PresetCategory::Ambient),
            _ => None,
        }
    }
}

/// A loaded preset with its category and source path.
#[derive(Clone, Debug)]
pub struct PresetEntry {
    pub name: String,
    pub category: PresetCategory,
    pub spec: SoundSpec,
    pub source: PathBuf,
}

pub struct PresetRegistry {
    presets: Vec<PresetEntry>,
}

impl PresetRegistry {
    /// Create an empty registry.
    pub fn new() -> Self {
        Self { presets: vec![] }
    }

    /// Load all presets from a directory tree.
    ///
    /// Expected layout: `base/{sfx,ui,ambient}/*.json`
    pub fn load_dir(base: &Path) -> Result<Self, String> {
        let mut registry = Self::new();

        for category in [
            PresetCategory::Sfx,
            PresetCategory::Ui,
            PresetCategory::Ambient,
        ] {
            let dir = base.join(category.as_str());
            if !dir.exists() {
                continue;
            }
            registry.load_category_dir(&dir, category)?;
        }

        Ok(registry)
    }

    fn load_category_dir(&mut self, dir: &Path, category: PresetCategory) -> Result<(), String> {
        let entries =
            fs::read_dir(dir).map_err(|e| format!("read dir {}: {}", dir.display(), e))?;

        for entry in entries {
            let entry = entry.map_err(|e| format!("dir entry: {}", e))?;
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) == Some("json") {
                self.load_file(&path, category)?;
            }
        }
        Ok(())
    }

    fn load_file(&mut self, path: &Path, category: PresetCategory) -> Result<(), String> {
        let content =
            fs::read_to_string(path).map_err(|e| format!("read {}: {}", path.display(), e))?;
        let spec: SoundSpec = serde_json::from_str(&content)
            .map_err(|e| format!("parse {}: {}", path.display(), e))?;

        self.presets.push(PresetEntry {
            name: spec.name.clone(),
            category,
            spec,
            source: path.to_path_buf(),
        });
        Ok(())
    }

    /// Register a single spec by name and category.
    pub fn register(&mut self, name: &str, category: PresetCategory, spec: SoundSpec) {
        self.presets.push(PresetEntry {
            name: name.to_string(),
            category,
            spec,
            source: PathBuf::new(),
        });
    }

    /// Find a preset by name (case-insensitive).
    pub fn get(&self, name: &str) -> Option<&PresetEntry> {
        self.presets
            .iter()
            .find(|p| p.name.eq_ignore_ascii_case(name))
    }

    /// Find a preset by name and category.
    pub fn get_in_category(&self, name: &str, category: PresetCategory) -> Option<&PresetEntry> {
        self.presets
            .iter()
            .find(|p| p.category == category && p.name.eq_ignore_ascii_case(name))
    }

    /// List all presets, optionally filtered by category.
    pub fn list(&self, category: Option<PresetCategory>) -> Vec<&PresetEntry> {
        self.presets
            .iter()
            .filter(|p| category.map_or(true, |c| p.category == c))
            .collect()
    }

    /// List preset names.
    pub fn names(&self) -> Vec<String> {
        self.presets.iter().map(|p| p.name.clone()).collect()
    }

    pub fn len(&self) -> usize {
        self.presets.len()
    }

    pub fn is_empty(&self) -> bool {
        self.presets.is_empty()
    }
}

impl Default for PresetRegistry {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ChannelSpec;
    use soundgen_core::FrequencyAutomation;

    #[test]
    fn test_register_and_get() {
        let mut reg = PresetRegistry::new();
        let spec = SoundSpec {
            name: "test_sound".to_string(),
            duration: 0.1,
            sample_rate: 44100,
            channels: vec![ChannelSpec::Pulse {
                duty: 50,
                frequency: FrequencyAutomation::fixed(440.0),
                envelope: None,
                filter: None,
                vibrato: None,
                volume: 0.5,
                pan: 0.0,
            }],
        };
        reg.register("test_sound", PresetCategory::Sfx, spec);

        assert!(reg.get("test_sound").is_some());
        assert!(reg.get("TEST_SOUND").is_some()); // case-insensitive
        assert!(reg.get("nonexistent").is_none());
    }

    #[test]
    fn test_list_by_category() {
        let mut reg = PresetRegistry::new();
        let make_spec = |name: &str| SoundSpec {
            name: name.to_string(),
            duration: 0.1,
            sample_rate: 44100,
            channels: vec![],
        };
        reg.register("a", PresetCategory::Sfx, make_spec("a"));
        reg.register("b", PresetCategory::Sfx, make_spec("b"));
        reg.register("c", PresetCategory::Ui, make_spec("c"));

        assert_eq!(reg.list(None).len(), 3);
        assert_eq!(reg.list(Some(PresetCategory::Sfx)).len(), 2);
        assert_eq!(reg.list(Some(PresetCategory::Ui)).len(), 1);
        assert_eq!(reg.list(Some(PresetCategory::Ambient)).len(), 0);
    }

    #[test]
    fn test_load_dir() {
        let tmp = std::env::temp_dir().join("soundgen_test_presets");
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(tmp.join("sfx")).unwrap();

        let spec_json = r#"{
            "name": "test_jump",
            "duration": 0.2,
            "channels": [
                { "type": "pulse", "duty": 50, "frequency": { "start": 200, "end": 600 } }
            ]
        }"#;
        std::fs::write(tmp.join("sfx").join("jump.json"), spec_json).unwrap();

        let reg = PresetRegistry::load_dir(&tmp).unwrap();
        assert_eq!(reg.len(), 1);
        assert!(reg.get("test_jump").is_some());

        let _ = std::fs::remove_dir_all(&tmp);
    }
}
