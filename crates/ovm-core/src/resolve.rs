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
    /// Nothing pinned anywhere; fell back to the highest installed version.
    Installed,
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
    let user = UserConfig::load(&paths.config_file())?;
    if let Some(req) = lookup_project(&project, &plugin_tool, tool) {
        let req = expand_aliases(&user, &plugin_tool, req);
        return Ok(pick(
            &plugin_tool,
            &req,
            available,
            ResolutionSource::Project,
        ));
    }

    if let Some(req) = lookup_user(&user, &plugin_tool, tool) {
        let req = expand_aliases(&user, &plugin_tool, req);
        return Ok(pick(&plugin_tool, &req, available, ResolutionSource::User));
    }

    if let Some(req) = user.get_alias(&plugin_tool, "default") {
        let req = expand_aliases(&user, &plugin_tool, req);
        return Ok(pick(&plugin_tool, &req, available, ResolutionSource::User));
    }

    // Nothing pinned in the project or user config: fall back to the highest
    // installed version. This is what makes `ovm install go@1.27.5` sufficient
    // in CI — no pin file exists in a rust repo, yet the shim must resolve.
    // `Unpinned` is reserved for tools with nothing installed at all.
    if let Some(best) = best_numeric(available, |_| true) {
        return Ok(Resolution {
            tool: plugin_tool,
            req: best.clone(),
            version: best,
            source: ResolutionSource::Installed,
        });
    }

    Err(ResolveError::Unpinned(tool.to_string()))
}

fn expand_aliases(user: &UserConfig, tool: &str, req: &str) -> String {
    let mut resolved = req.trim().to_string();
    for _ in 0..8 {
        let Some(next) = user.get_alias(tool, &resolved) else {
            break;
        };
        if next == resolved {
            break;
        }
        resolved = next.to_string();
    }
    resolved
}

fn lookup_project<'a>(
    project: &'a ProjectConfig,
    plugin_tool: &str,
    tool: &str,
) -> Option<&'a str> {
    std::iter::once(plugin_tool)
        .chain(std::iter::once(tool))
        .chain(tool_aliases(plugin_tool).iter().copied())
        .find_map(|name| project.get(name))
}

fn lookup_user<'a>(user: &'a UserConfig, plugin_tool: &str, tool: &str) -> Option<&'a str> {
    std::iter::once(plugin_tool)
        .chain(std::iter::once(tool))
        .chain(tool_aliases(plugin_tool).iter().copied())
        .find_map(|name| user.get(name))
}

fn tool_aliases(tool: &str) -> &'static [&'static str] {
    match tool {
        "node" => &["nodejs", "node.js"],
        "go" => &["golang"],
        "python" => &["python3", "py"],
        _ => &[],
    }
}

fn best_numeric(available: &[String], predicate: impl Fn(&Version) -> bool) -> Option<String> {
    available
        .iter()
        .filter_map(|raw| Version::parse(raw).ok().map(|parsed| (parsed, raw.clone())))
        .filter(|(version, _)| predicate(version))
        .max_by(|a, b| a.0.cmp(&b.0))
        .map(|(_, raw)| raw)
}

