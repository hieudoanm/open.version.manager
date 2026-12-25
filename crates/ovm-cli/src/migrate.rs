//! Read-only migration reporting for other version managers.
//!
//! `ovm migrate` never modifies anything: it detects versions installed by
//! nvm, pyenv, asdf or mise, shell startup hooks that conflict with OVM shim
//! resolution and project pin files OVM already understands, then prints the
//! equivalent OVM commands.

use std::fs;
use std::path::{Path, PathBuf};

use serde::Serialize;

#[derive(Clone, Debug, Serialize)]
pub struct ManagerInstalls {
    pub tool: String,
    pub versions: Vec<String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct MigrationReport {
    pub manager: String,
    pub detected: bool,
    pub installs: Vec<ManagerInstalls>,
    pub shell_hooks: Vec<PathBuf>,
    pub project_pins: Vec<PathBuf>,
    pub suggested_commands: Vec<String>,
}

fn version_dirs(root: &Path) -> Vec<String> {
    let mut versions: Vec<String> = fs::read_dir(root)
        .map(|entries| {
            entries
                .flatten()
                .filter(|entry| entry.path().is_dir())
                .filter_map(|entry| entry.file_name().into_string().ok())
                .filter(|name| !name.starts_with('.'))
                .collect()
        })
        .unwrap_or_default();
    versions.sort();
    versions
}

fn shell_startup_files(home: &Path) -> Vec<PathBuf> {
    [
        ".zshrc",
        ".zprofile",
        ".bashrc",
        ".bash_profile",
        ".profile",
        ".config/fish/config.fish",
    ]
    .iter()
    .map(|name| home.join(name))
    .filter(|path| path.is_file())
    .collect()
}

fn hook_lines(file: &Path, needles: &[&str]) -> bool {
    fs::read_to_string(file)
        .map(|contents| {
            contents
                .lines()
                .any(|line| needles.iter().any(|needle| line.contains(needle)))
        })
        .unwrap_or(false)
}

fn detect_nvm(home: &Path, cwd: &Path) -> MigrationReport {
    let root = home.join(".nvm");
    let versions = version_dirs(&root.join("versions/node"))
        .into_iter()
        .map(|version| version.trim_start_matches('v').to_string())
        .collect::<Vec<_>>();
    let hooks: &[&str] = &["NVM_DIR", "nvm.sh"];
    report(
        "nvm",
        root.exists(),
        (!versions.is_empty()).then(|| ManagerInstalls {
            tool: "node".to_string(),
            versions,
        }),
        home,
        cwd,
        hooks,
        &[".nvmrc", ".node-version"],
    )
}

fn detect_pyenv(home: &Path, cwd: &Path) -> MigrationReport {
    let root = home.join(".pyenv");
    let versions = version_dirs(&root.join("versions"))
        .into_iter()
        .filter(|version| version.chars().next().is_some_and(|c| c.is_ascii_digit()))
        .collect::<Vec<_>>();
    let hooks: &[&str] = &["pyenv init", "PYENV_ROOT", ".pyenv/bin"];
    report(
        "pyenv",
        root.exists(),
        (!versions.is_empty()).then(|| ManagerInstalls {
            tool: "python".to_string(),
            versions,
        }),
        home,
        cwd,
        hooks,
        &[".python-version"],
    )
}

fn detect_asdf(home: &Path, cwd: &Path) -> MigrationReport {
    let root = home.join(".asdf");
    let installs_root = root.join("installs");
    let mut installs = Vec::new();
    if let Ok(tools) = fs::read_dir(&installs_root) {
        for tool in tools.flatten() {
            if !tool.path().is_dir() {
                continue;
            }
            let versions = version_dirs(&tool.path());
            if !versions.is_empty() {
                installs.push(ManagerInstalls {
                    tool: tool.file_name().to_string_lossy().to_string(),
                    versions,
                });
            }
        }
    }
    installs.sort_by(|a, b| a.tool.cmp(&b.tool));
    let hooks: &[&str] = &[".asdf/asdf.sh", "ASDF_DIR", "asdf.sh"];
    let mut suggested = Vec::new();
    for install in &installs {
        for version in &install.versions {
            suggested.push(format!("ovm install {}@{}", install.tool, version));
        }
    }
    let shell_hooks = shell_startup_files(home)
        .into_iter()
        .filter(|file| hook_lines(file, hooks))
        .collect();
    let project_pins = [".tool-versions"]
        .iter()
        .map(|name| cwd.join(name))
        .filter(|path| path.is_file())
        .collect();
    MigrationReport {
        manager: "asdf".to_string(),
        detected: root.exists(),
        installs,
        shell_hooks,
        project_pins,
        suggested_commands: suggested,
    }
}

fn detect_mise(home: &Path, cwd: &Path) -> MigrationReport {
    let root = home.join(".local/share/mise");
    let installs_root = root.join("installs");
    let mut installs = Vec::new();
    if let Ok(tools) = fs::read_dir(&installs_root) {
        for tool in tools.flatten() {
            if !tool.path().is_dir() {
                continue;
            }
            let versions = version_dirs(&tool.path());
            if !versions.is_empty() {
                installs.push(ManagerInstalls {
                    tool: tool.file_name().to_string_lossy().to_string(),
                    versions,
                });
            }
        }
    }
    installs.sort_by(|a, b| a.tool.cmp(&b.tool));
    let hooks: &[&str] = &["mise activate", "mise hook-env"];
    let mut suggested = Vec::new();
    for install in &installs {
        for version in &install.versions {
            suggested.push(format!("ovm install {}@{}", install.tool, version));
        }
    }
    let shell_hooks = shell_startup_files(home)
        .into_iter()
        .filter(|file| hook_lines(file, hooks))
        .collect();
    let project_pins = [".mise.toml", "mise.toml", ".tool-versions"]
        .iter()
        .map(|name| cwd.join(name))
        .filter(|path| path.is_file())
        .collect();
    MigrationReport {
        manager: "mise".to_string(),
        detected: root.exists(),
        installs,
        shell_hooks,
        project_pins,
        suggested_commands: suggested,
    }
}

fn report(
    manager: &str,
    detected: bool,
    installs: Option<ManagerInstalls>,
    home: &Path,
    cwd: &Path,
    hooks: &[&str],
    pin_files: &[&str],
) -> MigrationReport {
    let installs: Vec<ManagerInstalls> = installs.into_iter().collect();
    let mut suggested = Vec::new();
    for install in &installs {
        for version in &install.versions {
            suggested.push(format!("ovm install {}@{}", install.tool, version));
        }
    }
    let shell_hooks = shell_startup_files(home)
        .into_iter()
        .filter(|file| hook_lines(file, hooks))
        .collect();
    let project_pins = pin_files
        .iter()
        .map(|name| cwd.join(name))
        .filter(|path| path.is_file())
        .collect();
    MigrationReport {
        manager: manager.to_string(),
        detected,
        installs,
        shell_hooks,
        project_pins,
        suggested_commands: suggested,
    }
}

pub fn detect(manager: &str, home: &Path, cwd: &Path) -> Option<MigrationReport> {
    match manager {
        "nvm" => Some(detect_nvm(home, cwd)),
        "pyenv" => Some(detect_pyenv(home, cwd)),
        "asdf" => Some(detect_asdf(home, cwd)),
        "mise" => Some(detect_mise(home, cwd)),
        _ => None,
    }
}

pub const MANAGERS: &[&str] = &["nvm", "pyenv", "asdf", "mise"];

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_root(name: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!("ovm-migrate-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        root
    }

    #[test]
    fn nvm_report_detects_versions_hooks_and_project_pins() {
        let root = temp_root("nvm");
        let home = root.join("home");
        let project = root.join("project");
        fs::create_dir_all(home.join(".nvm/versions/node/v22.1.0")).unwrap();
        fs::create_dir_all(home.join(".nvm/versions/node/v20.9.0")).unwrap();
        fs::create_dir_all(&project).unwrap();
        fs::write(project.join(".nvmrc"), "22\n").unwrap();
        fs::write(
            home.join(".zshrc"),
            "export NVM_DIR=\"$HOME/.nvm\"\n[ -s \"$NVM_DIR/nvm.sh\" ] && . \"$NVM_DIR/nvm.sh\"\n",
        )
        .unwrap();
        let report = detect_nvm(&home, &project);
        assert!(report.detected);
        assert_eq!(
            report.installs[0].versions,
            vec!["20.9.0".to_string(), "22.1.0".to_string()]
        );
        assert_eq!(report.shell_hooks, vec![home.join(".zshrc")]);
        assert_eq!(report.project_pins, vec![project.join(".nvmrc")]);
        assert!(
            report
                .suggested_commands
                .contains(&"ovm install node@22.1.0".to_string())
        );
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn pyenv_report_ignores_non_version_entries() {
        let root = temp_root("pyenv");
        let home = root.join("home");
        let project = root.join("project");
        fs::create_dir_all(home.join(".pyenv/versions/3.13.1")).unwrap();
        fs::create_dir_all(home.join(".pyenv/versions/venv-test")).unwrap();
        fs::create_dir_all(&project).unwrap();
        let report = detect_pyenv(&home, &project);
        assert_eq!(report.installs[0].versions, vec!["3.13.1".to_string()]);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn asdf_report_covers_multiple_tools() {
        let root = temp_root("asdf");
        let home = root.join("home");
        let project = root.join("project");
        fs::create_dir_all(home.join(".asdf/installs/nodejs/22.1.0")).unwrap();
        fs::create_dir_all(home.join(".asdf/installs/python/3.13.1")).unwrap();
        fs::create_dir_all(&project).unwrap();
        fs::write(project.join(".tool-versions"), "nodejs 22.1.0\n").unwrap();
        let report = detect_asdf(&home, &project);
        assert_eq!(report.installs.len(), 2);
        assert!(
            report
                .suggested_commands
                .contains(&"ovm install python@3.13.1".to_string())
        );
        assert_eq!(report.project_pins, vec![project.join(".tool-versions")]);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn undetected_manager_has_empty_report() {
        let root = temp_root("absent");
        let home = root.join("home");
        let project = root.join("project");
        fs::create_dir_all(&home).unwrap();
        fs::create_dir_all(&project).unwrap();
        let report = detect_nvm(&home, &project);
        assert!(!report.detected);
        assert!(report.installs.is_empty());
        let _ = fs::remove_dir_all(&root);
    }
}
