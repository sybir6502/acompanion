//! What the program remembers between runs (`~/.config/acompanion/config.json`).

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Config {
    /// The musician's name, shown in the recorder.
    #[serde(default)]
    pub name: String,
    /// Channels sent: 1 (a microphone) or 2.
    #[serde(default = "one")]
    pub channels: usize,
    /// The recorder's project joined last: joined again by itself when it is found.
    #[serde(default)]
    pub last_session: Option<String>,
}

fn one() -> usize {
    1
}

impl Default for Config {
    fn default() -> Config {
        Config {
            name: String::new(),
            channels: 1,
            last_session: None,
        }
    }
}

impl Config {
    fn path() -> Option<PathBuf> {
        let base = std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .or_else(|| {
                std::env::var_os("HOME")
                    .map(PathBuf::from)
                    .filter(|p| p.is_absolute())
                    .map(|h| h.join(".config"))
            })?;
        Some(base.join("acompanion").join("config.json"))
    }

    /// The saved configuration, or the defaults; the name defaults to the computer's.
    pub fn load() -> Config {
        let mut c: Config = Config::path()
            .and_then(|p| std::fs::read_to_string(p).ok())
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default();
        c.channels = c.channels.clamp(1, 2);
        if c.name.trim().is_empty() {
            c.name = host_name();
        }
        c
    }

    /// Saves the configuration; the program works on without it.
    pub fn save(&self) {
        let Some(path) = Config::path() else {
            return;
        };
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        if let Ok(text) = serde_json::to_string_pretty(self) {
            let _ = std::fs::write(path, text);
        }
    }
}

fn host_name() -> String {
    std::fs::read_to_string("/proc/sys/kernel/hostname")
        .map(|s| s.trim().to_string())
        .ok()
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "muzyk".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_and_odd_values_get_defaults() {
        let c: Config = serde_json::from_str("{}").unwrap();
        assert_eq!(c.channels, 1);
        assert_eq!(c.last_session, None);
        let c: Config =
            serde_json::from_str(r#"{"name":"Ania","channels":2,"last_session":"Próba"}"#).unwrap();
        assert_eq!(c.channels, 2);
        assert_eq!(c.last_session.as_deref(), Some("Próba"));
        let json = serde_json::to_string(&c).unwrap();
        assert_eq!(serde_json::from_str::<Config>(&json).unwrap(), c);
    }
}
