use std::collections::BTreeMap;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::config::ConfigError;

/// `ovm.lock` — records resolved tool versions and their install
/// checksums so `ovm install` reproduces the same environment.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Lockfile {
    pub version: u32,
    /// tool name → locked version + checksum.
    pub tools: BTreeMap<String, LockedTool>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct LockedTool {
    pub version: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub checksum: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
}

impl Lockfile {
    pub fn load(path: &Path) -> Result<Self, ConfigError> {
        if !path.exists() {
            return Ok(Self {
                version: 1,
                ..Self::default()
            });
        }
        let text = std::fs::read_to_string(path)?;
        Ok(toml::from_str(&text)?)
    }

    pub fn save(&self, path: &Path) -> Result<(), ConfigError> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let mut out = self.clone();
        if out.version == 0 {
            out.version = 1;
        }
        std::fs::write(path, toml::to_string_pretty(&out)?)?;
        Ok(())
    }

    pub fn lock(&mut self, tool: &str, version: &str, checksum: Option<String>) {
        self.lock_with_source(tool, version, checksum, None);
    }

    pub fn lock_with_source(
        &mut self,
        tool: &str,
        version: &str,
        checksum: Option<String>,
        url: Option<String>,
    ) {
        self.tools.insert(
            tool.to_string(),
            LockedTool {
                version: version.to_string(),
                checksum,
                url,
            },
        );
    }

    pub fn get(&self, tool: &str) -> Option<&LockedTool> {
        self.tools.get(tool)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lockfile_roundtrip() {
        let dir = std::env::temp_dir().join(format!("ovm-lock-{}", std::process::id()));
        let path = dir.join("ovm.lock");
        let mut lock = Lockfile::default();
        lock.lock("node", "22.14.0", Some("abc123".to_string()));
        lock.save(&path).unwrap();
        let loaded = Lockfile::load(&path).unwrap();
        assert_eq!(loaded.version, 1);
        assert_eq!(loaded.get("node").unwrap().version, "22.14.0");
        assert_eq!(
            loaded.get("node").unwrap().checksum.as_deref(),
            Some("abc123")
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}
