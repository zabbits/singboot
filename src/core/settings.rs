use serde::{Deserialize, Serialize};
use std::{
    env, fs, io,
    path::{Path, PathBuf},
};

#[cfg(target_os = "windows")]
const DEFAULT_SING_BOX_PATH: &str = r"C:\Apps\sing-box\sing-box.exe";
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
const DEFAULT_SING_BOX_PATH: &str = "/opt/homebrew/bin/sing-box";
#[cfg(all(target_os = "macos", not(target_arch = "aarch64")))]
const DEFAULT_SING_BOX_PATH: &str = "/usr/local/bin/sing-box";
#[cfg(all(not(target_os = "windows"), not(target_os = "macos")))]
const DEFAULT_SING_BOX_PATH: &str = "/usr/bin/sing-box";

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AppTheme {
    #[default]
    Dark,
    Light,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PersistedSettings {
    #[serde(default = "default_sing_box_path")]
    pub sing_box_path: String,
    #[serde(default = "default_config_path")]
    pub config_path: String,
    #[serde(default = "default_data_dir")]
    pub data_dir: String,
    #[serde(default)]
    pub theme: AppTheme,
}

impl Default for PersistedSettings {
    fn default() -> Self {
        Self {
            sing_box_path: default_sing_box_path(),
            config_path: default_config_path(),
            data_dir: default_data_dir(),
            theme: AppTheme::Dark,
        }
    }
}

fn default_sing_box_path() -> String {
    DEFAULT_SING_BOX_PATH.to_owned()
}

#[cfg(target_os = "windows")]
fn default_config_path() -> String {
    r"C:\Apps\sing-box\config.json".to_owned()
}

#[cfg(target_os = "macos")]
fn default_config_path() -> String {
    home_path(&[".config", "singboot", "config.json"])
}

#[cfg(all(not(target_os = "windows"), not(target_os = "macos")))]
fn default_config_path() -> String {
    home_path(&[".config", "singboot", "config.json"])
}

#[cfg(target_os = "windows")]
fn default_data_dir() -> String {
    env::var("LOCALAPPDATA")
        .map(|dir| {
            PathBuf::from(dir)
                .join("singboot")
                .join("data")
                .display()
                .to_string()
        })
        .unwrap_or_else(|_| r"C:\Apps\sing-box\data".to_owned())
}

#[cfg(target_os = "macos")]
fn default_data_dir() -> String {
    home_path(&["Library", "Application Support", "singboot", "data"])
}

#[cfg(all(not(target_os = "windows"), not(target_os = "macos")))]
fn default_data_dir() -> String {
    home_path(&[".local", "share", "singboot", "data"])
}

#[cfg(not(target_os = "windows"))]
fn home_path(parts: &[&str]) -> String {
    let mut path = env::var("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("."));
    for part in parts {
        path.push(part);
    }
    path.display().to_string()
}

impl PersistedSettings {
    pub fn load() -> Self {
        Self::load_from(&settings_path()).unwrap_or_default()
    }

    pub fn load_from(path: &Path) -> io::Result<Self> {
        let bytes = fs::read(path)?;
        serde_json::from_slice(&bytes)
            .map_err(|err| io::Error::new(io::ErrorKind::InvalidData, err))
    }

    pub fn save(&self) -> io::Result<()> {
        self.save_to(&settings_path())
    }

    pub fn save_to(&self, path: &Path) -> io::Result<()> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }

        let json = serde_json::to_vec_pretty(self).map_err(io::Error::other)?;
        fs::write(path, json)
    }
}

pub fn settings_path() -> PathBuf {
    if let Ok(dir) = env::var("SINGBOOT_CONFIG_DIR") {
        return PathBuf::from(dir).join("settings.json");
    }

    if let Ok(appdata) = env::var("APPDATA") {
        return PathBuf::from(appdata)
            .join("singboot")
            .join("settings.json");
    }

    if let Ok(home) = env::var("HOME") {
        return PathBuf::from(home)
            .join(".config")
            .join("singboot")
            .join("settings.json");
    }

    PathBuf::from("settings.json")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_paths_match_platform_reference() {
        let settings = PersistedSettings::default();
        assert_eq!(settings.sing_box_path, default_sing_box_path());
        assert_eq!(settings.config_path, default_config_path());
        assert_eq!(settings.data_dir, default_data_dir());
        assert_eq!(settings.theme, AppTheme::Dark);
    }

    #[test]
    fn saves_and_loads_settings() {
        let path = env::temp_dir().join(format!("singboot-settings-{}.json", std::process::id()));
        let settings = PersistedSettings {
            sing_box_path: r"C:\tools\sing-box.exe".to_owned(),
            config_path: r"C:\tools\config.json".to_owned(),
            data_dir: r"C:\tools\data".to_owned(),
            theme: AppTheme::Light,
        };

        settings.save_to(&path).unwrap();
        assert_eq!(PersistedSettings::load_from(&path).unwrap(), settings);

        let _ = fs::remove_file(path);
    }

    #[test]
    fn missing_fields_use_platform_defaults() {
        let settings: PersistedSettings = serde_json::from_str("{}").unwrap();

        assert_eq!(settings.sing_box_path, default_sing_box_path());
        assert_eq!(settings.config_path, default_config_path());
        assert_eq!(settings.data_dir, default_data_dir());
        assert_eq!(settings.theme, AppTheme::Dark);
    }
}
