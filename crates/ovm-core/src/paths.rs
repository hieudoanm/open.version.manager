use std::path::PathBuf;

/// Filesystem layout for OpenVM state.
///
/// Root is `$OVM_HOME` when set, otherwise `~/.ovm` (or the platform
/// equivalent via `dirs`).
#[derive(Clone, Debug)]
pub struct OpenVmPaths {
    pub root: PathBuf,
}

impl OpenVmPaths {
    pub fn discover() -> Self {
        let root = std::env::var_os("OVM_HOME")
            .map(PathBuf::from)
            .or_else(|| dirs::home_dir().map(|h| h.join(".ovm")))
            .unwrap_or_else(|| PathBuf::from(".ovm"));
        Self { root }
    }

    pub fn config_file(&self) -> PathBuf {
        self.root.join("config.toml")
    }

    pub fn lock_file(&self, dir: &std::path::Path) -> PathBuf {
        dir.join("ovm.lock")
    }

    pub fn installs_dir(&self) -> PathBuf {
        self.root.join("installs")
    }

    pub fn install_dir(&self, tool: &str, version: &str) -> PathBuf {
        self.installs_dir().join(tool).join(version)
    }

    pub fn bin_dir(&self, tool: &str, version: &str) -> PathBuf {
        self.install_dir(tool, version).join("bin")
    }

    pub fn shim_path(&self, tool: &str) -> PathBuf {
        self.root.join("shims").join(tool)
    }

    pub fn shims_dir(&self) -> PathBuf {
        self.root.join("shims")
    }

    pub fn cache_dir(&self) -> PathBuf {
        self.root.join("cache")
    }

    pub fn plugins_dir(&self) -> PathBuf {
        self.root.join("plugins")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn derives_layout() {
        let paths = OpenVmPaths {
            root: PathBuf::from("/tmp/ovm"),
        };
        assert_eq!(paths.config_file(), PathBuf::from("/tmp/ovm/config.toml"));
        assert_eq!(
            paths.install_dir("node", "22.14.0"),
            PathBuf::from("/tmp/ovm/installs/node/22.14.0")
        );
        assert_eq!(
            paths.bin_dir("node", "22.14.0"),
            PathBuf::from("/tmp/ovm/installs/node/22.14.0/bin")
        );
        assert_eq!(
            paths.shim_path("node"),
            PathBuf::from("/tmp/ovm/shims/node")
        );
    }
}
