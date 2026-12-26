//! Cache inspection, verification and pruning for downloaded runtime artifacts.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use serde::Serialize;
use sha2::{Digest, Sha256};

use ovm_core::OpenVmPaths;

use crate::fetch;

#[derive(Clone, Debug, Serialize)]
pub struct CacheEntry {
    pub path: PathBuf,
    pub kind: String,
    pub size: u64,
    pub referenced: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct CacheVerification {
    pub artifact: String,
    pub tool: String,
    pub version: String,
    pub status: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct CacheVerifyReport {
    pub results: Vec<CacheVerification>,
    pub ok: usize,
    pub missing: usize,
    pub corrupt: usize,
    pub skipped: usize,
}

impl CacheVerifyReport {
    pub fn healthy(&self) -> bool {
        self.missing == 0 && self.corrupt == 0
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct ArtifactReference {
    artifact: String,
    checksum: Option<String>,
    tool: String,
    version: String,
}

fn artifact_references(paths: &OpenVmPaths) -> Vec<ArtifactReference> {
    let mut references = Vec::new();
    let Ok(tools) = fs::read_dir(paths.installs_dir()) else {
        return references;
    };
    for tool in tools.flatten() {
        if !tool.path().is_dir() {
            continue;
        }
        let tool_name = tool.file_name().to_string_lossy().to_string();
        let Ok(versions) = fs::read_dir(tool.path()) else {
            continue;
        };
        for version in versions.flatten() {
            if !version.path().is_dir() {
                continue;
            }
            let version_name = version.file_name().to_string_lossy().to_string();
            if let Some(provenance) = fetch::provenance(&version.path()) {
                for artifact in provenance.artifacts {
                    references.push(ArtifactReference {
                        artifact: artifact.file,
                        checksum: artifact.checksum,
                        tool: tool_name.clone(),
                        version: version_name.clone(),
                    });
                }
            }
        }
    }
    references
}

fn scan_files(root: &Path, base: &Path, files: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(root) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            scan_files(&path, base, files);
        } else if path.is_file() {
            files.push(
                path.strip_prefix(base)
                    .map(ToOwned::to_owned)
                    .unwrap_or(path),
            );
        }
    }
}

fn entry_kind(relative: &Path) -> &'static str {
    match relative
        .components()
        .next()
        .and_then(|part| part.as_os_str().to_str())
    {
        Some("metadata") => "metadata",
        Some("corepack") => "corepack",
        _ => "artifact",
    }
}

pub fn entries(paths: &OpenVmPaths) -> Vec<CacheEntry> {
    let cache = paths.cache_dir();
    let mut files = Vec::new();
    scan_files(&cache, &cache, &mut files);
    files.sort();
    let referenced: BTreeSet<String> = artifact_references(paths)
        .into_iter()
        .map(|reference| reference.artifact)
        .collect();
    files
        .into_iter()
        .map(|relative| {
            let path = cache.join(&relative);
            let kind = entry_kind(&relative).to_string();
            let file_name = relative
                .file_name()
                .and_then(|name| name.to_str())
                .unwrap_or_default()
                .to_string();
            CacheEntry {
                size: fs::metadata(&path)
                    .map(|metadata| metadata.len())
                    .unwrap_or(0),
                referenced: kind == "artifact" && referenced.contains(&file_name),
                path,
                kind,
            }
        })
        .collect()
}

fn sha256_file(path: &Path) -> Result<String, std::io::Error> {
    let mut file = fs::File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buffer = [0_u8; 64 * 1024];
    loop {
        let read = std::io::Read::read(&mut file, &mut buffer)?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    Ok(hex::encode(hasher.finalize()))
}

pub fn verify(paths: &OpenVmPaths) -> CacheVerifyReport {
    let mut results = Vec::new();
    let mut seen = BTreeSet::new();
    for reference in artifact_references(paths) {
        let Some(expected) = reference.checksum else {
            continue;
        };
        if !seen.insert((reference.artifact.clone(), expected.clone())) {
            continue;
        }
        let file = paths.cache_dir().join(&reference.artifact);
        let (status, detail) = if !file.is_file() {
            ("missing", Some("cached artifact is absent".to_string()))
        } else {
            match sha256_file(&file) {
                Ok(actual) if actual.eq_ignore_ascii_case(&expected) => ("ok", None),
                Ok(actual) => ("corrupt", Some(format!("sha256 is {actual}"))),
                Err(error) => ("corrupt", Some(format!("failed to read artifact: {error}"))),
            }
        };
        results.push(CacheVerification {
            artifact: reference.artifact,
            tool: reference.tool,
            version: reference.version,
            status: status.to_string(),
            detail,
        });
    }
    results.sort_by(|a, b| a.artifact.cmp(&b.artifact));
    let mut report = CacheVerifyReport {
        results,
        ok: 0,
        missing: 0,
        corrupt: 0,
        skipped: 0,
    };
    for result in &report.results {
        match result.status.as_str() {
            "ok" => report.ok += 1,
            "missing" => report.missing += 1,
            "corrupt" => report.corrupt += 1,
            _ => report.skipped += 1,
        }
    }
    report
}

/// Archive files that no installed provenance references. Metadata and the
/// Corepack cache are deliberately preserved because they are cheap to refresh
/// or shared implementation state rather than runtime archives.
pub fn prune_plan(paths: &OpenVmPaths) -> Vec<PathBuf> {
    entries(paths)
        .into_iter()
        .filter(|entry| entry.kind == "artifact" && !entry.referenced)
        .map(|entry| entry.path)
        .collect()
}

/// Archive files plus remote metadata. The Corepack cache is preserved because
/// it belongs to Node's package-manager shims rather than OVM's artifact cache.
pub fn clean_plan(paths: &OpenVmPaths) -> Vec<PathBuf> {
    entries(paths)
        .into_iter()
        .filter(|entry| matches!(entry.kind.as_str(), "artifact" | "metadata"))
        .map(|entry| entry.path)
        .collect()
}

pub fn remove_files(files: &[PathBuf]) -> Result<(), String> {
    for file in files {
        if file.is_file() {
            fs::remove_file(file)
                .map_err(|error| format!("failed to remove {}: {error}", file.display()))?;
        }
    }
    remove_empty_dirs(
        &files
            .iter()
            .filter_map(|path| path.parent().map(ToOwned::to_owned))
            .collect::<Vec<_>>(),
    );
    Ok(())
}

fn remove_empty_dirs(dirs: &[PathBuf]) {
    let mut unique = BTreeMap::new();
    for dir in dirs {
        unique.insert(dir.clone(), ());
    }
    for dir in unique.keys().rev() {
        let _ = fs::remove_dir(dir);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_paths(name: &str) -> OpenVmPaths {
        OpenVmPaths {
            root: std::env::temp_dir().join(format!("ovm-cache-{name}-{}", std::process::id())),
        }
    }

    #[test]
    fn prune_includes_only_unreferenced_artifacts() {
        let paths = temp_paths("prune");
        let cache = paths.cache_dir();
        fs::create_dir_all(cache.join("metadata")).unwrap();
        fs::create_dir_all(cache.join("corepack")).unwrap();
        fs::write(cache.join("orphan.tar.gz"), "orphan").unwrap();
        fs::write(cache.join("metadata").join("node.json"), "{}").unwrap();
        fs::write(cache.join("corepack").join("pnpm.tgz"), "corepack").unwrap();
        let files = prune_plan(&paths);
        assert_eq!(files, vec![cache.join("orphan.tar.gz")]);
        let _ = fs::remove_dir_all(&paths.root);
    }

    #[test]
    fn verify_checks_checksum_backed_referenced_artifacts() {
        let paths = temp_paths("verify");
        let cache = paths.cache_dir();
        let install = paths.install_dir("node", "22.0.0");
        fs::create_dir_all(&cache).unwrap();
        fs::create_dir_all(&install).unwrap();
        fs::write(cache.join("node.tar.gz"), "archive").unwrap();
        let checksum = hex::encode(Sha256::digest(b"archive"));
        fs::write(
            install.join(".ovm-provenance.toml"),
            format!(
                r#"tool = "node"
version = "22.0.0"
installer = "test"
installed_at_unix = 1

[[artifacts]]
file = "node.tar.gz"
url = "https://example.test/node.tar.gz"
checksum = "{checksum}"
"#
            ),
        )
        .unwrap();
        let report = verify(&paths);
        assert_eq!(report.ok, 1);
        assert!(report.healthy());
        fs::write(cache.join("node.tar.gz"), "corrupt").unwrap();
        let report = verify(&paths);
        assert_eq!(report.corrupt, 1);
        assert!(!report.healthy());
        let _ = fs::remove_dir_all(&paths.root);
    }

    #[test]
    fn clean_preserves_corepack_but_removes_metadata_and_archives() {
        let paths = temp_paths("clean");
        let cache = paths.cache_dir();
        fs::create_dir_all(cache.join("metadata")).unwrap();
        fs::create_dir_all(cache.join("corepack")).unwrap();
        fs::write(cache.join("node.tar.gz"), "archive").unwrap();
        fs::write(cache.join("metadata").join("node.json"), "{}").unwrap();
        fs::write(cache.join("corepack").join("pnpm.tgz"), "corepack").unwrap();
        let files = clean_plan(&paths);
        assert!(files.contains(&cache.join("node.tar.gz")));
        assert!(files.contains(&cache.join("metadata").join("node.json")));
        assert!(!files.contains(&cache.join("corepack").join("pnpm.tgz")));
        let _ = fs::remove_dir_all(&paths.root);
    }
}
