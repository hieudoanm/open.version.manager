use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// User-level defaults written by `ovm use` to `~/.ovm/config.toml`.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct UserConfig {
    /// tool name → version requirement (e.g. `node = "22"`).
    pub tools: BTreeMap<String, String>,
    /// tool name → alias name → version requirement.
    pub aliases: BTreeMap<String, BTreeMap<String, String>>,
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

    pub fn set_alias(&mut self, tool: &str, name: &str, req: &str) {
        self.aliases
            .entry(tool.to_string())
            .or_default()
            .insert(name.to_string(), req.to_string());
    }

    pub fn get_alias(&self, tool: &str, name: &str) -> Option<&str> {
        self.aliases
            .get(tool)
            .and_then(|aliases| aliases.get(name))
            .map(String::as_str)
    }

    pub fn remove_alias(&mut self, tool: &str, name: &str) -> bool {
        self.aliases
            .get_mut(tool)
            .is_some_and(|aliases| aliases.remove(name).is_some())
    }

    pub fn aliases_for(&self, tool: &str) -> impl Iterator<Item = (&str, &str)> {
        self.aliases.get(tool).into_iter().flat_map(|aliases| {
            aliases
                .iter()
                .map(|(name, req)| (name.as_str(), req.as_str()))
        })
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
    /// Search `dir` and its ancestors for pins, merging per-tool: the nearest
    /// pin *for each tool* wins, so a tool-specific file in a subdirectory
    /// (e.g. `.nvmrc`) does not shadow another tool's pin higher up (e.g. a
    /// root `rust-toolchain.toml`). Within one directory the precedence is
    /// `.ovm.toml` > `.tool-versions` > runtime-specific files.
    pub fn discover(dir: &Path) -> Result<Self, ConfigError> {
        let mut pins: Vec<Pin> = Vec::new();
        let mut first_path = None;
        for ancestor in dir.ancestors() {
            let level = {
                let toml_path = ancestor.join(".ovm.toml");
                let tv_path = ancestor.join(".tool-versions");
                // Merge every pin source in one directory per-tool, highest
                // precedence first: `.ovm.toml` > `.tool-versions` >
                // runtime-specific files. An `.ovm.toml` that pins only some
                // tools must not shadow other tools' runtime-file pins.
                let mut merged = ProjectConfig::default();
                let mut sources: Vec<ProjectConfig> = Vec::new();
                if toml_path.is_file() {
                    sources.push(Self::load_toml(&toml_path)?);
                }
                if tv_path.is_file() {
                    sources.push(Self::load_tool_versions(&tv_path)?);
                }
                if let Some(runtime) = Self::load_runtime_version_files(ancestor)? {
                    sources.push(runtime);
                }
                for source in sources {
                    let source_path = source.path.clone();
                    for pin in source.pins {
                        if merged.pins.iter().any(|existing| existing.tool == pin.tool) {
                            continue;
                        }
                        if merged.path.is_none() {
                            merged.path = source_path.clone();
                        }
                        merged.pins.push(pin);
                    }
                }
                merged
            };
            for pin in level.pins {
                if pins.iter().any(|existing| existing.tool == pin.tool) {
                    continue;
                }
                if first_path.is_none() {
                    first_path = level.path.clone();
                }
                pins.push(pin);
            }
        }
        Ok(Self {
            pins,
            path: first_path,
        })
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

    fn load_runtime_version_files(dir: &Path) -> Result<Option<Self>, ConfigError> {
        let files: &[(&str, &str)] = &[
            (".nvmrc", "node"),
            (".node-version", "node"),
            (".python-version", "python"),
            (".go-version", "go"),
            ("go.mod", "go"),
            (".rust-toolchain", "rust"),
            ("rust-toolchain.toml", "rust"),
        ];
        let mut pins = Vec::new();
        let mut first_path = None;
        for (file_name, tool) in files {
            let path = dir.join(file_name);
            if !path.is_file() {
                continue;
            }
            let text = std::fs::read_to_string(&path)?;
            let req = if *file_name == "rust-toolchain.toml" {
                parse_rust_toolchain_toml(&text)
            } else if *file_name == "go.mod" {
                parse_go_mod(&text)
            } else {
                text.lines()
                    .map(str::trim)
                    .find(|line| !line.is_empty() && !line.starts_with('#'))
                    .map(ToOwned::to_owned)
            };
            if let Some(req) = req {
                if pins.iter().any(|pin: &Pin| pin.tool == *tool) {
                    continue;
                }
                let req = req
                    .trim_start_matches('v')
                    .trim_start_matches("go")
                    .trim_start_matches("python-")
                    .replace("lts/*", "lts");
                if first_path.is_none() {
                    first_path = Some(path);
                }
                pins.push(Pin {
                    tool: (*tool).to_string(),
                    req,
                });
            }
        }
        if pins.is_empty() {
            Ok(None)
        } else {
            Ok(Some(Self {
                pins,
                path: first_path,
            }))
        }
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

/// Extract the Go version requirement from `go.mod`: an explicit
/// `toolchain goX.Y.Z` directive wins over the `go 1.X` language directive,
/// matching how the Go toolchain itself selects versions.
fn parse_go_mod(text: &str) -> Option<String> {
    let mut language = None;
    for line in text.lines() {
        let mut tokens = line.split_whitespace();
        match tokens.next() {
            Some("toolchain") => {
                if let Some(version) = tokens.next() {
                    return Some(version.trim_start_matches("go").to_owned());
                }
            }
            Some("go") if language.is_none() => {
                language = tokens.next().map(ToOwned::to_owned);
            }
            _ => {}
        }
    }
    language
}

fn parse_rust_toolchain_toml(text: &str) -> Option<String> {
    parse_rust_toolchain_spec(text).channel
}

/// Full `[toolchain]` spec from a `rust-toolchain.toml`: channel plus the
/// components and targets rustup itself would provision for the project.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RustToolchainSpec {
    pub channel: Option<String>,
    pub components: Vec<String>,
    pub targets: Vec<String>,
}

pub fn parse_rust_toolchain_spec(text: &str) -> RustToolchainSpec {
    #[derive(Deserialize, Default)]
    struct File {
        #[serde(default)]
        toolchain: Toolchain,
    }
    #[derive(Deserialize, Default)]
    struct Toolchain {
        channel: Option<String>,
        #[serde(default)]
        components: Vec<String>,
        #[serde(default)]
        targets: Vec<String>,
    }
    let Ok(file) = toml::from_str::<File>(text) else {
        return RustToolchainSpec::default();
    };
    RustToolchainSpec {
        channel: file.toolchain.channel,
        components: file.toolchain.components,
        targets: file.toolchain.targets,
    }
}

/// Nearest `rust-toolchain.toml` spec walking up from `dir`, if any.
pub fn discover_rust_toolchain_spec(dir: &Path) -> Option<RustToolchainSpec> {
    for ancestor in dir.ancestors() {
        let path = ancestor.join("rust-toolchain.toml");
        if path.is_file() {
            let text = std::fs::read_to_string(path).ok()?;
            return Some(parse_rust_toolchain_spec(&text));
        }
    }
    None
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
    fn rust_toolchain_spec_parses_channel_components_targets() {
        let spec = parse_rust_toolchain_spec(
            r#"
[toolchain]
channel = "1.101.0"
components = ["rustfmt", "clippy"]
targets = ["wasm32-unknown-unknown", "wasm32-wasip2"]
"#,
        );
        assert_eq!(spec.channel.as_deref(), Some("1.101.0"));
        assert_eq!(spec.components, vec!["rustfmt", "clippy"]);
        assert_eq!(
            spec.targets,
            vec!["wasm32-unknown-unknown", "wasm32-wasip2"]
        );
    }

    #[test]
    fn rust_toolchain_spec_tolerates_missing_sections_and_garbage() {
        let spec = parse_rust_toolchain_spec("[toolchain]\nchannel = \"stable\"");
        assert_eq!(spec.channel.as_deref(), Some("stable"));
        assert!(spec.components.is_empty());
        assert!(spec.targets.is_empty());
        assert_eq!(
            parse_rust_toolchain_spec("not toml at all"),
            RustToolchainSpec::default()
        );
    }

    #[test]
    fn discover_merges_pins_per_tool_across_ancestors() {
        let dir = std::env::temp_dir().join(format!("ovm-merge-{}", std::process::id()));
        let nested = dir.join("packages/extensions/editors/vscode");
        std::fs::create_dir_all(&nested).unwrap();
        // Root pins rust; the nested directory pins only node. Resolution for
        // rust from the nested directory must still see the root pin.
        std::fs::write(
            dir.join("rust-toolchain.toml"),
            "[toolchain]\nchannel = \"1.101.0\"\n",
        )
        .unwrap();
        std::fs::write(nested.join(".nvmrc"), "22\n").unwrap();
        let config = ProjectConfig::discover(&nested).unwrap();
        assert_eq!(config.get("rust"), Some("1.101.0"));
        assert_eq!(config.get("node"), Some("22"));
        // A nearer pin for the same tool still wins.
        std::fs::write(dir.join(".nvmrc"), "20\n").unwrap();
        let config = ProjectConfig::discover(&nested).unwrap();
        assert_eq!(config.get("node"), Some("22"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn discover_merges_pin_sources_per_tool_within_one_directory() {
        let dir = std::env::temp_dir().join(format!("ovm-samedir-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        // `.ovm.toml` pins only uv; rust-toolchain.toml pins rust in the same
        // directory. The `.ovm.toml` must not shadow the rust pin.
        std::fs::write(dir.join(".ovm.toml"), "[tools]\nuv = \"0.14.0\"\n").unwrap();
        std::fs::write(
            dir.join("rust-toolchain.toml"),
            "[toolchain]\nchannel = \"1.101.0\"\n",
        )
        .unwrap();
        let config = ProjectConfig::discover(&dir).unwrap();
        assert_eq!(config.get("uv"), Some("0.14.0"));
        assert_eq!(config.get("rust"), Some("1.101.0"));
        // But `.ovm.toml` still wins per-tool over a runtime file.
        std::fs::write(dir.join(".nvmrc"), "22\n").unwrap();
        std::fs::write(
            dir.join(".ovm.toml"),
            "[tools]\nuv = \"0.14.0\"\nnode = \"20\"\n",
        )
        .unwrap();
        let config = ProjectConfig::discover(&dir).unwrap();
        assert_eq!(config.get("node"), Some("20"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn user_config_roundtrip() {
        let dir = std::env::temp_dir().join(format!("ovm-test-{}", std::process::id()));
        let path = dir.join("config.toml");
        let mut cfg = UserConfig::default();
        cfg.set("node", "22");
        cfg.save(&path).unwrap();
        cfg.set_alias("node", "work", "22.14.0");
        cfg.save(&path).unwrap();
        let loaded = UserConfig::load(&path).unwrap();
        assert_eq!(loaded.get("node"), Some("22"));
        assert_eq!(loaded.get_alias("node", "work"), Some("22.14.0"));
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

    #[test]
    fn go_mod_is_a_project_pin() {
        let dir = std::env::temp_dir().join(format!("ovm-gomod-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("sub")).unwrap();
        std::fs::write(dir.join("go.mod"), "module example.com/x\n\ngo 1.27\n").unwrap();
        let config = ProjectConfig::discover(&dir.join("sub")).unwrap();
        let pin = config.pins.iter().find(|p| p.tool == "go").expect("go pin");
        assert_eq!(pin.req, "1.27");
        // a toolchain directive is more precise and wins
        std::fs::write(
            dir.join("go.mod"),
            "module example.com/x\n\ngo 1.27\n\ntoolchain go1.27.5\n",
        )
        .unwrap();
        let config = ProjectConfig::discover(&dir).unwrap();
        let pin = config.pins.iter().find(|p| p.tool == "go").expect("go pin");
        assert_eq!(pin.req, "1.27.5");
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn runtime_version_files_are_project_pins() {
        let dir = std::env::temp_dir().join(format!("ovm-nvmrc-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("sub")).unwrap();
        std::fs::write(dir.join(".nvmrc"), "v22\n").unwrap();
        std::fs::write(dir.join(".python-version"), "3.12\n").unwrap();
        std::fs::write(dir.join(".go-version"), "go1.23\n").unwrap();
        std::fs::write(
            dir.join("rust-toolchain.toml"),
            "[toolchain]\nchannel = \"stable\"\n",
        )
        .unwrap();
        let cfg = ProjectConfig::discover(&dir.join("sub")).unwrap();
        assert_eq!(cfg.get("node"), Some("22"));
        assert_eq!(cfg.get("python"), Some("3.12"));
        assert_eq!(cfg.get("go"), Some("1.23"));
        assert_eq!(cfg.get("rust"), Some("stable"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