fn pick(tool: &str, req: &str, available: &[String], source: ResolutionSource) -> Resolution {
    let mut req = req.trim().trim_start_matches('v').to_string();
    if tool == "go" {
        req = req.trim_start_matches("go").to_string();
    } else if tool == "python" {
        req = req.trim_start_matches("python-").to_string();
    } else if tool == "node" {
        req = req.replace("lts/*", "lts");
    }
    // Floating channels choose the highest installed numeric version. This is
    // intentionally local-only: core resolution never performs network I/O.
    if matches!(req.as_str(), "latest" | "lts") {
        let best = best_numeric(available, |_| true);
        return Resolution {
            tool: tool.to_string(),
            version: best.unwrap_or_else(|| req.clone()),
            req,
            source,
        };
    }
    // Unparseable names such as Rust's stable/beta/nightly resolve to themselves.
    if req.contains('/') || Version::parse(&req).is_err() {
        return Resolution {
            tool: tool.to_string(),
            version: req.clone(),
            req,
            source,
        };
    }
    let best = best_numeric(available, |version| version.satisfies(&req));
    let version = best.unwrap_or_else(|| req.clone());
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
    fn highest_installed_wins_without_any_pin() {
        let root = tmpdir("installed");
        let paths = OpenVmPaths {
            root: root.join("home"),
        };
        let proj = root.join("proj");
        std::fs::create_dir_all(&proj).unwrap();

        let available = vec!["1.26.4".to_string(), "1.27.5".to_string()];
        let res = resolve(&paths, &Registry::builtin(), "go", &proj, &available).unwrap();
        assert_eq!(res.version, "1.27.5");
        assert_eq!(res.source, ResolutionSource::Installed);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn unpinned_error_only_when_nothing_installed() {
        let root = tmpdir("empty");
        let paths = OpenVmPaths {
            root: root.join("home"),
        };
        let proj = root.join("proj");
        std::fs::create_dir_all(&proj).unwrap();

        let err = resolve(&paths, &Registry::builtin(), "go", &proj, &[]).unwrap_err();
        assert!(matches!(err, ResolveError::Unpinned(_)));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn pin_still_beats_installed_fallback() {
        let root = tmpdir("pinbe");
        let paths = OpenVmPaths {
            root: root.join("home"),
        };
        let proj = root.join("proj");
        std::fs::create_dir_all(&proj).unwrap();
        std::fs::write(proj.join(".go-version"), "1.26.4\n").unwrap();

        let available = vec!["1.26.4".to_string(), "1.27.5".to_string()];
        let res = resolve(&paths, &Registry::builtin(), "go", &proj, &available).unwrap();
        assert_eq!(res.version, "1.26.4");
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

    #[test]
    fn named_and_default_aliases_resolve() {
        let root = tmpdir("aliases-user");
        let paths = OpenVmPaths {
            root: root.join("home"),
        };
        let mut user = UserConfig::default();
        user.set_alias("node", "work", "22");
        user.set_alias("python", "default", "3.13");
        user.save(&paths.config_file()).unwrap();

        let project = root.join("project");
        std::fs::create_dir_all(&project).unwrap();
        std::fs::write(project.join(".ovm.toml"), "[tools]\nnode = \"work\"\n").unwrap();
        let node = resolve(
            &paths,
            &Registry::builtin(),
            "node",
            &project,
            &["22.14.0".to_string()],
        )
        .unwrap();
        assert_eq!(node.version, "22.14.0");

        let python = resolve(
            &paths,
            &Registry::builtin(),
            "python",
            &root,
            &["3.13.1".to_string()],
        )
        .unwrap();
        assert_eq!(python.version, "3.13.1");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn floating_latest_prefers_highest_installed() {
        let root = tmpdir("latest");
        let paths = OpenVmPaths {
            root: root.join("home"),
        };
        let mut user = UserConfig::default();
        user.set("node", "latest");
        user.save(&paths.config_file()).unwrap();
        let available = vec!["20.18.1".to_string(), "22.14.0".to_string()];
        let resolution = resolve(&paths, &Registry::builtin(), "node", &root, &available).unwrap();
        assert_eq!(resolution.version, "22.14.0");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn asdf_tool_names_resolve_to_canonical_plugins() {
        let root = tmpdir("aliases");
        let paths = OpenVmPaths {
            root: root.join("home"),
        };
        let project = root.join("project");
        std::fs::create_dir_all(&project).unwrap();
        std::fs::write(
            project.join(".tool-versions"),
            "nodejs 22\ngolang 1.23\npython3 3.13\n",
        )
        .unwrap();
        for (tool, version) in [("node", "22.14.0"), ("go", "1.23.4"), ("python", "3.13.1")] {
            let resolution = resolve(
                &paths,
                &Registry::builtin(),
                tool,
                &project,
                &[version.to_string()],
            )
            .unwrap();
            assert_eq!(resolution.tool, tool);
            assert_eq!(resolution.version, version);
        }
        let _ = std::fs::remove_dir_all(&root);
    }
}
