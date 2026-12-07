use std::fs;
use std::net::Ipv4Addr;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

pub const DEFAULT_FAVORITES: [i32; 4] = [11, 12, 14, 6];

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SavedBulb {
    pub ip: String,
    pub name: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CustomColor {
    pub id: i32,
    pub name: String,
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Config {
    pub bulbs: Vec<SavedBulb>,
    pub active_ip: Option<String>,
    pub custom_colors: Vec<CustomColor>,
    pub favorite_ids: Vec<i32>,
    pub language: String,
    pub theme: String,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            bulbs: Vec::new(),
            active_ip: None,
            custom_colors: Vec::new(),
            favorite_ids: DEFAULT_FAVORITES.to_vec(),
            language: "en".into(),
            theme: "dark".into(),
        }
    }
}

pub fn app_dir() -> PathBuf {
    let base = dirs::data_dir().unwrap_or_else(|| PathBuf::from("."));
    let dir = base.join("lumen");
    let _ = fs::create_dir_all(&dir);
    dir
}

pub fn config_path() -> PathBuf {
    app_dir().join("config.json")
}

pub fn load(path: &Path) -> Config {
    let Ok(raw) = fs::read_to_string(path) else {
        return Config::default();
    };
    let Ok(mut cfg) = serde_json::from_str::<Config>(&raw) else {
        return Config::default();
    };
    cfg.language = "en".into();
    if cfg.theme != "light" {
        cfg.theme = "dark".into();
    }
    if cfg.favorite_ids.is_empty() {
        cfg.favorite_ids = DEFAULT_FAVORITES.to_vec();
    }
    cfg.bulbs.retain(|bulb| bulb.ip.parse::<Ipv4Addr>().is_ok());
    cfg
}

pub fn save(path: &Path, cfg: &Config) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|err| err.to_string())?;
    }
    let raw = serde_json::to_string_pretty(cfg).map_err(|err| err.to_string())?;
    fs::write(path, raw).map_err(|err| err.to_string())
}

pub fn next_color_id(colors: &[CustomColor]) -> i32 {
    colors.iter().map(|color| color.id).max().unwrap_or(999) + 1
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_config() {
        let dir = std::env::temp_dir().join(format!("lumen-test-{}", std::process::id()));
        let _ = fs::create_dir_all(&dir);
        let path = dir.join("config.json");
        let mut cfg = Config::default();
        cfg.bulbs.push(SavedBulb {
            ip: "192.168.1.20".into(),
            name: "Desk".into(),
        });
        cfg.language = "en".into();
        cfg.theme = "light".into();
        save(&path, &cfg).unwrap();
        let loaded = load(&path);
        assert_eq!(loaded.bulbs[0].name, "Desk");
        assert_eq!(loaded.language, "en");
        assert_eq!(loaded.theme, "light");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn corrupt_config_falls_back() {
        let dir = std::env::temp_dir().join(format!("lumen-bad-{}", std::process::id()));
        let _ = fs::create_dir_all(&dir);
        let path = dir.join("config.json");
        fs::write(&path, "{not json").unwrap();
        let loaded = load(&path);
        assert!(loaded.bulbs.is_empty());
        assert_eq!(loaded.favorite_ids, DEFAULT_FAVORITES);
        let _ = fs::remove_dir_all(&dir);
    }
}
