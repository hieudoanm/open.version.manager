use std::collections::BTreeMap;

use serde::Deserialize;

/// How a plugin obtains and installs a tool.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PluginKind {
    /// Download a prebuilt archive from a URL template.
    Download { url_template: String },
    /// Build from source (e.g. `cargo install`, `go install`).
    Source { command: Vec<String> },
    /// System package manager delegation.
    System,
}

/// A plugin describes how to list, install and locate versions of one tool.
#[derive(Clone, Debug)]
pub struct Plugin {
    pub name: String,
    /// Executable names this plugin provides (shims are created per name).
    pub executables: Vec<String>,
    pub kind: PluginKind,
    /// Latest known version, updated by `ovm outdated`/registry refresh.
    pub latest: Option<String>,
    /// URL template with `{version}` for listing/installing releases.
    pub versions_url: Option<String>,
}

impl Plugin {
    pub fn provides(&self, tool: &str) -> bool {
        self.name == tool || self.executables.iter().any(|e| e == tool)
    }
}

/// Registry of builtin plugins plus user-defined ones from
/// `~/.ovm/plugins/*.toml`.
#[derive(Clone, Debug, Default)]
pub struct Registry {
    plugins: BTreeMap<String, Plugin>,
}

/// Schema for `~/.ovm/plugins/<name>.toml` custom plugins.
#[derive(Clone, Debug, Deserialize)]
#[serde(default)]
pub struct PluginFile {
    pub name: String,
    pub executables: Vec<String>,
    pub kind: String,
    pub url_template: Option<String>,
    pub command: Vec<String>,
    pub versions_url: Option<String>,
    pub latest: Option<String>,
}

impl Default for PluginFile {
    fn default() -> Self {
        Self {
            name: String::new(),
            executables: Vec::new(),
            kind: "download".to_string(),
            url_template: None,
            command: Vec::new(),
            versions_url: None,
            latest: None,
        }
    }
}

impl Registry {
    /// Builtin plugins for the most common dev runtimes.
    pub fn builtin() -> Self {
        let mut registry = Self::default();
        let entries: &[(&str, &[&str], &str)] = &[
            (
                "node",
                &["node", "npm", "npx", "corepack", "pnpm", "yarn"],
                "https://nodejs.org/dist/v{version}/",
            ),
            (
                "python",
                &["python", "python3", "pip", "pip3"],
                "https://www.python.org/",
            ),
            ("go", &["go", "gofmt"], "https://go.dev/dl/"),
            (
                "rust",
                &["cargo", "rustc", "rustfmt", "rustdoc"],
                "https://static.rust-lang.org/dist/",
            ),
            ("java", &["java", "javac"], "https://adoptium.net/"),
            (
                "kotlin",
                &["kotlin", "kotlinc"],
                "https://github.com/JetBrains/kotlin/releases",
            ),
            ("swift", &["swift", "swiftc"], "https://www.swift.org/"),
            (
                "bun",
                &["bun", "bunx"],
                "https://github.com/oven-sh/bun/releases",
            ),
            (
                "deno",
                &["deno"],
                "https://github.com/denoland/deno/releases",
            ),
            (
                "ruby",
                &[
                    "ruby", "gem", "irb", "erb", "rake", "rdoc", "ri", "bundle", "bundler",
                ],
                "https://www.ruby-lang.org/",
            ),
            (
                "uv",
                &["uv", "uvx"],
                "https://github.com/astral-sh/uv/releases",
            ),
            (
                "gradle",
                &["gradle"],
                "https://services.gradle.org/versions/all",
            ),
            (
                "android-sdk",
                &["sdkmanager", "avdmanager"],
                "https://dl.google.com/android/repository/repository2-1.xml",
            ),
            (
                "dotnet",
                &["dotnet"],
                "https://builds.dotnet.microsoft.com/dotnet/release-metadata/releases-index.json",
            ),
            (
                "android-ndk",
                &["ndk-build", "ndk-gdb"],
                "https://dl.google.com/android/repository/repository2-1.xml",
            ),
        ];
        for (name, exes, versions_url) in entries {
            registry.plugins.insert(
                (*name).to_string(),
                Plugin {
                    name: (*name).to_string(),
                    executables: exes.iter().map(|s| s.to_string()).collect(),
                    kind: PluginKind::Download {
                        url_template: (*versions_url).to_string(),
                    },
                    latest: None,
                    versions_url: Some((*versions_url).to_string()),
                },
            );
        }
        registry
    }

    /// Load custom plugins from `<plugins_dir>/*.toml`.
    pub fn load_dir(plugins_dir: &std::path::Path) -> Result<Self, PluginError> {
        let mut registry = Self::builtin();
        let entries = match std::fs::read_dir(plugins_dir) {
            Ok(e) => e,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(registry),
            Err(e) => return Err(PluginError::Io(e)),
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|s| s.to_str()) != Some("toml") {
                continue;
            }
            let text = std::fs::read_to_string(&path)?;
            let file: PluginFile = toml::from_str(&text)?;
            if file.name.is_empty() {
                continue;
            }
            let kind = match file.kind.as_str() {
                "source" => PluginKind::Source {
                    command: file.command.clone(),
                },
                "system" => PluginKind::System,
                _ => PluginKind::Download {
                    url_template: file.url_template.clone().unwrap_or_default(),
                },
            };
            registry.plugins.insert(
                file.name.clone(),
                Plugin {
                    name: file.name,
                    executables: file.executables,
                    kind,
                    latest: file.latest,
                    versions_url: file.versions_url,
                },
            );
        }
        Ok(registry)
    }

    pub fn get(&self, name: &str) -> Option<&Plugin> {
        self.plugins.get(name)
    }

    /// Find the plugin that provides an executable or tool name.
    pub fn find(&self, tool: &str) -> Option<&Plugin> {
        self.plugins
            .values()
            .find(|p| p.name == tool || p.executables.iter().any(|e| e == tool))
    }

    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.plugins.keys().map(String::as_str)
    }
}

#[derive(Debug, thiserror::Error)]
pub enum PluginError {
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
    #[error("toml error: {0}")]
    Toml(#[from] toml::de::Error),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builtin_registry_covers_runtimes() {
        let registry = Registry::builtin();
        assert!(registry.find("node").is_some());
        assert!(registry.find("npm").is_some());
        assert!(
            registry
                .find("pnpm")
                .is_some_and(|plugin| plugin.name == "node")
        );
        assert!(
            registry
                .find("yarn")
                .is_some_and(|plugin| plugin.name == "node")
        );
        assert!(registry.find("cargo").is_some());
        assert!(registry.find("nonexistent").is_none());
    }

    #[test]
    fn loads_custom_plugin() {
        let dir = std::env::temp_dir().join(format!("ovm-plug-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("deno.toml"),
            "name = \"deno\"\nexecutables = [\"deno\"]\nkind = \"download\"\nurl_template = \"https://deno.land/{version}\"\n",
        )
        .unwrap();
        let registry = Registry::load_dir(&dir).unwrap();
        let deno = registry.get("deno").unwrap();
        assert!(deno.provides("deno"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
