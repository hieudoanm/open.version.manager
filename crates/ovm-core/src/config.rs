use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// User-level defaults written by `ovm use` to `~/.ovm/config.toml`.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct UserConfig {
    /// tool name → version requirement (e.g. `node = "22"`).
    pub tools: BTreeMap<String, String>,
}

impl UserConfig {
    pub fn load(path: &Path) -> Result<Self, ConfigError> {
        if !path.exists() {
            return Ok(Self::default());
        }
        let text = std::fs::read_to_string(path)?;
        Ok(toml::from_str(&text)?)
    }

    pub fn save(&self, path: &Path) -> Result<(), ConfigError> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(path, toml::to_string_pretty(self)?)?;
        Ok(())
    }

    pub fn set(&mut self, tool: &str, req: &str) {
        self.tools.insert(tool.to_string(), req.to_string());
    }

    pub fn get(&self, tool: &str) -> Option<&str> {
        self.tools.get(tool).map(String::as_str)
    }
}

/// A single pin: tool name + version requirement.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pin {
    pub tool: String,
    pub req: String,
}

/// Project-level pins. Parsed from `.ovm.toml` (`[tools]` table) or the
/// asdf-compatible `.tool-versions` file (`<tool> <version>` per line).
#[derive(Clone, Debug, Default)]
pub struct ProjectConfig {
    pub pins: Vec<Pin>,
    pub path: Option<PathBuf>,
}

impl ProjectConfig {
    /// Search `dir` and its ancestors for `.ovm.toml` then `.tool-versions`;
    /// the nearest file wins (matching mise/asdf walk-up semantics).
    pub fn discover(dir: &Path) -> Result<Self, ConfigError> {
        for ancestor in dir.ancestors() {
            let toml_path = ancestor.join(".ovm.toml");
            if toml_path.is_file() {
                return Self::load_toml(&toml_path);
            }
            let tv_path = ancestor.join(".tool-versions");
            if tv_path.is_file() {
                return Self::load_tool_versions(&tv_path);
            }
        }
        Ok(Self::default())
    }

    fn load_toml(path: &Path) -> Result<Self, ConfigError> {
        #[derive(Deserialize)]
        struct File {
            #[serde(default)]
            tools: BTreeMap<String, toml::Value>,
        }
        let text = std::fs::read_to_string(path)?;
        let file: File = toml::from_str(&text)?;
        let pins = file
            .tools
            .into_iter()
            .map(|(tool, value)| Pin {
                req: match value {
                    toml::Value::String(s) => s,
                    other => other.to_string(),
                },
                tool,
            })
            .collect();
        Ok(Self {
            pins,
            path: Some(path.to_path_buf()),
        })
    }

    fn load_tool_versions(path: &Path) -> Result<Self, ConfigError> {
        let text = std::fs::read_to_string(path)?;
        let mut pins = Vec::new();
        for line in text.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let mut parts = line.split_whitespace();
            if let (Some(tool), Some(req)) = (parts.next(), parts.next()) {
                pins.push(Pin {
                    tool: tool.to_string(),
                    req: req.trim_start_matches('v').to_string(),
                });
            }
        }
        Ok(Self {
            pins,
            path: Some(path.to_path_buf()),
        })
    }

    pub fn get(&self, tool: &str) -> Option<&str> {
        self.pins
            .iter()
            .find(|p| p.tool == tool)
            .map(|p| p.req.as_str())
    }
}

#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
    #[error("toml error: {0}")]
    Toml(#[from] toml::de::Error),
    #[error("toml serialize error: {0}")]
    TomlSer(#[from] toml::ser::Error),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn user_config_roundtrip() {
        let dir = std::env::temp_dir().join(format!("ovm-test-{}", std::process::id()));
        let path = dir.join("config.toml");
        let mut cfg = UserConfig::default();
        cfg.set("node", "22");
        cfg.save(&path).unwrap();
        let loaded = UserConfig::load(&path).unwrap();
        assert_eq!(loaded.get("node"), Some("22"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn project_tool_versions_parsing() {
        let dir = std::env::temp_dir().join(format!("ovm-tv-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join(".tool-versions"),
            "nodejs 22.14.0\npython 3.13.1 # comment\n\n",
        )
        .unwrap();
        let cfg = ProjectConfig::discover(&dir).unwrap();
        assert_eq!(cfg.get("nodejs"), Some("22.14.0"));
        assert_eq!(cfg.get("python"), Some("3.13.1"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn project_toml_parsing() {
        let dir = std::env::temp_dir().join(format!("ovm-toml-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("sub")).unwrap();
        std::fs::write(
            dir.join(".ovm.toml"),
            "[tools]\nnode = \"22\"\npython = \"~3.13\"\n",
        )
        .unwrap();
        let cfg = ProjectConfig::discover(&dir.join("sub")).unwrap();
        assert_eq!(cfg.get("node"), Some("22"));
        assert_eq!(cfg.get("python"), Some("~3.13"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
