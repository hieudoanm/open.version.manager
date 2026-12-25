use crate::tool::Tool;
use anyhow::{Context, Result, anyhow};
use std::env;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub struct Layout {
    root: PathBuf,
}

impl Layout {
    pub fn discover() -> Result<Self> {
        if let Some(root) = env::var_os("OVM_DIR") {
            return Ok(Self::new(PathBuf::from(root)));
        }
        let home = env::var_os("HOME")
            .or_else(|| env::var_os("USERPROFILE"))
            .ok_or_else(|| anyhow!("set OVM_DIR or HOME before using ovm"))?;
        Ok(Self::new(Path::new(&home).join(".ovm")))
    }

    pub fn new(root: PathBuf) -> Self {
        Self { root }
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn ensure(&self) -> Result<()> {
        for path in [
            self.root.clone(),
            self.versions_root(),
            self.downloads_dir(),
            self.shims_dir(),
            self.bin_dir(),
            self.tooling_dir(),
            self.rustup_home(),
            self.cargo_home(),
        ] {
            fs::create_dir_all(&path)
                .with_context(|| format!("failed to create {}", path.display()))?;
        }
        Ok(())
    }

    pub fn versions_root(&self) -> PathBuf {
        self.root.join("versions")
    }

    pub fn tool_versions_dir(&self, tool: Tool) -> PathBuf {
        self.versions_root().join(tool.as_str())
    }

    pub fn version_dir(&self, tool: Tool, version: &str) -> PathBuf {
        self.tool_versions_dir(tool).join(version)
    }

    pub fn downloads_dir(&self) -> PathBuf {
        self.root.join("downloads")
    }

    pub fn shims_dir(&self) -> PathBuf {
        self.root.join("shims")
    }

    pub fn bin_dir(&self) -> PathBuf {
        self.root.join("bin")
    }

    pub fn tooling_dir(&self) -> PathBuf {
        self.root.join("tooling")
    }

    pub fn rustup_home(&self) -> PathBuf {
        self.root.join("rustup-home")
    }

    pub fn cargo_home(&self) -> PathBuf {
        self.root.join("cargo-home")
    }

    pub fn rustup_bin(&self) -> PathBuf {
        self.cargo_home().join("bin").join("rustup")
    }

    pub fn state_path(&self) -> PathBuf {
        self.root.join("current.json")
    }

    pub fn aliases_path(&self) -> PathBuf {
        self.root.join("aliases.json")
    }
}
