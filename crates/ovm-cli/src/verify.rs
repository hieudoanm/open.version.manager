//! Installation verification and repair for interrupted or corrupt state.

use std::fs;
use std::path::PathBuf;

use serde::Serialize;
use sha2::{Digest, Sha256};

use ovm_core::OpenVmPaths;

use crate::fetch;
use crate::report;

#[derive(Clone, Debug, Serialize)]
pub struct VerifyRow {
    pub tool: String,
    pub version: String,
    /// Problems that make the installation unusable
    pub errors: Vec<String>,
    /// Problems that affect reinstalls or auditing but not execution
    pub warnings: Vec<String>,
}

impl VerifyRow {
    pub fn healthy(&self) -> bool {
        self.errors.is_empty()
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct VerifyReport {
    pub rows: Vec<VerifyRow>,
}

impl VerifyReport {
    pub fn healthy(&self) -> bool {
        self.rows.iter().all(VerifyRow::healthy)
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct RepairReport {
    pub staging_removed: Vec<PathBuf>,
    pub backups_recovered: Vec<PathBuf>,
    pub backups_removed: Vec<PathBuf>,
    pub corrupt_cache_removed: Vec<PathBuf>,
    pub broken_shims_removed: Vec<PathBuf>,
    pub shims_recreated: bool,
    pub broken_installs: Vec<VerifyRow>,
}

impl RepairReport {
    pub fn changed(&self) -> bool {
        !self.staging_removed.is_empty()
            || !self.backups_recovered.is_empty()
            || !self.backups_removed.is_empty()
            || !self.corrupt_cache_removed.is_empty()
            || !self.broken_shims_removed.is_empty()
            || self.shims_recreated
    }
}

fn primary_executable_check(paths: &OpenVmPaths, tool: &str, version: &str) -> Option<String> {
    let runtime = fetch::Runtime::from_tool(tool)?;
    if fetch::install_present(paths, runtime, version) {
        None
    } else {
        Some(format!(
            "primary executable for {tool}@{version} is missing — reinstall with `ovm install {tool} {version}`"
        ))
    }
}

fn artifact_issues(paths: &OpenVmPaths, dir: &std::path::Path) -> Vec<String> {
    let mut issues = Vec::new();
    let Some(provenance) = fetch::provenance(dir) else {
        return issues;
    };
    for artifact in provenance.artifacts {
        let Some(checksum) = artifact.checksum else {
            continue;
        };
        let cache_file = paths.cache_dir().join(&artifact.file);
        if !cache_file.is_file() {
            continue;
        }
        let digest = fs::read(&cache_file)
            .map(|bytes| hex::encode(Sha256::digest(&bytes)))
            .unwrap_or_default();
        if digest != checksum {
            issues.push(format!(
                "cached artifact {} is corrupt — run `ovm repair` or `ovm cache verify`",
                artifact.file
            ));
        }
    }
    issues
}

pub fn verify_install(paths: &OpenVmPaths, tool: &str, version: &str) -> VerifyRow {
    let mut errors = Vec::new();
    let mut warnings = Vec::new();
    let dir = paths.install_dir(tool, version);
    if !dir.is_dir() {
        errors.push(format!(
            "install directory {} does not exist",
            dir.display()
        ));
    } else {
        if let Some(issue) = primary_executable_check(paths, tool, version) {
            errors.push(issue);
        }
        if fetch::Runtime::from_tool(tool).is_some() && fetch::provenance(&dir).is_none() {
            warnings.push("no provenance metadata (.ovm-provenance.toml)".to_string());
        }
        warnings.extend(artifact_issues(paths, &dir));
    }
    VerifyRow {
        tool: tool.to_string(),
        version: version.to_string(),
        errors,
        warnings,
    }
}

pub fn verify_all(paths: &OpenVmPaths) -> VerifyReport {
    let mut rows = Vec::new();
    let Ok(tools) = fs::read_dir(paths.installs_dir()) else {
        return VerifyReport { rows };
    };
    for tool in tools.flatten() {
        if !tool.path().is_dir() {
            continue;
        }
        let tool_name = tool.file_name().to_string_lossy().to_string();
        for version in report::installed_versions(paths, &tool_name) {
            rows.push(verify_install(paths, &tool_name, &version));
        }
    }
    rows.sort_by(|a, b| (&a.tool, &a.version).cmp(&(&b.tool, &b.version)));
    VerifyReport { rows }
}

fn hidden_install_dirs(paths: &OpenVmPaths) -> Vec<PathBuf> {
    let mut hidden = Vec::new();
    let Ok(tools) = fs::read_dir(paths.installs_dir()) else {
        return hidden;
    };
    for tool in tools.flatten() {
        let Ok(entries) = fs::read_dir(tool.path()) else {
            continue;
        };
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if name.starts_with('.') && entry.path().is_dir() {
                hidden.push(entry.path());
            }
        }
    }
    hidden.sort();
    hidden
}

fn repair_hidden_dirs(paths: &OpenVmPaths, report: &mut RepairReport) {
    for hidden in hidden_install_dirs(paths) {
        let Some(name) = hidden
            .file_name()
            .map(|name| name.to_string_lossy().to_string())
        else {
            continue;
        };
        if name.contains(".tmp-") {
            if fs::remove_dir_all(&hidden).is_ok() {
                report.staging_removed.push(hidden);
            }
            continue;
        }
        // The final directory is the backup name without the leading dot and
        // the `.backup-<pid>` suffix: `.<version>.backup-<pid>`.
        let Some(version) = name
            .strip_prefix('.')
            .and_then(|stripped| stripped.split(".backup-").next())
        else {
            continue;
        };
        if version.is_empty() || !name.contains(".backup-") {
            continue;
        }
        let final_dir = hidden.parent().unwrap_or(&hidden).join(version);
        if final_dir.exists() {
            if fs::remove_dir_all(&hidden).is_ok() {
                report.backups_removed.push(hidden);
            }
        } else if fs::rename(&hidden, &final_dir).is_ok() {
            report.backups_recovered.push(final_dir);
        }
    }
}

fn repair_corrupt_cache(paths: &OpenVmPaths, report: &mut RepairReport) {
    let verification = crate::cache::verify(paths);
    for result in verification.results {
        if result.status != "corrupt" {
            continue;
        }
        let file = paths.cache_dir().join(&result.artifact);
        if file.is_file() && fs::remove_file(&file).is_ok() {
            report.corrupt_cache_removed.push(file);
        }
    }
}

fn repair_broken_shims(paths: &OpenVmPaths, report: &mut RepairReport) {
    let Ok(entries) = fs::read_dir(paths.shims_dir()) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(metadata) = path.symlink_metadata() else {
            continue;
        };
        if metadata.file_type().is_symlink() && !path.exists() && fs::remove_file(&path).is_ok() {
            report.broken_shims_removed.push(path);
        }
    }
}

pub fn repair(paths: &OpenVmPaths, executables: &[String], known: &[String]) -> RepairReport {
    let mut report = RepairReport {
        staging_removed: Vec::new(),
        backups_recovered: Vec::new(),
        backups_removed: Vec::new(),
        corrupt_cache_removed: Vec::new(),
        broken_shims_removed: Vec::new(),
        shims_recreated: false,
        broken_installs: Vec::new(),
    };
    repair_hidden_dirs(paths, &mut report);
    repair_corrupt_cache(paths, &mut report);
    repair_broken_shims(paths, &mut report);
    report.shims_recreated = fetch::ensure_shims(paths, executables, known).is_ok();
    report.broken_installs = verify_all(paths)
        .rows
        .into_iter()
        .filter(|row| !row.healthy())
        .collect();
    report
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_paths(name: &str) -> OpenVmPaths {
        let root = std::env::temp_dir().join(format!("ovm-verify-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        OpenVmPaths { root }
    }

    #[test]
    fn verify_reports_missing_executable_and_provenance() {
        let paths = temp_paths("issues");
        let dir = paths.install_dir("node", "22.0.0");
        fs::create_dir_all(&dir).unwrap();
        let row = verify_install(&paths, "node", "22.0.0");
        assert!(!row.healthy());
        assert!(row.errors.iter().any(|issue| issue.contains("executable")));
        assert!(
            row.warnings
                .iter()
                .any(|issue| issue.contains("provenance"))
        );
        let _ = fs::remove_dir_all(&paths.root);
    }

    #[test]
    fn repair_recovers_backup_and_removes_staging() {
        let paths = temp_paths("repair");
        let install_parent = paths.installs_dir().join("node");
        let staging = install_parent.join(".22.0.0.tmp-1");
        let backup = install_parent.join(".23.0.0.backup-1");
        fs::create_dir_all(&staging).unwrap();
        fs::create_dir_all(backup.join("bin")).unwrap();
        fs::write(backup.join("bin").join("node"), "binary").unwrap();
        let mut report = RepairReport {
            staging_removed: Vec::new(),
            backups_recovered: Vec::new(),
            backups_removed: Vec::new(),
            corrupt_cache_removed: Vec::new(),
            broken_shims_removed: Vec::new(),
            shims_recreated: false,
            broken_installs: Vec::new(),
        };
        repair_hidden_dirs(&paths, &mut report);
        assert_eq!(report.staging_removed.len(), 1);
        assert_eq!(report.backups_recovered.len(), 1);
        assert!(
            paths
                .install_dir("node", "23.0.0")
                .join("bin")
                .join("node")
                .is_file()
        );
        let _ = fs::remove_dir_all(&paths.root);
    }

    #[test]
    fn repair_removes_backup_when_final_dir_exists() {
        let paths = temp_paths("backup-final");
        let install_parent = paths.installs_dir().join("node");
        let backup = install_parent.join(".22.0.0.backup-1");
        fs::create_dir_all(&backup).unwrap();
        fs::create_dir_all(paths.install_dir("node", "22.0.0")).unwrap();
        let mut report = RepairReport {
            staging_removed: Vec::new(),
            backups_recovered: Vec::new(),
            backups_removed: Vec::new(),
            corrupt_cache_removed: Vec::new(),
            broken_shims_removed: Vec::new(),
            shims_recreated: false,
            broken_installs: Vec::new(),
        };
        repair_hidden_dirs(&paths, &mut report);
        assert_eq!(report.backups_removed.len(), 1);
        assert!(report.backups_recovered.is_empty());
        assert!(paths.install_dir("node", "22.0.0").is_dir());
        let _ = fs::remove_dir_all(&paths.root);
    }
}
