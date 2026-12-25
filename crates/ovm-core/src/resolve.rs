use std::path::Path;

use crate::config::{ProjectConfig, UserConfig};
use crate::paths::OpenVmPaths;
use crate::plugin::Registry;
use crate::version::Version;

/// Where a resolved version requirement came from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ResolutionSource {
    /// `.ovm.toml` / `.tool-versions` in the project tree.
    Project,
    /// `~/.ovm/config.toml` user defaults.
    User,
    /// The exact version was already selected (e.g. by `ovm exec`).
    Explicit,
}

/// A resolved tool version plus its provenance.
#[derive(Clone, Debug)]
pub struct Resolution {
    pub tool: String,
    /// The requirement string that was resolved (`22`, `>=20`, `22.14.0`, ...).
    pub req: String,
    /// The concrete installed/candidate version string.
    pub version: String,
    pub source: ResolutionSource,
}

/// Resolve `tool`'s active version for `cwd`.
///
/// Order: project pin → user default → error. When `available` lists the
/// installed versions for the tool, the highest version satisfying the
/// requirement is chosen; otherwise the requirement string itself is
/// returned as the candidate (e.g. `latest` or an exact version).
pub fn resolve(
    paths: &OpenVmPaths,
    registry: &Registry,
    tool: &str,
    cwd: &Path,
    available: &[String],
) -> Result<Resolution, ResolveError> {
    let plugin_tool = registry
        .find(tool)
        .map(|p| p.name.clone())
        .unwrap_or_else(|| tool.to_string());

    let project = ProjectConfig::discover(cwd)?;
    if let Some(req) = project.get(&plugin_tool).or_else(|| project.get(tool)) {
        return Ok(pick(tool, req, available, ResolutionSource::Project));
    }

    let user = UserConfig::load(&paths.config_file())?;
    if let Some(req) = user.get(&plugin_tool).or_else(|| user.get(tool)) {
        return Ok(pick(tool, req, available, ResolutionSource::User));
    }

    Err(ResolveError::Unpinned(tool.to_string()))
}

fn pick(tool: &str, req: &str, available: &[String], source: ResolutionSource) -> Resolution {
    let req = req.trim().trim_start_matches('v').to_string();
    // Exact pins and `latest` resolve to themselves.
    if req == "latest" || req.contains('/') || Version::parse(&req).is_err() {
        return Resolution {
            tool: tool.to_string(),
            version: req.clone(),
            req,
            source,
        };
    }
    let best = available
        .iter()
        .filter_map(|v| Version::parse(v).ok().map(|p| (p, v.clone())))
        .filter(|(v, _)| v.satisfies(&req))
        .max_by(|a, b| a.0.cmp(&b.0));
    let version = best.map(|(_, raw)| raw).unwrap_or_else(|| req.clone());
    Resolution {
        tool: tool.to_string(),
        req,
        version,
        source,
    }
}

#[derive(Debug, thiserror::Error)]
pub enum ResolveError {
    #[error("no version pinned for `{0}` — run `ovm use {0} <version>` or add it to .ovm.toml")]
    Unpinned(String),
    #[error("config error: {0}")]
    Config(#[from] crate::config::ConfigError),
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::paths::OpenVmPaths;
    use std::path::PathBuf;

    fn tmpdir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("ovm-res-{}-{}", tag, std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn project_pin_wins_over_user() {
        let root = tmpdir("proj");
        let paths = OpenVmPaths {
            root: root.join("home"),
        };
        std::fs::create_dir_all(paths.root.join("installs/node")).unwrap();
        let mut user = UserConfig::default();
        user.set("node", "20");
        user.save(&paths.config_file()).unwrap();

        let proj = root.join("proj");
        std::fs::create_dir_all(&proj).unwrap();
        std::fs::write(proj.join(".tool-versions"), "node 22.14.0\n").unwrap();

        let available = vec![
            "20.18.1".to_string(),
            "22.14.0".to_string(),
            "22.15.0".to_string(),
        ];
        let res = resolve(&paths, &Registry::builtin(), "node", &proj, &available).unwrap();
        // Exact pin 22.14.0 wins; requirement-line "22" would pick 22.15.0.
        assert_eq!(res.version, "22.14.0");
        assert_eq!(res.source, ResolutionSource::Project);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn user_default_used_without_project_pin() {
        let root = tmpdir("user");
        let paths = OpenVmPaths {
            root: root.join("home"),
        };
        let mut user = UserConfig::default();
        user.set("node", "22");
        user.save(&paths.config_file()).unwrap();

        let available = vec![
            "20.18.1".to_string(),
            "22.14.0".to_string(),
            "22.15.0".to_string(),
        ];
        let res = resolve(&paths, &Registry::builtin(), "node", &root, &available).unwrap();
        assert_eq!(res.version, "22.15.0");
        assert_eq!(res.source, ResolutionSource::User);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn unpinned_tool_errors() {
        let root = tmpdir("none");
        let paths = OpenVmPaths {
            root: root.join("home"),
        };
        let err = resolve(&paths, &Registry::builtin(), "node", &root, &[]).unwrap_err();
        assert!(matches!(err, ResolveError::Unpinned(_)));
        let _ = std::fs::remove_dir_all(&root);
    }
}
