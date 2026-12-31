use std::fs;
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256, Sha512};

use ovm_core::{OpenVmPaths, Version};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Runtime {
    Node,
    Python,
    Go,
    Rust,
    Java,
    Kotlin,
    Swift,
    Bun,
    Deno,
    Ruby,
    Uv,
    Gradle,
    AndroidSdk,
    AndroidNdk,
    DotNet,
}

impl Runtime {
    pub fn from_tool(tool: &str) -> Option<Self> {
        match tool {
            "node" | "nodejs" => Some(Self::Node),
            "python" | "python3" => Some(Self::Python),
            "go" | "golang" => Some(Self::Go),
            "rust" => Some(Self::Rust),
            "java" | "jdk" => Some(Self::Java),
            "kotlin" | "kotlinc" => Some(Self::Kotlin),
            "swift" | "swiftc" => Some(Self::Swift),
            "bun" | "bunx" => Some(Self::Bun),
            "deno" => Some(Self::Deno),
            "ruby" => Some(Self::Ruby),
            "uv" | "uvx" => Some(Self::Uv),
            "gradle" => Some(Self::Gradle),
            "android-sdk" | "sdkmanager" | "avdmanager" => Some(Self::AndroidSdk),
            "android-ndk" | "ndk" | "ndk-build" => Some(Self::AndroidNdk),
            "dotnet" | "dotnet-sdk" => Some(Self::DotNet),
            _ => None,
        }
    }

    pub fn canonical(self) -> &'static str {
        match self {
            Self::Node => "node",
            Self::Python => "python",
            Self::Go => "go",
            Self::Rust => "rust",
            Self::Java => "java",
            Self::Kotlin => "kotlin",
            Self::Swift => "swift",
            Self::Bun => "bun",
            Self::Deno => "deno",
            Self::Ruby => "ruby",
            Self::Uv => "uv",
            Self::Gradle => "gradle",
            Self::AndroidSdk => "android-sdk",
            Self::AndroidNdk => "android-ndk",
            Self::DotNet => "dotnet",
        }
    }

    pub fn supports_install(self) -> bool {
        !matches!(self, Self::Swift)
    }

    pub fn normalize(self, req: &str) -> String {
        let req = req.trim();
        match self {
            Self::Node => req.trim_start_matches('v').replace("lts/*", "lts"),
            Self::Go => req.trim_start_matches("go").to_string(),
            Self::Python => req
                .trim_start_matches("python-")
                .trim_start_matches("cpython-")
                .to_string(),
            Self::Java => req.trim_start_matches("jdk-").to_string(),
            Self::Kotlin => req.trim_start_matches('v').to_string(),
            Self::Bun => req.trim_start_matches("bun-").to_string(),
            Self::Deno => req.trim_start_matches("deno-").to_string(),
            Self::Rust
            | Self::Swift
            | Self::Ruby
            | Self::Uv
            | Self::Gradle
            | Self::AndroidSdk
            | Self::DotNet => req.to_string(),
            // ndk releases are labelled r<major><letter> upstream (r27c, r29);
            // the sdk repository indexes them numerically, so `r27c` resolves
            // like the release line `27`.
            Self::AndroidNdk => {
                let stripped = req.strip_prefix('r').unwrap_or(req);
                if stripped.chars().next().is_some_and(|c| c.is_ascii_digit()) {
                    stripped
                        .trim_end_matches(|c: char| c.is_ascii_alphabetic())
                        .to_string()
                } else {
                    req.to_string()
                }
            }
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct InstallArtifact {
    pub file: String,
    pub url: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub checksum: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct InstallProvenance {
    pub tool: String,
    pub version: String,
    pub installer: String,
    pub installed_at_unix: u64,
    #[serde(default)]
    pub artifacts: Vec<InstallArtifact>,
}

pub fn provenance(dir: &Path) -> Option<InstallProvenance> {
    let text = fs::read_to_string(dir.join(".ovm-provenance.toml")).ok()?;
    toml::from_str(&text).ok()
}

/// Verify that an existing installation can reproduce the exact artifact
/// recorded in `ovm.lock`. Missing lock metadata only constrains the exact
/// version; present checksums and source URLs must both match the same
/// recorded artifact.
pub fn validate_locked_provenance(
    dir: &Path,
    tool: &str,
    version: &str,
    checksum: Option<&str>,
    url: Option<&str>,
) -> FetchResult<()> {
    let provenance = provenance(dir).ok_or_else(|| {
        error(format!(
            "missing install provenance for {tool}@{version}; reinstall it before syncing from a lockfile"
        ))
    })?;
    if provenance.tool != tool || provenance.version != version {
        return Err(error(format!(
            "install provenance mismatch for {tool}@{version}: metadata describes {}@{}",
            provenance.tool, provenance.version
        )));
    }
    if checksum.is_none() && url.is_none() {
        return Ok(());
    }
    let artifact = provenance
        .artifacts
        .iter()
        .find(|artifact| {
            checksum.is_some_and(|expected| {
                artifact
                    .checksum
                    .as_deref()
                    .is_some_and(|actual| expected.eq_ignore_ascii_case(actual))
            })
        })
        .or_else(|| {
            provenance
                .artifacts
                .iter()
                .find(|artifact| url.is_some_and(|expected| artifact.url == expected))
        });
    let Some(artifact) = artifact else {
        return Err(error(format!(
            "locked artifact metadata for {tool}@{version} is not present in install provenance"
        )));
    };
    if let Some(expected) = checksum {
        let matches = artifact
            .checksum
            .as_deref()
            .is_some_and(|actual| expected.eq_ignore_ascii_case(actual));
        if !matches {
            return Err(error(format!(
                "locked checksum mismatch for {tool}@{version}"
            )));
        }
    }
    if let Some(expected) = url
        && artifact.url != expected
    {
        return Err(error(format!(
            "locked source URL mismatch for {tool}@{version}"
        )));
    }
    Ok(())
}

fn write_provenance(
    dir: &Path,
    tool: &str,
    version: &str,
    artifacts: Vec<InstallArtifact>,
) -> FetchResult<()> {
    let installed_at_unix = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or(0);
    let provenance = InstallProvenance {
        tool: tool.to_string(),
        version: version.to_string(),
        installer: format!("ovm-cli {}", env!("CARGO_PKG_VERSION")),
        installed_at_unix,
        artifacts,
    };
    let text = toml::to_string_pretty(&provenance)
        .map_err(|e| error(format!("failed to encode provenance: {e}")))?;
    fs::write(dir.join(".ovm-provenance.toml"), text)
        .map_err(|e| io_error("failed to write install provenance", e))
}

fn install_artifact(file: String, url: String, checksum: Option<String>) -> InstallArtifact {
    InstallArtifact {
        file,
        url,
        checksum,
    }
}

#[derive(Debug)]
pub enum FetchError {
    Message(String),
}

impl std::fmt::Display for FetchError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Message(message) => f.write_str(message),
        }
    }
}

impl std::error::Error for FetchError {}

type FetchResult<T> = Result<T, FetchError>;

fn error(message: impl Into<String>) -> FetchError {
    FetchError::Message(message.into())
}

fn io_error(context: &str, err: io::Error) -> FetchError {
    error(format!("{context}: {err}"))
}

static CANCELLATION_REQUESTED: AtomicBool = AtomicBool::new(false);
type ProgressHandler = Box<dyn Fn(String) + Send + Sync>;
static PROGRESS_HANDLER: std::sync::Mutex<Option<ProgressHandler>> = std::sync::Mutex::new(None);

pub fn set_progress_handler(handler: Option<ProgressHandler>) {
    if let Ok(mut current) = PROGRESS_HANDLER.lock() {
        *current = handler;
    }
}

fn progress(message: impl Into<String>) {
    if let Ok(current) = PROGRESS_HANDLER.lock()
        && let Some(handler) = current.as_ref()
    {
        handler(message.into());
    }
}

pub fn request_cancellation() {
    CANCELLATION_REQUESTED.store(true, Ordering::Relaxed);
}

pub fn clear_cancellation() {
    CANCELLATION_REQUESTED.store(false, Ordering::Relaxed);
}

fn cancellation_requested() -> bool {
    CANCELLATION_REQUESTED.load(Ordering::Relaxed)
}

fn cancellable_status(
    command: &mut Command,
    context: &str,
) -> FetchResult<std::process::ExitStatus> {
    let mut child = command
        .spawn()
        .map_err(|e| io_error(&format!("failed to start {context}"), e))?;
    loop {
        if cancellation_requested() {
            let _ = child.kill();
            let _ = child.wait();
            return Err(error(format!("{context} cancelled")));
        }
        match child.try_wait() {
            Ok(Some(status)) => return Ok(status),
            Ok(None) => std::thread::sleep(std::time::Duration::from_millis(50)),
            Err(err) => return Err(io_error(&format!("failed to wait for {context}"), err)),
        }
    }
}

fn format_bytes(bytes: u64) -> String {
    const UNITS: &[&str] = &["B", "KiB", "MiB", "GiB"];
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{bytes} {}", UNITS[unit])
    } else {
        format!("{value:.1} {}", UNITS[unit])
    }
}

/// Wait for a curl download while reporting byte-level progress: the
/// partially written temporary file is the ground truth for bytes received,
/// and the rate comes from consecutive samples one second apart.
fn download_with_progress(
    command: &mut Command,
    temporary: &Path,
    file_name: &str,
    total: Option<u64>,
) -> FetchResult<std::process::ExitStatus> {
    let mut child = command
        .spawn()
        .map_err(|e| io_error("failed to start download", e))?;
    let mut last_report = std::time::Instant::now();
    let mut last_size = 0u64;
    loop {
        if cancellation_requested() {
            let _ = child.kill();
            let _ = child.wait();
            return Err(error("download cancelled"));
        }
        match child.try_wait() {
            Ok(Some(status)) => return Ok(status),
            Ok(None) => {
                let size = fs::metadata(temporary).map(|meta| meta.len()).unwrap_or(0);
                let elapsed = last_report.elapsed();
                if elapsed >= std::time::Duration::from_secs(1) && size != last_size {
                    let rate = (size - last_size) as f64 / elapsed.as_secs_f64();
                    let transferred = match total {
                        Some(total) if total > 0 => {
                            let percent = size.saturating_mul(100) / total;
                            format!(
                                "{}/{} ({percent}%)",
                                format_bytes(size),
                                format_bytes(total)
                            )
                        }
                        _ => format_bytes(size),
                    };
                    progress(format!(
                        "downloading {file_name}: {transferred} @ {}/s",
                        format_bytes(rate as u64)
                    ));
                    last_report = std::time::Instant::now();
                    last_size = size;
                }
                std::thread::sleep(std::time::Duration::from_millis(100));
            }
            Err(err) => return Err(io_error("failed to wait for download", err)),
        }
    }
}

pub fn remote_versions(tool: &str) -> FetchResult<Vec<String>> {
    let Some(runtime) = Runtime::from_tool(tool) else {
        return Err(error(format!("no remote version provider for `{tool}`")));
    };
    match runtime {
        Runtime::Node => node_versions(),
        Runtime::Python => python_versions(),
        Runtime::Go => go_versions(),
        Runtime::Rust => rust_versions(),
        Runtime::Java => java_versions(),
        Runtime::Kotlin => kotlin_versions(),
        Runtime::Swift => Err(error(
            "no remote version provider for `swift`; Swift toolchains are installed with swiftly",
        )),
        Runtime::Bun => bun_versions(),
        Runtime::Deno => deno_versions(),
        Runtime::Uv => uv_versions(),
        Runtime::Ruby => ruby_versions(),
        Runtime::Gradle => gradle_versions(),
        Runtime::AndroidSdk => android_repository_versions("cmdline-tools"),
        Runtime::AndroidNdk => android_repository_versions("ndk"),
        Runtime::DotNet => dotnet_versions(),
    }
}

/// A remote version annotated with whatever release metadata the upstream
/// index publishes. Fields are absent rather than guessed when the upstream
/// does not provide them.
#[derive(Clone, Debug, Serialize)]
pub struct RemoteVersion {
    pub version: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub date: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    pub prerelease: bool,
}

impl RemoteVersion {
    fn heuristic(version: String) -> Self {
        let prerelease = version.contains('-');
        Self {
            version,
            date: None,
            label: None,
            prerelease,
        }
    }
}

fn node_version_info() -> FetchResult<Vec<RemoteVersion>> {
    let body = download_string("https://nodejs.org/dist/index.json")?;
    let releases: Vec<NodeRelease> = serde_json::from_str(&body)
        .map_err(|e| error(format!("invalid Node.js release index: {e}")))?;
    Ok(releases
        .into_iter()
        .map(|release| {
            let version = release.version.trim_start_matches('v').to_string();
            let label = match &release.lts {
                serde_json::Value::String(codename) => Some(format!("LTS {codename}")),
                _ => None,
            };
            RemoteVersion {
                prerelease: version.contains('-'),
                version,
                date: release.date,
                label,
            }
        })
        .collect())
}

fn github_version_info(
    repo: &str,
    per_page: usize,
    pages: usize,
    version_of: impl Fn(&GithubRelease) -> Option<String>,
) -> FetchResult<Vec<RemoteVersion>> {
    let mut versions = Vec::new();
    for release in github_releases(repo, per_page, pages)? {
        if let Some(version) = version_of(&release) {
            versions.push(RemoteVersion {
                version,
                date: release.published_at.clone(),
                label: None,
                prerelease: release.prerelease,
            });
        }
    }
    versions.sort_by(|a, b| compare_versions(&b.version, &a.version));
    let mut seen = std::collections::HashSet::new();
    versions.retain(|version| seen.insert(version.version.clone()));
    Ok(versions)
}

fn python_version_info() -> FetchResult<Vec<RemoteVersion>> {
    let mut versions = Vec::new();
    for release in python_releases(3)? {
        for asset in &release.assets {
            if let Some(version) = parse_cpython_asset_version_variant(&asset.name) {
                versions.push(RemoteVersion {
                    prerelease: release.prerelease,
                    version,
                    date: release.published_at.clone(),
                    label: None,
                });
            }
        }
    }
    versions.sort_by(|a, b| compare_versions(&b.version, &a.version));
    let mut seen = std::collections::HashSet::new();
    versions.retain(|version| seen.insert(version.version.clone()));
    Ok(versions)
}

/// Remote versions with upstream release metadata where the index provides
/// it: Node.js dates and LTS codenames, GitHub-backed runtimes publish dates
/// and accurate prerelease flags, Rust channel labels.
pub fn remote_version_info(tool: &str) -> FetchResult<Vec<RemoteVersion>> {
    let Some(runtime) = Runtime::from_tool(tool) else {
        return Err(error(format!("no remote version provider for `{tool}`")));
    };
    match runtime {
        Runtime::Node => node_version_info(),
        Runtime::Python => python_version_info(),
        Runtime::Kotlin => github_version_info("JetBrains/kotlin", 30, 3, kotlin_release_version),
        Runtime::Bun => github_version_info("oven-sh/bun", 30, 2, |release| {
            release.tag_name.strip_prefix("bun-v").map(str::to_string)
        }),
        Runtime::Uv => github_version_info("astral-sh/uv", 30, 2, |release| {
            (release
                .tag_name
                .chars()
                .next()
                .is_some_and(|c| c.is_ascii_digit())
                && release
                    .assets
                    .iter()
                    .any(|asset| asset.name.starts_with("uv-") && asset.name.ends_with(".tar.gz")))
            .then(|| release.tag_name.clone())
        }),
        Runtime::Deno => github_version_info("denoland/deno", 30, 2, |release| {
            let tag = release.tag_name.trim_start_matches('v');
            (release.tag_name.starts_with('v')
                && tag.chars().next().is_some_and(|c| c.is_ascii_digit())
                && release
                    .assets
                    .iter()
                    .any(|asset| asset.name.starts_with("deno-") && asset.name.ends_with(".zip")))
            .then(|| tag.to_string())
        }),
        Runtime::Rust => Ok(remote_versions(tool)?
            .into_iter()
            .map(|version| {
                let label = matches!(version.as_str(), "stable" | "beta" | "nightly")
                    .then(|| "channel".to_string());
                RemoteVersion {
                    version,
                    date: None,
                    label,
                    prerelease: false,
                }
            })
            .collect()),
        _ => Ok(remote_versions(tool)?
            .into_iter()
            .map(RemoteVersion::heuristic)
            .collect()),
    }
}

pub fn resolve_remote(tool: &str, req: &str) -> FetchResult<String> {
    let Some(runtime) = Runtime::from_tool(tool) else {
        return Err(error(format!("no remote version provider for `{tool}`")));
    };
    let normalized = runtime.normalize(req);
    if runtime == Runtime::Rust && matches!(normalized.as_str(), "stable" | "beta" | "nightly") {
        return Ok(normalized);
    }
    if runtime == Runtime::Node && normalized == "lts" {
        return node_latest_lts();
    }
    if runtime == Runtime::Rust {
        return if normalized == "latest" {
            Ok("stable".to_string())
        } else {
            Ok(normalized)
        };
    }
    if runtime == Runtime::Java
        && let Some((base, variant)) = normalized.split_once('+')
    {
        if !matches!(variant, "jdk" | "jre") {
            return Err(error(format!(
                "unsupported Java image variant `{variant}`; use +jdk or +jre"
            )));
        }
        let resolved = resolve_remote(tool, base)?;
        return Ok(format!("{resolved}+{variant}"));
    }
    if looks_exact(&normalized) && normalized != "latest" {
        return Ok(normalized);
    }
    let versions = remote_versions(runtime.canonical())?;
    if normalized == "latest" {
        return versions
            .iter()
            .filter(|version| !version.contains('+'))
            .find(|version| !version.contains('-'))
            .or_else(|| versions.first())
            .cloned()
            .ok_or_else(|| error(format!("no remote {} versions found", runtime.canonical())));
    }
    let requested_variant = normalized.split_once('+').map(|(_, variant)| variant);
    versions
        .into_iter()
        .filter(|version| match requested_variant {
            Some(variant) => version.split_once('+').map(|(_, found)| found) == Some(variant),
            None => !version.contains('+'),
        })
        .filter(|version| normalized.contains('-') || !version.contains('-'))
        .filter(|version| satisfies_req(version, &normalized))
        .max_by(|a, b| compare_versions(a, b))
        .ok_or_else(|| {
            error(format!(
                "no remote {} version matches `{req}`",
                runtime.canonical()
            ))
        })
}

fn looks_exact(version: &str) -> bool {
    version
        .split(['-', '+'])
        .next()
        .unwrap_or(version)
        .split('.')
        .count()
        >= 3
}

fn satisfies_req(version: &str, req: &str) -> bool {
    Version::parse(version).is_ok_and(|parsed| parsed.satisfies(req))
}

fn compare_versions(a: &str, b: &str) -> std::cmp::Ordering {
    match (Version::parse(a), Version::parse(b)) {
        (Ok(a), Ok(b)) => a.cmp(&b),
        _ => a.cmp(b),
    }
}

/// Remove duplicate versions regardless of adjacency: variants such as
/// `3.13.1+freethreaded` compare equal to their plain core, so a stable
/// numeric sort does not reliably place identical strings next to each other
/// for `dedup` to work.
fn dedup_versions(versions: &mut Vec<String>) {
    let mut seen = std::collections::HashSet::new();
    versions.retain(|version| seen.insert(version.clone()));
}

pub fn install(paths: &OpenVmPaths, tool: &str, version: &str) -> FetchResult<PathBuf> {
    let Some(runtime) = Runtime::from_tool(tool) else {
        return Err(error(format!("no installer for `{tool}`")));
    };
    let canonical = runtime.canonical();
    let dir = paths.install_dir(canonical, version);
    if install_present(paths, runtime, version) {
        return Ok(dir);
    }
    if recover_interrupted_install(&dir)? && install_present(paths, runtime, version) {
        return Ok(dir);
    }
    if let Some(parent) = dir.parent() {
        fs::create_dir_all(parent).map_err(|e| io_error("failed to create install parent", e))?;
    }
    let process_id = std::process::id();
    let staging = dir.with_file_name(format!(".{version}.tmp-{process_id}"));
    if staging.exists() {
        fs::remove_dir_all(&staging).map_err(|e| io_error("failed to clean install staging", e))?;
    }
    let result = match runtime {
        Runtime::Node => install_node(paths, version, &staging),
        Runtime::Python => install_python(paths, version, &staging),
        Runtime::Go => install_go(paths, version, &staging),
        Runtime::Rust => install_rust(paths, version, &staging),
        Runtime::Java => install_java(paths, version, &staging),
        Runtime::Kotlin => install_kotlin(paths, version, &staging),
        Runtime::Swift => Err(error(
            "Swift toolchains cannot be installed by ovm; use swiftly (https://swift.org/install)",
        )),
        Runtime::Bun => install_bun(paths, version, &staging),
        Runtime::Deno => install_deno(paths, version, &staging),
        Runtime::Ruby => install_ruby(paths, version, &dir),
        Runtime::Uv => install_uv(paths, version, &staging),
        Runtime::Gradle => install_gradle(paths, version, &staging),
        Runtime::AndroidSdk => install_android_sdk(paths, version, &staging),
        Runtime::AndroidNdk => install_android_ndk(paths, version, &staging),
        Runtime::DotNet => install_dotnet(paths, version, &staging),
    };
    if let Err(err) = result {
        let _ = fs::remove_dir_all(&staging);
        // Ruby compiles straight into the final prefix (see install_ruby), so a
        // failed build can leave a partial install tree that must not resolve.
        // Other runtimes build in staging, where the final directory — possibly
        // a working previous install — is never touched on failure.
        if matches!(runtime, Runtime::Ruby) {
            let _ = fs::remove_dir_all(&dir);
        }
        return Err(err);
    }
    if matches!(runtime, Runtime::Ruby) {
        // ruby-build compiles in its own temporary build tree and only
        // populates the prefix during `make install`, so the staging rename
        // is unnecessary — and harmful, because compiled-in library and
        // shebang paths would keep pointing at the staging directory.
        let _ = fs::remove_dir_all(&staging);
        return Ok(dir);
    }
    commit_staged_install(&staging, &dir)?;
    Ok(dir)
}

/// Restore the preserved copy when a process was interrupted in the small
/// directory-replacement window before a staged install could be activated.
fn recover_interrupted_install(dir: &Path) -> FetchResult<bool> {
    if dir.exists() {
        return Ok(false);
    }
    let Some(parent) = dir.parent() else {
        return Ok(false);
    };
    let Some(version) = dir.file_name().and_then(|name| name.to_str()) else {
        return Ok(false);
    };
    let prefix = format!(".{version}.backup-");
    let mut backups: Vec<PathBuf> = match fs::read_dir(parent) {
        Ok(entries) => entries
            .flatten()
            .map(|entry| entry.path())
            .filter(|path| {
                path.file_name()
                    .and_then(|name| name.to_str())
                    .is_some_and(|name| name.starts_with(&prefix))
            })
            .collect(),
        Err(_) => return Ok(false),
    };
    backups.sort();
    let Some(backup) = backups.pop() else {
        return Ok(false);
    };
    fs::rename(&backup, dir).map_err(|e| io_error("failed to restore interrupted install", e))?;
    Ok(true)
}

/// Move a fully verified staging install into place. A pre-existing final
/// directory is moved aside first and restored if activation fails, so a
/// corrupt replacement never destroys the only recoverable copy. Directory
/// replacement cannot be a single atomic rename on any supported platform, but
/// staging keeps incomplete downloads and extractions invisible to resolution.
/// Rename with retry: on Windows, freshly executed binaries inside the
/// staging tree (corepack/npm invocations during install) can hold file locks
/// briefly after process exit, and antivirus scanners compound the delay, so
/// the first rename attempt intermittently fails with access-denied.
fn rename_with_retry(from: &Path, to: &Path) -> std::io::Result<()> {
    let mut attempt = 0;
    loop {
        match fs::rename(from, to) {
            Ok(()) => return Ok(()),
            Err(error) => {
                attempt += 1;
                if attempt >= 5 || !cfg!(windows) {
                    return Err(error);
                }
                std::thread::sleep(std::time::Duration::from_millis(400 * attempt));
            }
        }
    }
}

fn commit_staged_install(staging: &Path, dir: &Path) -> FetchResult<()> {
    if !dir.exists() {
        return rename_with_retry(staging, dir)
            .map_err(|e| io_error("failed to activate install", e));
    }
    let backup = dir.with_file_name(format!(
        ".{}.backup-{}",
        dir.file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("install"),
        std::process::id()
    ));
    if backup.exists() {
        fs::remove_dir_all(&backup).map_err(|e| io_error("failed to clean install backup", e))?;
    }
    rename_with_retry(dir, &backup)
        .map_err(|e| io_error("failed to preserve existing install", e))?;
    if let Err(err) = rename_with_retry(staging, dir) {
        let _ = rename_with_retry(&backup, dir);
        let _ = fs::remove_dir_all(staging);
        return Err(io_error("failed to activate staged install", err));
    }
    let _ = fs::remove_dir_all(&backup);
    Ok(())
}

pub fn install_present(paths: &OpenVmPaths, runtime: Runtime, version: &str) -> bool {
    let dir = paths.install_dir(runtime.canonical(), version);
    match runtime {
        Runtime::Rust => rustup_installed(paths, version),
        Runtime::Python if cfg!(windows) => dir.join("python.exe").is_file(),
        Runtime::Node => executable_in_bin(&dir, "node").is_file(),
        Runtime::Python => executable_in_bin(&dir, "python3").is_file(),
        Runtime::Go => executable_in_bin(&dir, "go").is_file(),
        Runtime::Java => executable_in_bin(&dir, "java").is_file(),
        Runtime::Kotlin => executable_in_bin(&dir, "kotlinc").is_file(),
        Runtime::Bun => executable_in_bin(&dir, "bun").is_file(),
        Runtime::Deno => executable_in_bin(&dir, "deno").is_file(),
        Runtime::Uv => executable_in_bin(&dir, "uv").is_file(),
        Runtime::Gradle => executable_in_bin(&dir, "gradle").is_file(),
        Runtime::AndroidSdk => platform_executable_path(
            &dir.join("cmdline-tools").join("latest").join("bin"),
            "sdkmanager",
        )
        .is_file(),
        Runtime::AndroidNdk => platform_executable_path(&dir, "ndk-build").is_file(),
        Runtime::DotNet => platform_executable_path(&dir, "dotnet").is_file(),
        Runtime::Ruby => executable_in_bin(&dir, "ruby").is_file(),
        Runtime::Swift => false,
    }
}

fn self_update_target() -> FetchResult<&'static str> {
    match (std::env::consts::OS, std::env::consts::ARCH) {
        ("macos", "aarch64") => Ok("aarch64-apple-darwin"),
        ("macos", "x86_64") => Ok("x86_64-apple-darwin"),
        ("linux", "aarch64") if cfg!(target_env = "musl") => Ok("aarch64-unknown-linux-musl"),
        ("linux", "aarch64") => Ok("aarch64-unknown-linux-gnu"),
        ("linux", "x86_64") if cfg!(target_env = "musl") => Ok("x86_64-unknown-linux-musl"),
        ("linux", "x86_64") => Ok("x86_64-unknown-linux-gnu"),
        ("windows", "aarch64") => Ok("aarch64-pc-windows-msvc"),
        ("windows", "x86_64") => Ok("x86_64-pc-windows-msvc"),
        (os, arch) => Err(error(format!(
            "unsupported self-update target: {arch}-{os}"
        ))),
    }
}

/// Download a checksum-verified release CLI binary and retain the
/// previous binary beside it as `<name>.backup` for manual rollback.
pub fn self_update(tag: Option<&str>) -> FetchResult<PathBuf> {
    if cfg!(windows) {
        return Err(error(
            "self-update is not supported on Windows yet; download the release binary manually",
        ));
    }
    let target = self_update_target()?;
    let asset = if target.ends_with("windows-msvc") {
        format!("ovm-{target}.exe")
    } else {
        format!("ovm-{target}")
    };
    let release = tag.map_or_else(
        || "latest/download".to_string(),
        |tag| format!("download/{tag}"),
    );
    let base = format!("https://github.com/hieudoanm/open.version.manager/releases/{release}");
    let checksums = download_string(&format!("{base}/SHA256SUMS"))?;
    let checksum = parse_checksums(&checksums, &asset)
        .ok_or_else(|| error(format!("release checksums do not contain {asset}")))?;
    let url = format!("{base}/{asset}");
    let cache = std::env::temp_dir().join("ovm-self-update");
    let archive = cache.join(&asset);
    if archive.exists() {
        fs::remove_file(&archive).map_err(|e| io_error("failed to refresh update cache", e))?;
    }
    download_file_once(&url, &archive)?;
    verify_download(&archive, &checksum)?;

    let current = std::env::current_exe()
        .and_then(|path| path.canonicalize())
        .map_err(|e| io_error("failed to locate current ovm binary", e))?;
    let staging = current.with_extension(format!("new-{}", std::process::id()));
    let backup = current.with_extension("backup");
    fs::copy(&archive, &staging).map_err(|e| io_error("failed to stage update", e))?;
    make_executable(&staging)?;
    if backup.exists() {
        fs::remove_file(&backup).map_err(|e| io_error("failed to replace update backup", e))?;
    }
    fs::rename(&current, &backup).map_err(|e| io_error("failed to retain previous binary", e))?;
    if let Err(err) = fs::rename(&staging, &current) {
        let _ = fs::rename(&backup, &current);
        return Err(io_error("failed to install updated binary", err));
    }
    let _ = fs::remove_file(&staging);
    Ok(backup)
}

pub fn uninstall(paths: &OpenVmPaths, tool: &str, version: &str) -> FetchResult<()> {
    if Runtime::from_tool(tool) == Some(Runtime::Rust) && rustup_bin(paths).is_file() {
        let status = Command::new(rustup_bin(paths))
            .args(["toolchain", "uninstall", version])
            .env("RUSTUP_HOME", rustup_home(paths))
            .env("CARGO_HOME", cargo_home(paths))
            .status()
            .map_err(|e| io_error("failed to run rustup uninstall", e))?;
        if !status.success() {
            return Err(error(format!(
                "rustup failed to uninstall Rust toolchain {version}"
            )));
        }
    }
    let dir = paths.install_dir(tool, version);
    if dir.exists() {
        fs::remove_dir_all(&dir).map_err(|e| io_error("failed to remove install", e))?;
    }
    Ok(())
}

fn install_node(paths: &OpenVmPaths, version: &str, dir: &Path) -> FetchResult<()> {
    let os = node_os()?;
    let arch = host_arch()?;
    let extension = if cfg!(windows) { "zip" } else { "tar.gz" };
    let artifact = format!("node-v{version}-{os}-{arch}.{extension}");
    let url = format!("https://nodejs.org/dist/v{version}/{artifact}");
    let checksums = download_string(&format!(
        "https://nodejs.org/dist/v{version}/SHASUMS256.txt"
    ))?;
    let checksum = parse_checksums(&checksums, &artifact)
        .ok_or_else(|| error(format!("no checksum found for {artifact}")))?;
    let archive = paths.cache_dir().join(&artifact);
    download_file_once(&url, &archive)?;
    verify_download(&archive, &checksum)?;
    if cfg!(windows) {
        extract_zip(&archive, dir)?;
        move_root_files_into_bin(dir)?;
    } else {
        extract_tar_gz(&archive, dir)?;
    }
    require_file(
        &executable_in_bin(dir, "node"),
        "Node.js install did not contain bin/node",
    )?;
    enable_corepack(dir);
    write_provenance(
        dir,
        "node",
        version,
        vec![install_artifact(artifact, url, Some(checksum))],
    )
}

fn enable_corepack(dir: &Path) {
    let bin = dir.join("bin");
    // corepack is a shell script on unix and a .cmd pair on Windows; resolve
    // through the platform-aware lookup in both cases.
    let mut corepack = platform_executable_path(&bin, "corepack");
    let current_path = std::env::var("PATH").unwrap_or_default();
    let separator = if cfg!(windows) { ";" } else { ":" };
    let path = format!("{}{separator}{current_path}", bin.display());
    // Node.js 25+ no longer bundles corepack. Install it into the toolchain
    // with the bundled npm so the corepack-backed pnpm/yarn shims keep working
    // regardless of the upstream archive layout.
    if !corepack.is_file() {
        if offline_enabled() {
            eprintln!(
                "ovm: warning: Node.js install does not bundle corepack and offline mode forbids installing it; pnpm/yarn unavailable"
            );
            return;
        }
        let npm = platform_executable_path(&bin, "npm");
        // npm's default global prefix is the install root on unix but
        // %APPDATA%\npm on Windows — pass it explicitly. Windows places shim
        // scripts directly in the prefix (no bin/ subdirectory), so the
        // prefix must be the bin dir itself there.
        let prefix = if cfg!(windows) {
            bin.clone()
        } else {
            dir.to_path_buf()
        };
        let prefix_arg = format!("--prefix={}", prefix.display());
        progress("installing corepack into the Node.js toolchain".to_string());
        match Command::new(&npm)
            .args(["install", "--global", "corepack", &prefix_arg])
            .env("PATH", &path)
            .status()
        {
            Ok(status) if status.success() => {
                corepack = platform_executable_path(&bin, "corepack");
                if !corepack.is_file() {
                    eprintln!("ovm: warning: failed to install corepack; pnpm/yarn unavailable");
                    return;
                }
            }
            _ => {
                eprintln!("ovm: warning: failed to install corepack; pnpm/yarn unavailable");
                return;
            }
        }
    }
    match Command::new(&corepack)
        .arg("enable")
        .arg("--install-directory")
        .arg(&bin)
        .env("PATH", &path)
        .status()
    {
        Ok(status) if status.success() => {}
        Ok(_) => eprintln!(
            "ovm: warning: corepack enable failed; pnpm/yarn will use the corepack fallback"
        ),
        Err(error) => eprintln!(
            "ovm: warning: failed to run corepack enable: {error}; pnpm/yarn will use the corepack fallback"
        ),
    }
}

fn install_go(paths: &OpenVmPaths, version: &str, dir: &Path) -> FetchResult<()> {
    let os = host_os()?;
    // Go upstream names x86_64 artifacts "amd64", unlike node/java/bun
    // which use the "x64" spelling host_arch() returns.
    let arch = match host_arch()? {
        "x64" => "amd64",
        other => other,
    };
    let extension = if cfg!(windows) { "zip" } else { "tar.gz" };
    let artifact = format!("go{version}.{os}-{arch}.{extension}");
    let url = format!("https://go.dev/dl/{artifact}");
    let checksum = download_string(&format!("https://dl.google.com/go/{artifact}.sha256"))?;
    let archive = paths.cache_dir().join(&artifact);
    download_file_once(&url, &archive)?;
    verify_download(&archive, &checksum)?;
    if cfg!(windows) {
        extract_zip(&archive, dir)?;
    } else {
        extract_tar_gz(&archive, dir)?;
    }
    require_file(
        &executable_in_bin(dir, "go"),
        "Go install did not contain bin/go",
    )?;
    write_provenance(
        dir,
        "go",
        version,
        vec![install_artifact(
            artifact,
            url,
            Some(checksum.trim().to_string()),
        )],
    )
}

/// Rewrite python-build-standalone's baked-in build prefix (`/install`) to the
/// real install directory. pyo3, setuptools and sysconfig consumers read
/// `_sysconfigdata`/`config-*/Makefile` verbatim — unpatched, every native
/// link step searches `-L /install/lib`, which does not exist. uv performs
/// the same relocation when it installs these distributions. Replacement is
/// boundary-aware so lookalikes (`/usr/bin/install`, `make install`) survive.
fn relocate_python_installation(dir: &Path, final_prefix: &Path) -> FetchResult<()> {
    let prefix = final_prefix.to_string_lossy().replace('\\', "/");
    let mut patched = Vec::new();
    let lib = dir.join("lib");
    if let Ok(entries) = fs::read_dir(&lib) {
        for entry in entries.flatten() {
            let version_dir = entry.path();
            if !version_dir.is_dir() {
                continue;
            }
            for candidate in fs::read_dir(&version_dir).into_iter().flatten().flatten() {
                let name = candidate.file_name();
                let name = name.to_string_lossy();
                if name.starts_with("_sysconfigdata") && name.ends_with(".py") {
                    patched.push(candidate.path());
                }
                if name.starts_with("config-") {
                    let makefile = candidate.path().join("Makefile");
                    if makefile.is_file() {
                        patched.push(makefile);
                    }
                }
            }
            // stale bytecode must not shadow the patched source
            let pycache = version_dir.join("__pycache__");
            if let Ok(cache_entries) = fs::read_dir(&pycache) {
                for cache in cache_entries.flatten() {
                    let name = cache.file_name();
                    if name.to_string_lossy().starts_with("_sysconfigdata") {
                        let _ = fs::remove_file(cache.path());
                    }
                }
            }
        }
    }
    for path in patched {
        let text =
            fs::read_to_string(&path).map_err(|e| io_error("failed to read sysconfig data", e))?;
        fs::write(&path, relocate_install_prefix(&text, &prefix))
            .map_err(|e| io_error("failed to rewrite sysconfig data", e))?;
    }
    Ok(())
}

fn relocate_install_prefix(text: &str, prefix: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(index) = rest.find("/install") {
        let before = &rest[..index];
        let at = &rest[index..];
        let boundary_before = before
            .chars()
            .last()
            .is_none_or(|c| matches!(c, '\'' | '"' | ' ' | '\t' | '=' | ':' | '\n' | '('));
        let after = &at["/install".len()..];
        let boundary_after = after
            .chars()
            .next()
            .is_none_or(|c| matches!(c, '/' | '\'' | '"' | ' ' | '\t' | ':' | '\n' | ')'));
        out.push_str(before);
        if boundary_before && boundary_after {
            out.push_str(prefix);
            rest = after;
        } else {
            out.push_str("/install");
            rest = after;
        }
    }
    out.push_str(rest);
    out
}

fn install_python(paths: &OpenVmPaths, version: &str, dir: &Path) -> FetchResult<()> {
    let asset = python_asset(version)?;
    let archive = paths.cache_dir().join(&asset.name);
    download_file_once(&asset.browser_download_url, &archive)?;
    let checksum = asset
        .digest
        .as_deref()
        .and_then(|digest| digest.strip_prefix("sha256:"))
        .map(ToOwned::to_owned);
    if let Some(hex_digest) = checksum.as_deref() {
        verify_download(&archive, hex_digest)?;
    }
    extract_tar_gz(&archive, dir)?;
    // The tree is renamed verbatim from staging to the final prefix at
    // activation, so relocation must write the FINAL path even though the
    // content still lives in staging — same trap as the ruby staging compile.
    // Scan the staging tree but write the final prefix: content is renamed
    // verbatim at activation, so paths must point at where they WILL live.
    relocate_python_installation(
        dir,
        &paths.install_dir(Runtime::Python.canonical(), version),
    )?;
    if cfg!(windows) {
        require_file(
            &dir.join("python.exe"),
            "Python install did not contain python.exe",
        )?;
    } else {
        require_file(
            &executable_in_bin(dir, "python3"),
            "Python install did not contain bin/python3",
        )?;
    }
    write_provenance(
        dir,
        "python",
        version,
        vec![install_artifact(
            asset.name,
            asset.browser_download_url,
            checksum,
        )],
    )
}

fn install_rust(paths: &OpenVmPaths, version: &str, dir: &Path) -> FetchResult<()> {
    if offline_enabled() && !rustup_installed(paths, version) {
        return Err(error(
            "offline Rust installation is unsupported because rustup performs its own downloads",
        ));
    }
    ensure_rustup(paths, Some(version))?;
    let mut command = Command::new(rustup_bin(paths));
    command
        .args(["toolchain", "install", version, "--profile", "minimal"])
        .env("RUSTUP_HOME", rustup_home(paths))
        .env("CARGO_HOME", cargo_home(paths));
    progress(format!("installing Rust toolchain {version} with rustup"));
    let status = cancellable_status(&mut command, "rustup toolchain install")?;
    if !status.success() {
        return Err(error(format!(
            "rustup failed to install Rust toolchain {version}"
        )));
    }
    let mut component_command = Command::new(rustup_bin(paths));
    component_command.args(["component", "add", "rustfmt", "clippy"]);
    for extra in std::env::var("OVM_RUST_COMPONENTS")
        .unwrap_or_default()
        .split(',')
        .map(str::trim)
        .filter(|component| !component.is_empty())
    {
        component_command.arg(extra);
    }
    component_command
        .args(["--toolchain", version])
        .env("RUSTUP_HOME", rustup_home(paths))
        .env("CARGO_HOME", cargo_home(paths));
    let components = cancellable_status(&mut component_command, "rustup component install");
    match components {
        Ok(status) if status.success() => {}
        Ok(_) => eprintln!(
            "ovm: warning: failed to install rustfmt/clippy for Rust {version}; run `ovm component add rustfmt clippy --toolchain {version}`"
        ),
        Err(err) => {
            eprintln!("ovm: warning: failed to install rustfmt/clippy for Rust {version}: {err}")
        }
    }
    // Honor the nearest rust-toolchain.toml like rustup itself would: the
    // channel selects the toolchain (already resolved by the pin), and its
    // components/targets are provisioned into it. Unlike the rustfmt/clippy
    // convenience defaults above, a spec the project declares is a hard
    // requirement — a missing target breaks the project build anyway.
    if let Ok(cwd) = std::env::current_dir()
        && let Some(spec) = ovm_core::config::discover_rust_toolchain_spec(&cwd)
    {
        let mut declared = spec.components.clone();
        declared.retain(|component| component != "rustfmt" && component != "clippy");
        if !declared.is_empty() {
            progress(format!(
                "adding rust-toolchain.toml components: {}",
                declared.join(" ")
            ));
            let mut command = Command::new(rustup_bin(paths));
            command.arg("component").arg("add");
            for component in &declared {
                command.arg(component);
            }
            command
                .args(["--toolchain", version])
                .env("RUSTUP_HOME", rustup_home(paths))
                .env("CARGO_HOME", cargo_home(paths));
            let status = cancellable_status(&mut command, "rustup component add")?;
            if !status.success() {
                return Err(error(format!(
                    "rustup failed to add rust-toolchain.toml components ({}) for Rust {version}",
                    declared.join(" ")
                )));
            }
        }
        if !spec.targets.is_empty() {
            progress(format!(
                "adding rust-toolchain.toml targets: {}",
                spec.targets.join(" ")
            ));
            let mut command = Command::new(rustup_bin(paths));
            command.arg("target").arg("add");
            for target in &spec.targets {
                command.arg(target);
            }
            command
                .args(["--toolchain", version])
                .env("RUSTUP_HOME", rustup_home(paths))
                .env("CARGO_HOME", cargo_home(paths));
            let status = cancellable_status(&mut command, "rustup target add")?;
            if !status.success() {
                return Err(error(format!(
                    "rustup failed to add rust-toolchain.toml targets ({}) for Rust {version}",
                    spec.targets.join(" ")
                )));
            }
        }
    }
    fs::create_dir_all(dir).map_err(|e| io_error("failed to record Rust install", e))?;
    write_provenance(dir, "rust", version, Vec::new())
}

pub fn rustup_target_command(
    paths: &OpenVmPaths,
    toolchain: &str,
    args: &[&str],
) -> FetchResult<std::process::ExitStatus> {
    rustup_management_command(paths, "target", toolchain, args)
}

pub fn rustup_component_command(
    paths: &OpenVmPaths,
    toolchain: &str,
    args: &[&str],
) -> FetchResult<std::process::ExitStatus> {
    rustup_management_command(paths, "component", toolchain, args)
}

fn rustup_management_command(
    paths: &OpenVmPaths,
    noun: &str,
    toolchain: &str,
    args: &[&str],
) -> FetchResult<std::process::ExitStatus> {
    ensure_rustup(paths, None)?;
    let mut command = Command::new(rustup_bin(paths));
    command
        .arg(noun)
        .args(args)
        .arg("--toolchain")
        .arg(toolchain)
        .env("RUSTUP_HOME", rustup_home(paths))
        .env("CARGO_HOME", cargo_home(paths));
    command
        .status()
        .map_err(|e| io_error("failed to run rustup component", e))
}

pub fn rustup_installed(paths: &OpenVmPaths, toolchain: &str) -> bool {
    rustup_bin(paths).is_file()
        && rustup_home(paths)
            .join("toolchains")
            .read_dir()
            .map(|entries| {
                entries.flatten().any(|entry| {
                    entry
                        .file_name()
                        .to_string_lossy()
                        .starts_with(&format!("{toolchain}-"))
                        || entry.file_name().to_string_lossy() == toolchain
                })
            })
            .unwrap_or(false)
}

pub fn ensure_rustup(paths: &OpenVmPaths, default_toolchain: Option<&str>) -> FetchResult<()> {
    if rustup_bin(paths).is_file() {
        return Ok(());
    }
    let triple = rustup_target_triple()?;
    let installer_name = if cfg!(windows) {
        "rustup-init.exe"
    } else {
        "rustup-init"
    };
    let installer = paths.root.join("tooling").join(installer_name);
    if let Some(parent) = installer.parent() {
        fs::create_dir_all(parent).map_err(|e| io_error("failed to create tooling dir", e))?;
    }
    download_file_once(
        &format!("https://static.rust-lang.org/rustup/dist/{triple}/{installer_name}"),
        &installer,
    )?;
    make_executable(&installer)?;
    let mut command = Command::new(&installer);
    command
        .args(["-y", "--no-modify-path", "--profile", "minimal"])
        .env("RUSTUP_HOME", rustup_home(paths))
        .env("CARGO_HOME", cargo_home(paths));
    if let Some(toolchain) = default_toolchain {
        command.args(["--default-toolchain", toolchain]);
    }
    progress("bootstrapping OVM-local rustup".to_string());
    let status = cancellable_status(&mut command, "rustup-init")?;
    if !status.success() {
        return Err(error("rustup-init failed"));
    }
    Ok(())
}

fn install_java(paths: &OpenVmPaths, version: &str, dir: &Path) -> FetchResult<()> {
    let os = adoptium_os()?;
    let arch = adoptium_arch()?;
    let package = adoptium_package(version, os, arch)?;
    let archive = paths.cache_dir().join(&package.name);
    download_file_once(&package.link, &archive)?;
    verify_download(&archive, &package.checksum)?;
    if cfg!(windows) {
        extract_zip(&archive, dir)?;
    } else {
        extract_tar_gz(&archive, dir)?;
    }
    let home = dir.join("Contents").join("Home");
    if home.is_dir() {
        for entry in fs::read_dir(&home).map_err(|e| io_error("failed to read JDK bundle", e))? {
            let entry = entry.map_err(|e| io_error("failed to read JDK bundle", e))?;
            fs::rename(entry.path(), dir.join(entry.file_name()))
                .map_err(|e| io_error("failed to flatten JDK bundle", e))?;
        }
        fs::remove_dir_all(dir.join("Contents"))
            .map_err(|e| io_error("failed to remove JDK bundle", e))?;
    }
    require_file(
        &executable_in_bin(dir, "java"),
        "Java install did not contain bin/java",
    )?;
    write_provenance(
        dir,
        "java",
        version,
        vec![install_artifact(
            package.name.clone(),
            package.link.clone(),
            Some(package.checksum.clone()),
        )],
    )
}

fn install_kotlin(paths: &OpenVmPaths, version: &str, dir: &Path) -> FetchResult<()> {
    let asset = kotlin_asset(version)?;
    let archive = paths.cache_dir().join(&asset.name);
    download_file_once(&asset.browser_download_url, &archive)?;
    let checksum = asset
        .digest
        .as_deref()
        .and_then(|digest| digest.strip_prefix("sha256:"))
        .map(ToOwned::to_owned);
    if let Some(hex_digest) = checksum.as_deref() {
        verify_download(&archive, hex_digest)?;
    }
    extract_zip(&archive, dir)?;
    require_file(
        &executable_in_bin(dir, "kotlinc"),
        "Kotlin install did not contain bin/kotlinc",
    )?;
    write_provenance(
        dir,
        "kotlin",
        version,
        vec![install_artifact(
            asset.name,
            asset.browser_download_url,
            checksum,
        )],
    )
}

fn adoptium_package(version: &str, os: &str, arch: &str) -> FetchResult<AdoptiumPackage> {
    let (version, image_type) = match version.split_once('+') {
        Some((core, "jre")) => (core, "jre"),
        Some((core, "jdk")) => (core, "jdk"),
        Some((_, variant)) => {
            return Err(error(format!(
                "unsupported Java image variant `{variant}`; use +jdk or +jre"
            )));
        }
        None => (version, "jdk"),
    };
    let feature = java_feature(version)
        .parse::<u32>()
        .map_err(|_| error(format!("invalid Java feature version `{version}`")))?;
    let extension = if cfg!(windows) { ".zip" } else { ".tar.gz" };
    if java_exact_parts(version).is_none() {
        let url = format!(
            "https://api.adoptium.net/v3/assets/latest/{feature}/hotspot?architecture={arch}&heap_size=normal&image_type={image_type}&jvm_impl=hotspot&os={os}&vendor=eclipse"
        );
        let body = download_string(&url)?;
        let releases: Vec<AdoptiumRelease> = serde_json::from_str(&body)
            .map_err(|e| error(format!("invalid Adoptium response: {e}")))?;
        return releases
            .iter()
            .find_map(|release| release.binary.package.clone())
            .filter(|package| package.name.ends_with(extension))
            .ok_or_else(|| {
                error(format!(
                    "no Adoptium JDK archive for Java feature {feature} on {os}/{arch}"
                ))
            });
    }

    let next_feature = feature + 1;
    let range = format!("%5B{feature}%2C{next_feature}%29");
    let url = format!(
        "https://api.adoptium.net/v3/assets/version/{range}?architecture={arch}&heap_size=normal&image_type={image_type}&jvm_impl=hotspot&os={os}&vendor=eclipse&release_type=ga&page_size=100&sort_method=DATE&sort_order=DESC"
    );
    let body = download_string(&url)?;
    let releases: Vec<AdoptiumVersionedRelease> = serde_json::from_str(&body)
        .map_err(|e| error(format!("invalid Adoptium version response: {e}")))?;
    releases
        .iter()
        .filter(|release| adoptium_version_matches(&release.version_data, version))
        .flat_map(|release| release.binaries.iter())
        .find_map(|binary| binary.package.clone())
        .filter(|package| package.name.ends_with(extension))
        .ok_or_else(|| {
            error(format!(
                "no exact Adoptium JDK archive for Java {version} on {os}/{arch}"
            ))
        })
}

fn java_exact_parts(version: &str) -> Option<Vec<u64>> {
    let parts = dotted_version_parts(version);
    (parts.len() >= 3).then_some(parts)
}

fn dotted_version_parts(version: &str) -> Vec<u64> {
    version
        .split(['+', '-'])
        .next()
        .unwrap_or(version)
        .split('.')
        .map(|part| part.parse::<u64>())
        .collect::<Result<Vec<_>, _>>()
        .unwrap_or_default()
}

fn adoptium_version_matches(version_data: &AdoptiumVersionData, requested: &str) -> bool {
    let Some(requested) = java_exact_parts(requested) else {
        return false;
    };
    let openjdk = openjdk_version_parts(&version_data.openjdk_version);
    if !openjdk.is_empty() {
        return openjdk == requested;
    }
    dotted_version_parts(&version_data.semver) == requested
}

fn openjdk_version_parts(version: &str) -> Vec<u64> {
    let core = version.split(['+', '-']).next().unwrap_or(version);
    if let Some((major, update)) = core.split_once('u') {
        return match (major.parse::<u64>(), update.parse::<u64>()) {
            (Ok(major), Ok(update)) => vec![major, 0, update],
            _ => Vec::new(),
        };
    }
    // Java 8 versions are also published as `1.8.0_412`; normalize both the
    // underscore update separator and the leading `1.` so they compare equal
    // to a user-facing `8.0.412` request.
    let mut parts = dotted_version_parts(&core.replace('_', "."));
    if parts.len() >= 3 && parts[0] == 1 && parts[1] == 8 {
        parts.remove(0);
    }
    parts
}

#[derive(Deserialize)]
struct AdoptiumRelease {
    binary: AdoptiumBinary,
}

#[derive(Deserialize)]
struct AdoptiumBinary {
    #[serde(default)]
    package: Option<AdoptiumPackage>,
}

#[derive(Deserialize)]
struct AdoptiumVersionedRelease {
    version_data: AdoptiumVersionData,
    #[serde(default)]
    binaries: Vec<AdoptiumBinary>,
}

#[derive(Deserialize)]
struct AdoptiumVersionData {
    #[serde(default)]
    openjdk_version: String,
    #[serde(default)]
    semver: String,
}

#[derive(Clone, Deserialize)]
struct AdoptiumPackage {
    name: String,
    link: String,
    checksum: String,
}

fn java_feature(version: &str) -> &str {
    version.split('.').next().unwrap_or(version)
}

fn adoptium_os() -> FetchResult<&'static str> {
    match std::env::consts::OS {
        "macos" => Ok("mac"),
        "linux" if cfg!(target_env = "musl") => Ok("alpine-linux"),
        "linux" => Ok("linux"),
        "windows" => Ok("windows"),
        other => Err(error(format!("unsupported operating system: {other}"))),
    }
}

fn adoptium_arch() -> FetchResult<&'static str> {
    match std::env::consts::ARCH {
        "aarch64" => Ok("aarch64"),
        "x86_64" => Ok("x64"),
        other => Err(error(format!("unsupported architecture: {other}"))),
    }
}

fn java_versions() -> FetchResult<Vec<String>> {
    #[derive(Deserialize)]
    struct ReleaseVersions {
        #[serde(default)]
        versions: Vec<AdoptiumVersionData>,
    }
    let mut versions = Vec::new();
    for page in 0..3 {
        let body = download_string(&format!(
            "https://api.adoptium.net/v3/info/release_versions?release_type=ga&page_size=100&page={page}"
        ))?;
        let index: ReleaseVersions = serde_json::from_str(&body)
            .map_err(|e| error(format!("invalid Adoptium version index: {e}")))?;
        if index.versions.is_empty() {
            break;
        }
        versions.extend(
            index
                .versions
                .iter()
                .filter_map(|version| normalize_openjdk_version(&version.openjdk_version)),
        );
    }
    versions.sort_by(|a, b| compare_versions(b, a));
    versions.dedup();
    Ok(versions)
}

fn normalize_openjdk_version(version: &str) -> Option<String> {
    let core = version.split(['+', '-']).next().unwrap_or(version);
    if let Some(update) = core.strip_prefix("1.8.0_") {
        return update
            .parse::<u64>()
            .ok()
            .map(|update| format!("8.0.{update}"));
    }
    (!dotted_version_parts(core).is_empty()).then(|| core.to_string())
}

fn kotlin_versions() -> FetchResult<Vec<String>> {
    let mut versions = Vec::new();
    for release in kotlin_releases(3)? {
        if let Some(version) = kotlin_release_version(&release) {
            versions.push(version);
        }
    }
    versions.sort_by(|a, b| compare_versions(b, a));
    versions.dedup();
    Ok(versions)
}

fn kotlin_release_version(release: &GithubRelease) -> Option<String> {
    let version = release.tag_name.trim().trim_start_matches('v');
    release
        .assets
        .iter()
        .any(|asset| asset.name == format!("kotlin-compiler-{version}.zip"))
        .then(|| version.to_string())
}

fn kotlin_releases(pages: usize) -> FetchResult<Vec<GithubRelease>> {
    let mut all = Vec::new();
    for page in 1..=pages {
        let body = download_string(&format!(
            "https://api.github.com/repos/JetBrains/kotlin/releases?per_page=30&page={page}"
        ))?;
        let releases: Vec<GithubRelease> = serde_json::from_str(&body)
            .map_err(|e| error(format!("invalid Kotlin release index: {e}")))?;
        if releases.is_empty() {
            break;
        }
        all.extend(releases);
    }
    Ok(all)
}

fn kotlin_asset(version: &str) -> FetchResult<GithubAsset> {
    for release in kotlin_releases(5)? {
        for asset in release.assets {
            if asset.name == format!("kotlin-compiler-{version}.zip") {
                return Ok(asset);
            }
        }
    }
    Err(error(format!(
        "no Kotlin compiler release found for {version}"
    )))
}

fn install_bun(paths: &OpenVmPaths, version: &str, dir: &Path) -> FetchResult<()> {
    let release = bun_release(version)?;
    let target = bun_target()?;
    let asset = [target.as_str(), &format!("{target}-baseline")]
        .iter()
        .find_map(|candidate| {
            release
                .assets
                .iter()
                .find(|asset| asset.name == format!("bun-{candidate}.zip"))
        })
        .ok_or_else(|| error(format!("no Bun archive for {target}")))?;
    let archive = paths.cache_dir().join(&asset.name);
    download_file_once(&asset.browser_download_url, &archive)?;
    let mut checksum = None;
    if let Some(shasums) = release
        .assets
        .iter()
        .find(|asset| asset.name == "SHASUMS256.txt")
    {
        let contents = download_string(&shasums.browser_download_url)?;
        if let Some(found) = parse_checksums(&contents, &asset.name) {
            verify_download(&archive, &found)?;
            checksum = Some(found);
        }
    }
    extract_zip(&archive, dir)?;
    move_root_files_into_bin(dir)?;
    link_bunx(dir)?;
    require_file(
        &executable_in_bin(dir, "bun"),
        "Bun install did not contain bin/bun",
    )?;
    write_provenance(
        dir,
        "bun",
        version,
        vec![install_artifact(
            asset.name.clone(),
            asset.browser_download_url.clone(),
            checksum,
        )],
    )
}

fn install_deno(paths: &OpenVmPaths, version: &str, dir: &Path) -> FetchResult<()> {
    let release = deno_release(version)?;
    let target = deno_target_triple()?;
    let asset = release
        .assets
        .iter()
        .find(|asset| asset.name == format!("deno-{target}.zip"))
        .ok_or_else(|| error(format!("no Deno archive for {target}")))?;
    let archive = paths.cache_dir().join(&asset.name);
    download_file_once(&asset.browser_download_url, &archive)?;
    let sums = download_string(&format!("{}.sha256sum", asset.browser_download_url))?;
    let checksum = parse_checksums(&sums, &asset.name)
        .ok_or_else(|| error(format!("no checksum found for {}", asset.name)))?;
    verify_download(&archive, &checksum)?;
    extract_zip(&archive, dir)?;
    move_root_files_into_bin(dir)?;
    require_file(
        &executable_in_bin(dir, "deno"),
        "Deno install did not contain bin/deno",
    )?;
    write_provenance(
        dir,
        "deno",
        version,
        vec![install_artifact(
            asset.name.clone(),
            asset.browser_download_url.clone(),
            Some(checksum),
        )],
    )
}

fn install_ruby(paths: &OpenVmPaths, version: &str, dir: &Path) -> FetchResult<()> {
    if cfg!(windows) {
        return Err(error(
            "Ruby source installation is not supported on Windows yet because ruby-build requires a Unix-like build environment",
        ));
    }
    if offline_enabled() {
        return Err(error(
            "offline Ruby installation is unsupported because ruby-build downloads and compiles source archives",
        ));
    }
    let ref_name = ruby_build_ref()?;
    let tooling = paths.root.join("tooling").join("ruby-build");
    let script = tooling.join("bin").join("ruby-build");
    if !script.is_file() {
        if let Some(parent) = script.parent() {
            fs::create_dir_all(parent).map_err(|e| io_error("failed to create tooling dir", e))?;
        }
        download_file_once(
            &format!(
                "https://raw.githubusercontent.com/rbenv/ruby-build/{ref_name}/bin/ruby-build"
            ),
            &script,
        )?;
        make_executable(&script)?;
    }
    let definitions = tooling.join("share").join("ruby-build");
    let definition = definitions.join(version);
    if !definition.is_file() {
        fs::create_dir_all(&definitions)
            .map_err(|e| io_error("failed to create ruby-build definitions", e))?;
        download_file_once(
            &format!(
                "https://raw.githubusercontent.com/rbenv/ruby-build/{ref_name}/share/ruby-build/{version}"
            ),
            &definition,
        )?;
    }
    let mut command = Command::new("bash");
    command
        .arg(&script)
        .arg(version)
        .arg(dir)
        .env("RUBY_BUILD_DEFINITIONS", &definitions);
    progress(format!("compiling Ruby {version} with ruby-build"));
    let status = cancellable_status(&mut command, "ruby-build")?;
    if !status.success() {
        return Err(error(format!("ruby-build failed for Ruby {version}")));
    }
    require_file(
        &executable_in_bin(dir, "ruby"),
        "Ruby install did not contain bin/ruby",
    )?;
    write_provenance(
        dir,
        "ruby",
        version,
        vec![
            install_artifact(
                "ruby-build".to_string(),
                format!(
                    "https://raw.githubusercontent.com/rbenv/ruby-build/{ref_name}/bin/ruby-build"
                ),
                None,
            ),
            install_artifact(
                format!("ruby-build-{version}"),
                format!(
                    "https://raw.githubusercontent.com/rbenv/ruby-build/{ref_name}/share/ruby-build/{version}"
                ),
                None,
            ),
        ],
    )
}

fn move_root_files_into_bin(dir: &Path) -> FetchResult<()> {
    let bin = dir.join("bin");
    if bin.is_dir() {
        return Ok(());
    }
    fs::create_dir_all(&bin).map_err(|e| io_error("failed to create bin dir", e))?;
    for entry in fs::read_dir(dir).map_err(|e| io_error("failed to read install dir", e))? {
        let entry = entry.map_err(|e| io_error("failed to read install dir", e))?;
        let path = entry.path();
        if path != bin {
            fs::rename(&path, bin.join(entry.file_name()))
                .map_err(|e| io_error("failed to move install binary", e))?;
        }
    }
    Ok(())
}

fn link_bunx(dir: &Path) -> FetchResult<()> {
    let bun = dir.join("bin").join("bun");
    let bunx = dir.join("bin").join("bunx");
    if bunx.exists() || !bun.is_file() {
        return Ok(());
    }
    #[cfg(unix)]
    {
        if fs::hard_link(&bun, &bunx).is_ok() {
            return Ok(());
        }
    }
    fs::copy(&bun, &bunx).map_err(|e| io_error("failed to create bunx link", e))?;
    Ok(())
}

fn bun_target() -> FetchResult<String> {
    let base = format!("{}-{}", host_os()?, bun_arch()?);
    if std::env::consts::OS == "linux" && cfg!(target_env = "musl") {
        Ok(format!("{base}-musl"))
    } else {
        Ok(base)
    }
}

fn bun_arch() -> FetchResult<&'static str> {
    match std::env::consts::ARCH {
        "aarch64" => Ok("aarch64"),
        "x86_64" => Ok("x64"),
        other => Err(error(format!("unsupported architecture: {other}"))),
    }
}

fn github_releases(repo: &str, per_page: usize, pages: usize) -> FetchResult<Vec<GithubRelease>> {
    let mut all = Vec::new();
    for page in 1..=pages {
        let body = download_string(&format!(
            "https://api.github.com/repos/{repo}/releases?per_page={per_page}&page={page}"
        ))?;
        let releases: Vec<GithubRelease> = serde_json::from_str(&body)
            .map_err(|e| error(format!("invalid {repo} release index: {e}")))?;
        if releases.is_empty() {
            break;
        }
        all.extend(releases);
    }
    Ok(all)
}

fn bun_release(version: &str) -> FetchResult<GithubRelease> {
    github_releases("oven-sh/bun", 30, 3)?
        .into_iter()
        .find(|release| release.tag_name == format!("bun-v{version}"))
        .ok_or_else(|| error(format!("no Bun release found for {version}")))
}

fn deno_release(version: &str) -> FetchResult<GithubRelease> {
    github_releases("denoland/deno", 30, 3)?
        .into_iter()
        .find(|release| release.tag_name == format!("v{version}"))
        .ok_or_else(|| error(format!("no Deno release found for {version}")))
}

fn uv_release(version: &str) -> FetchResult<GithubRelease> {
    github_releases("astral-sh/uv", 30, 3)?
        .into_iter()
        .find(|release| release.tag_name == version)
        .ok_or_else(|| error(format!("no uv release found for {version}")))
}

fn uv_versions() -> FetchResult<Vec<String>> {
    Ok(github_releases("astral-sh/uv", 30, 2)?
        .into_iter()
        .map(|release| release.tag_name)
        .collect())
}

fn uv_target_triple() -> FetchResult<&'static str> {
    match (std::env::consts::OS, std::env::consts::ARCH) {
        ("macos", "aarch64") => Ok("aarch64-apple-darwin"),
        ("macos", "x86_64") => Ok("x86_64-apple-darwin"),
        ("linux", "aarch64") if cfg!(target_env = "musl") => Ok("aarch64-unknown-linux-musl"),
        ("linux", "aarch64") => Ok("aarch64-unknown-linux-gnu"),
        ("linux", "x86_64") if cfg!(target_env = "musl") => Ok("x86_64-unknown-linux-musl"),
        ("linux", "x86_64") => Ok("x86_64-unknown-linux-gnu"),
        ("windows", "aarch64") => Ok("aarch64-pc-windows-msvc"),
        ("windows", "x86_64") => Ok("x86_64-pc-windows-msvc"),
        (os, arch) => Err(error(format!("no uv archive for {os}/{arch}"))),
    }
}

fn install_uv(paths: &OpenVmPaths, version: &str, dir: &Path) -> FetchResult<()> {
    let release = uv_release(version)?;
    let target = uv_target_triple()?;
    let ext = if cfg!(windows) { "zip" } else { "tar.gz" };
    let name = format!("uv-{target}.{ext}");
    let asset = release
        .assets
        .iter()
        .find(|asset| asset.name == name)
        .ok_or_else(|| error(format!("no uv archive for {target}")))?;
    let archive = paths.cache_dir().join(&asset.name);
    download_file_once(&asset.browser_download_url, &archive)?;
    let sums_asset = release
        .assets
        .iter()
        .find(|a| a.name == format!("{name}.sha256"))
        .ok_or_else(|| error(format!("no checksum asset for {name}")))?;
    let digest_text = download_string(&sums_asset.browser_download_url)?;
    let checksum = digest_text
        .split_whitespace()
        .next()
        .ok_or_else(|| error(format!("malformed checksum for {name}")))?
        .to_string();
    verify_download(&archive, &checksum)?;
    if cfg!(windows) {
        extract_zip(&archive, dir)?;
    } else {
        extract_tar_gz(&archive, dir)?;
    }
    move_root_files_into_bin(dir)?;
    require_file(
        &executable_in_bin(dir, "uv"),
        "uv install did not contain bin/uv",
    )?;
    write_provenance(
        dir,
        "uv",
        version,
        vec![install_artifact(
            asset.name.clone(),
            asset.browser_download_url.clone(),
            Some(checksum),
        )],
    )
}

// ---------------------------------------------------------------------------
// Gradle
// ---------------------------------------------------------------------------

#[derive(Deserialize)]
struct GradleVersionEntry {
    version: String,
    #[serde(default)]
    snapshot: bool,
    #[serde(default)]
    nightly: bool,
    #[serde(default, rename = "releaseNightly")]
    release_nightly: bool,
    #[serde(default)]
    broken: bool,
    #[serde(default, rename = "activeRc")]
    active_rc: bool,
    #[serde(default, rename = "rcFor")]
    rc_for: String,
    #[serde(default, rename = "milestoneFor")]
    milestone_for: String,
}

fn gradle_versions() -> FetchResult<Vec<String>> {
    let text = download_string("https://services.gradle.org/versions/all")?;
    let entries: Vec<GradleVersionEntry> = serde_json::from_str(&text)
        .map_err(|e| error(format!("failed to parse gradle version index: {e}")))?;
    let mut versions: Vec<String> = entries
        .into_iter()
        .filter(|entry| {
            !entry.snapshot
                && !entry.nightly
                && !entry.release_nightly
                && !entry.broken
                && !entry.active_rc
                && entry.rc_for.is_empty()
                && entry.milestone_for.is_empty()
        })
        .map(|entry| entry.version)
        .collect();
    dedup_versions(&mut versions);
    versions.sort_by(|a, b| compare_versions(b, a));
    Ok(versions)
}

fn install_gradle(paths: &OpenVmPaths, version: &str, dir: &Path) -> FetchResult<()> {
    let name = format!("gradle-{version}-bin.zip");
    let url = format!("https://services.gradle.org/distributions/{name}");
    let archive = paths.cache_dir().join(&name);
    download_file_once(&url, &archive)?;
    // extract_zip strips the single gradle-<version> root, leaving bin/gradle.
    extract_zip(&archive, dir)?;
    require_file(
        &executable_in_bin(dir, "gradle"),
        "Gradle install did not contain bin/gradle",
    )?;
    write_provenance(
        dir,
        "gradle",
        version,
        vec![install_artifact(name, url, None)],
    )
}

// ---------------------------------------------------------------------------
// dotnet SDK
//
// Microsoft indexes every release channel in a machine-readable metadata
// document (the same one the dotnet-install scripts consume). Each channel
// document carries the per-release SDK entries with rid-specific archive
// URLs and sha512 hashes, so one upstream source answers both version
// listing and artifact resolution. Unix archives are tar.gz, Windows zip;
// both keep the dotnet host at the archive root next to sdk/, host/ and
// shared/, so extraction must not strip components and the executable must
// resolve at the install root.
// ---------------------------------------------------------------------------

const DOTNET_RELEASES_INDEX: &str =
    "https://builds.dotnet.microsoft.com/dotnet/release-metadata/releases-index.json";

#[derive(Debug, Deserialize)]
struct DotnetReleasesIndex {
    #[serde(rename = "releases-index")]
    releases_index: Vec<DotnetChannel>,
}

#[derive(Debug, Deserialize)]
struct DotnetChannel {
    #[serde(rename = "channel-version")]
    #[allow(dead_code)]
    channel_version: String,
    #[serde(rename = "releases.json")]
    releases_json: String,
}

#[derive(Debug, Deserialize)]
struct DotnetChannelReleases {
    releases: Vec<DotnetRelease>,
}

#[derive(Debug, Deserialize)]
struct DotnetRelease {
    sdk: Option<DotnetSdk>,
    sdks: Option<Vec<DotnetSdk>>,
}

#[derive(Debug, Clone, Deserialize)]
struct DotnetSdk {
    version: String,
    files: Option<Vec<DotnetSdkFile>>,
}

#[derive(Debug, Clone, Deserialize)]
struct DotnetSdkFile {
    rid: String,
    url: String,
    hash: String,
}

fn dotnet_sdks() -> FetchResult<Vec<DotnetSdk>> {
    let body = download_string(DOTNET_RELEASES_INDEX)?;
    let index: DotnetReleasesIndex = serde_json::from_str(&body)
        .map_err(|e| error(format!("invalid dotnet release index: {e}")))?;
    let mut sdks = Vec::new();
    for channel in &index.releases_index {
        let Ok(body) = download_string(&channel.releases_json) else {
            continue;
        };
        let Ok(document) = serde_json::from_str::<DotnetChannelReleases>(&body) else {
            continue;
        };
        for release in document.releases {
            if let Some(sdk) = release.sdk {
                sdks.push(sdk);
            }
            if let Some(extra) = release.sdks {
                sdks.extend(extra);
            }
        }
    }
    Ok(sdks)
}

fn dotnet_versions() -> FetchResult<Vec<String>> {
    let mut versions: Vec<String> = dotnet_sdks()?.into_iter().map(|sdk| sdk.version).collect();
    versions.sort_by(|a, b| compare_versions(b, a));
    versions.dedup();
    Ok(versions)
}

fn dotnet_rid() -> FetchResult<&'static str> {
    match (std::env::consts::OS, std::env::consts::ARCH) {
        ("macos", "aarch64") => Ok("osx-arm64"),
        ("macos", "x86_64") => Ok("osx-x64"),
        ("linux", "aarch64") if cfg!(target_env = "musl") => Ok("linux-musl-arm64"),
        ("linux", "aarch64") => Ok("linux-arm64"),
        ("linux", "x86_64") if cfg!(target_env = "musl") => Ok("linux-musl-x64"),
        ("linux", "x86_64") => Ok("linux-x64"),
        ("windows", "aarch64") => Ok("win-arm64"),
        ("windows", "x86_64") => Ok("win-x64"),
        (os, arch) => Err(error(format!("unsupported dotnet target: {arch}-{os}"))),
    }
}

fn select_dotnet_archive<'a>(
    files: &'a [DotnetSdkFile],
    rid: &str,
    extension: &str,
) -> Option<&'a DotnetSdkFile> {
    // A rid can appear more than once per release: macOS ships both a .pkg
    // installer and the tar.gz archive. Only the plain archive extraction
    // layout matches ovm installs.
    files
        .iter()
        .find(|file| file.rid == rid && file.url.ends_with(extension))
}

fn dotnet_sdk_archive(version: &str) -> FetchResult<(String, String, String)> {
    let rid = dotnet_rid()?;
    let extension = if cfg!(windows) { ".zip" } else { ".tar.gz" };
    for sdk in dotnet_sdks()? {
        if sdk.version != version {
            continue;
        }
        if let Some(file) = sdk
            .files
            .as_ref()
            .and_then(|files| select_dotnet_archive(files, rid, extension))
        {
            return Ok((file.url.clone(), file.hash.clone(), rid.to_string()));
        }
    }
    Err(error(format!(
        "no dotnet SDK {version} archive published for {rid}"
    )))
}

fn install_dotnet(paths: &OpenVmPaths, version: &str, dir: &Path) -> FetchResult<()> {
    let (url, hash, _) = dotnet_sdk_archive(version)?;
    let name = url
        .rsplit('/')
        .next()
        .unwrap_or("dotnet-sdk.tar.gz")
        .to_string();
    let archive = paths.cache_dir().join(&name);
    download_file_once(&url, &archive)?;
    verify_download_sha512(&archive, &hash)?;
    if cfg!(windows) {
        extract_zip(&archive, dir)?;
    } else {
        extract_tar_gz_flat(&archive, dir)?;
    }
    require_file(
        &platform_executable_path(dir, "dotnet"),
        "dotnet SDK install did not contain the dotnet host at its root",
    )?;
    write_provenance(
        dir,
        "dotnet",
        version,
        vec![install_artifact(name, url, Some(hash))],
    )
}

fn extract_tar_gz_flat(archive: &Path, destination: &Path) -> FetchResult<()> {
    progress(format!("extracting {}", archive.display()));
    if destination.exists() {
        fs::remove_dir_all(destination).map_err(|e| io_error("failed to replace install", e))?;
    }
    fs::create_dir_all(destination).map_err(|e| io_error("failed to create install dir", e))?;
    let mut command = Command::new("tar");
    command.arg("-xzf").arg(archive).arg("-C").arg(destination);
    let status = match extract_tar_with_progress(&mut command, archive) {
        Ok(status) => status,
        Err(err) => {
            let _ = fs::remove_dir_all(destination);
            return Err(err);
        }
    };
    if !status.success() {
        let _ = fs::remove_dir_all(destination);
        return Err(error(format!("failed to extract {}", archive.display())));
    }
    progress(format!("extracted {}", archive.display()));
    Ok(())
}

fn verify_download_sha512(path: &Path, expected: &str) -> FetchResult<()> {
    let mut file =
        fs::File::open(path).map_err(|e| io_error("failed to open checksum input", e))?;
    let mut hasher = Sha512::new();
    let mut buffer = [0_u8; 64 * 1024];
    loop {
        let read = file
            .read(&mut buffer)
            .map_err(|e| io_error("failed to hash download", e))?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    let actual = hex::encode(hasher.finalize());
    if !actual.eq_ignore_ascii_case(expected.trim()) {
        let _ = fs::remove_file(path);
        return Err(error(format!(
            "checksum mismatch for {}: expected sha512 {}, got {actual}",
            path.display(),
            expected.trim()
        )));
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Android SDK / NDK
//
// Both are indexed in the same machine-readable repository document that
// sdkmanager itself consumes. The scanner below is deliberately a targeted
// string scan rather than a full XML parse: the document structure has been
// stable for a decade, and the scan fails loudly (empty results error out at
// resolution time) rather than guessing.
// ---------------------------------------------------------------------------

const ANDROID_REPOSITORY_XML: &str = "https://dl.google.com/android/repository/repository2-1.xml";
const ANDROID_REPOSITORY_BASE: &str = "https://dl.google.com/android/repository/";

struct AndroidArchive {
    version: String,
    url: String,
    sha1: String,
}

fn android_host_os() -> FetchResult<&'static str> {
    match std::env::consts::OS {
        "macos" => Ok("macosx"),
        "linux" => Ok("linux"),
        "windows" => Ok("windows"),
        os => Err(error(format!("no Android SDK archive for {os}"))),
    }
}

/// Extract the text between the first `<tag…>` and `</tag>` in `block`,
/// tolerating attributes on the opening tag.
fn xml_tag_text<'a>(block: &'a str, tag: &str) -> Option<&'a str> {
    let open = format!("<{tag}");
    let start = block.find(&open)?;
    let content_start = block[start..].find('>').map(|i| start + i + 1)?;
    let close = format!("</{tag}>");
    let end = block[content_start..]
        .find(&close)
        .map(|i| content_start + i)?;
    Some(block[content_start..end].trim())
}

/// Scan the sdk repository document for archives of `<prefix>;<version>`
/// packages matching the host OS. Returns newest-first by numeric version.
fn android_archives(prefix: &str) -> FetchResult<Vec<AndroidArchive>> {
    let xml = download_string(ANDROID_REPOSITORY_XML)?;
    scan_android_archives(&xml, prefix, android_host_os()?)
}

/// Pure scanner over the repository document, split out for testing: the
/// document structure has been stable for a decade, and failing to find any
/// archive errors out at resolution time rather than guessing.
fn scan_android_archives(
    xml: &str,
    prefix: &str,
    host_os: &str,
) -> FetchResult<Vec<AndroidArchive>> {
    let host = format!("<host-os>{host_os}</host-os>");
    let marker = format!("<remotePackage path=\"{prefix};");
    let mut archives = Vec::new();
    let mut rest = xml;
    while let Some(pos) = rest.find(&marker) {
        let after = &rest[pos + marker.len()..];
        let Some(version_end) = after.find('"') else {
            break;
        };
        let Some(block_end) = after.find("</remotePackage>") else {
            break;
        };
        let version = after[..version_end].to_string();
        if !version.chars().next().is_some_and(|c| c.is_ascii_digit()) {
            rest = &after[block_end..];
            continue;
        }
        let block = &after[..block_end];
        for archive_block in block.split("<archive>").skip(1) {
            if !archive_block.contains(&host) {
                continue;
            }
            let (Some(url), Some(sha1)) = (
                xml_tag_text(archive_block, "url"),
                xml_tag_text(archive_block, "checksum"),
            ) else {
                continue;
            };
            archives.push(AndroidArchive {
                version: version.clone(),
                url: format!("{ANDROID_REPOSITORY_BASE}{url}"),
                sha1: sha1.to_string(),
            });
        }
        rest = &after[block_end..];
    }
    archives.sort_by(|a, b| compare_versions(&b.version, &a.version));
    Ok(archives)
}

fn android_repository_versions(prefix: &str) -> FetchResult<Vec<String>> {
    let mut versions: Vec<String> = android_archives(prefix)?
        .into_iter()
        .map(|archive| archive.version)
        .collect();
    dedup_versions(&mut versions);
    versions.sort_by(|a, b| compare_versions(b, a));
    if versions.is_empty() {
        return Err(error(format!(
            "no `{prefix}` packages found in the Android sdk repository index"
        )));
    }
    Ok(versions)
}

fn android_archive(prefix: &str, version: &str) -> FetchResult<AndroidArchive> {
    android_archives(prefix)?
        .into_iter()
        .find(|archive| archive.version == version)
        .ok_or_else(|| {
            error(format!(
                "no `{prefix}` archive for version {version} on this platform"
            ))
        })
}

fn verify_download_sha1(path: &Path, expected: &str) -> FetchResult<()> {
    use sha1::Digest as _;
    let mut file = fs::File::open(path).map_err(|e| io_error("failed to open download", e))?;
    let mut hasher = sha1::Sha1::new();
    io::copy(&mut file, &mut hasher).map_err(|e| io_error("failed to hash download", e))?;
    let actual = hex::encode(hasher.finalize());
    if actual != expected {
        let _ = fs::remove_file(path);
        return Err(error(format!(
            "checksum mismatch for {}: expected sha1 {expected}, got {actual}",
            path.display()
        )));
    }
    Ok(())
}

fn install_android_sdk(paths: &OpenVmPaths, version: &str, dir: &Path) -> FetchResult<()> {
    let archive_meta = android_archive("cmdline-tools", version)?;
    let file_name = archive_meta
        .url
        .rsplit('/')
        .next()
        .unwrap_or("commandlinetools.zip")
        .to_string();
    let archive = paths.cache_dir().join(&file_name);
    download_file_once(&archive_meta.url, &archive)?;
    verify_download_sha1(&archive, &archive_meta.sha1)?;
    // extract_zip strips the single cmdline-tools root, leaving bin/, lib/,
    // source.properties and friends directly in the install dir.
    extract_zip(&archive, dir)?;
    // Re-nest into the conventional cmdline-tools/latest layout: sdkmanager
    // derives the sdk root from its own location, and Android tooling
    // (gradle plugins, tauri) hardcodes this relative path.
    let latest = dir.join("cmdline-tools").join("latest");
    fs::create_dir_all(&latest)
        .map_err(|e| io_error("failed to create cmdline-tools layout", e))?;
    let entries: Vec<PathBuf> = fs::read_dir(dir)
        .map_err(|e| io_error("failed to read sdk install", e))?
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.file_name().and_then(|n| n.to_str()) != Some("cmdline-tools"))
        .collect();
    for entry in entries {
        let Some(name) = entry.file_name() else {
            continue;
        };
        fs::rename(&entry, latest.join(name))
            .map_err(|e| io_error("failed to nest cmdline-tools layout", e))?;
    }
    let sdkmanager = platform_executable_path(&latest.join("bin"), "sdkmanager");
    require_file(
        &sdkmanager,
        "Android sdk install did not contain cmdline-tools/latest/bin/sdkmanager",
    )?;
    write_provenance(
        dir,
        "android-sdk",
        version,
        vec![install_artifact(
            file_name,
            archive_meta.url,
            Some(archive_meta.sha1),
        )],
    )
}

fn install_android_ndk(paths: &OpenVmPaths, version: &str, dir: &Path) -> FetchResult<()> {
    let archive_meta = android_archive("ndk", version)?;
    let file_name = archive_meta
        .url
        .rsplit('/')
        .next()
        .unwrap_or("android-ndk.zip")
        .to_string();
    let archive = paths.cache_dir().join(&file_name);
    download_file_once(&archive_meta.url, &archive)?;
    verify_download_sha1(&archive, &archive_meta.sha1)?;
    // extract_zip strips the single android-ndk-r* root; ndk-build and the
    // toolchain directories then sit directly in the install dir.
    extract_zip(&archive, dir)?;
    require_file(
        &platform_executable_path(dir, "ndk-build"),
        "Android ndk install did not contain ndk-build",
    )?;
    write_provenance(
        dir,
        "android-ndk",
        version,
        vec![install_artifact(
            file_name,
            archive_meta.url,
            Some(archive_meta.sha1),
        )],
    )
}

fn bun_versions() -> FetchResult<Vec<String>> {
    let mut versions = Vec::new();
    for release in github_releases("oven-sh/bun", 30, 2)? {
        if let Some(version) = release.tag_name.strip_prefix("bun-v") {
            versions.push(version.to_string());
        }
    }
    versions.sort_by(|a, b| compare_versions(b, a));
    versions.dedup();
    Ok(versions)
}

fn deno_versions() -> FetchResult<Vec<String>> {
    let mut versions = Vec::new();
    for release in github_releases("denoland/deno", 30, 2)? {
        let tag = release.tag_name.trim_start_matches('v');
        if release.tag_name.starts_with('v')
            && tag.chars().next().is_some_and(|c| c.is_ascii_digit())
            && release
                .assets
                .iter()
                .any(|asset| asset.name.starts_with("deno-") && asset.name.ends_with(".zip"))
        {
            versions.push(tag.to_string());
        }
    }
    versions.sort_by(|a, b| compare_versions(b, a));
    versions.dedup();
    Ok(versions)
}

fn ruby_versions() -> FetchResult<Vec<String>> {
    #[derive(Deserialize)]
    struct ContentEntry {
        name: String,
        #[serde(rename = "type")]
        kind: String,
    }
    let body =
        download_string("https://api.github.com/repos/rbenv/ruby-build/contents/share/ruby-build")?;
    let entries: Vec<ContentEntry> =
        serde_json::from_str(&body).map_err(|e| error(format!("invalid ruby-build index: {e}")))?;
    let mut versions: Vec<String> = entries
        .into_iter()
        .filter(|entry| entry.kind == "file")
        .map(|entry| entry.name)
        .filter(|name| {
            let parts: Vec<&str> = name.split('.').collect();
            parts.len() == 3
                && parts[0].len() == 1
                && parts
                    .iter()
                    .all(|part| !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit()))
        })
        .collect();
    versions.sort_by(|a, b| compare_versions(b, a));
    versions.dedup();
    Ok(versions)
}

/// Resolve a repository's latest release tag without touching the
/// rate-limited REST API: github.com/<owner>/<repo>/releases/latest is a web
/// endpoint (generous limits) that 302-redirects to /releases/tag/<tag>.
fn github_latest_tag(owner_repo: &str) -> FetchResult<String> {
    let url = format!("https://github.com/{owner_repo}/releases/latest");
    // No -L: the first response is a 302 whose Location header carries the tag.
    let output = Command::new("curl")
        .args(["-sI", "--max-time", "20", "-A", "ovm"])
        .arg(&url)
        .output()
        .map_err(|e| error(format!("failed to probe {url}: {e}")))?;
    if !output.status.success() {
        return Err(error(format!(
            "latest-release probe failed for {url}: {}",
            String::from_utf8_lossy(&output.stderr)
        )));
    }
    let headers = String::from_utf8_lossy(&output.stdout);
    headers
        .lines()
        .filter_map(|line| line.split_once(':'))
        .find(|(name, _)| name.trim().eq_ignore_ascii_case("location"))
        .and_then(|(_, value)| value.trim().rsplit("/tag/").next().map(str::to_string))
        .filter(|tag| !tag.is_empty())
        .ok_or_else(|| error(format!("no release tag redirect from {url}")))
}

fn ruby_build_ref() -> FetchResult<String> {
    github_latest_tag("rbenv/ruby-build")
}

pub fn executable_path(
    paths: &OpenVmPaths,
    tool: &str,
    version: &str,
    executable: &str,
) -> FetchResult<PathBuf> {
    if Runtime::from_tool(tool) == Some(Runtime::Rust) {
        let output = Command::new(rustup_bin(paths))
            .args(["which", "--toolchain", version, executable])
            .env("RUSTUP_HOME", rustup_home(paths))
            .env("CARGO_HOME", cargo_home(paths))
            .output()
            .map_err(|e| io_error("failed to run rustup which", e))?;
        if output.status.success() {
            return String::from_utf8(output.stdout)
                .map(|out| PathBuf::from(out.trim()))
                .map_err(|e| error(format!("invalid rustup output: {e}")));
        }
        return Err(error(format!(
            "rustup could not locate {executable} for Rust {version}: {}",
            String::from_utf8_lossy(&output.stderr)
        )));
    }
    let canonical = Runtime::from_tool(tool)
        .map(|runtime| runtime.canonical().to_string())
        .unwrap_or_else(|| tool.to_string());
    let install_dir = paths.install_dir(&canonical, version);
    let mut path = platform_executable_path(&install_dir.join("bin"), executable);
    if Runtime::from_tool(tool) == Some(Runtime::Python) && cfg!(windows) {
        path = if matches!(executable, "python" | "python3") {
            install_dir.join("python.exe")
        } else if matches!(executable, "pip" | "pip3") {
            install_dir
                .join("Scripts")
                .join(executable_name(executable))
        } else {
            install_dir.join(executable_name(executable))
        };
    } else if Runtime::from_tool(tool) == Some(Runtime::Python)
        && executable == "python"
        && !path.is_file()
    {
        path = install_dir.join("bin").join("python3");
    }
    if Runtime::from_tool(tool) == Some(Runtime::Node)
        && matches!(executable, "pnpm" | "yarn")
        && !path.is_file()
    {
        path = platform_executable_path(
            &paths.install_dir(&canonical, version).join("bin"),
            "corepack",
        );
    }
    if Runtime::from_tool(tool) == Some(Runtime::AndroidSdk) && !path.is_file() {
        // The Android SDK keeps its conventional layout: sdkmanager and
        // avdmanager live in cmdline-tools/latest/bin so that sdkmanager can
        // resolve the sdk root from its own location.
        path = platform_executable_path(
            &install_dir.join("cmdline-tools").join("latest").join("bin"),
            executable,
        );
    }
    if Runtime::from_tool(tool) == Some(Runtime::DotNet) && !path.is_file() {
        // The dotnet SDK archive keeps the dotnet host at its root next to
        // sdk/, host/ and shared/; the host self-locates its install root
        // from the executable path, so it must not be moved into bin/.
        path = platform_executable_path(&install_dir, executable);
    }
    if Runtime::from_tool(tool) == Some(Runtime::AndroidNdk) && !path.is_file() {
        // ndk-build/ndk-gdb are scripts at the NDK root; moving them into bin/
        // would break their self-locating logic, so resolution probes the root.
        path = platform_executable_path(&install_dir, executable);
    }
    if path.is_file() {
        Ok(path)
    } else {
        Err(error(format!(
            "{} is not installed at {}",
            executable,
            path.display()
        )))
    }
}

pub fn run_executable(
    paths: &OpenVmPaths,
    tool: &str,
    version: &str,
    executable: &str,
    args: &[String],
) -> FetchResult<std::process::ExitStatus> {
    if Runtime::from_tool(tool) == Some(Runtime::Rust) {
        return Command::new(rustup_bin(paths))
            .arg("run")
            .arg(version)
            .arg(executable)
            .args(args)
            .env("RUSTUP_HOME", rustup_home(paths))
            .env("CARGO_HOME", cargo_home(paths))
            .env(toolchain_env_var(tool), version)
            .status()
            .map_err(|e| io_error("failed to run rustup run", e));
    }
    if Runtime::from_tool(tool) == Some(Runtime::Node) && matches!(executable, "pnpm" | "yarn") {
        let canonical = Runtime::Node.canonical();
        let direct = platform_executable_path(
            &paths.install_dir(canonical, version).join("bin"),
            executable,
        );
        if !direct.is_file() {
            let corepack = executable_path(paths, tool, version, "corepack")?;
            let mut package_manager_args = vec![executable.to_string()];
            package_manager_args.extend(args.iter().cloned());
            return command_with_install_path(paths, tool, version, &corepack)
                .args(package_manager_args)
                .status()
                .map_err(|e| io_error("failed to launch corepack package manager", e));
        }
    }
    if Runtime::from_tool(tool) == Some(Runtime::Python) {
        if matches!(executable, "pip" | "pip3") {
            let python = executable_path(paths, tool, version, "python3")?;
            let mut pip_args = vec!["-m".to_string(), "pip".to_string()];
            pip_args.extend(args.iter().cloned());
            return command_with_install_path(paths, tool, version, &python)
                .args(pip_args)
                .status()
                .map_err(|e| io_error("failed to launch pip", e));
        }
        if executable == "python" && executable_path(paths, tool, version, executable).is_err() {
            let python = executable_path(paths, tool, version, "python3")?;
            return command_with_install_path(paths, tool, version, &python)
                .args(args)
                .status()
                .map_err(|e| io_error("failed to launch python", e));
        }
    }
    let binary = executable_path(paths, tool, version, executable)?;
    command_with_install_path(paths, tool, version, &binary)
        .args(args)
        .status()
        .map_err(|e| io_error("failed to launch executable", e))
}

pub fn ensure_shims(
    paths: &OpenVmPaths,
    executables: &[String],
    known: &[String],
) -> FetchResult<()> {
    fs::create_dir_all(paths.shims_dir()).map_err(|e| io_error("failed to create shims dir", e))?;
    // Remove managed shims whose tool is no longer ovm-installed: left behind
    // they would shadow system toolchains with resolution failures.
    for known_executable in known {
        if executables.iter().any(|e| e == known_executable) {
            continue;
        }
        for name in [known_executable.clone(), format!("{known_executable}.exe")] {
            let shim = paths.shims_dir().join(&name);
            if shim.symlink_metadata().is_ok() {
                fs::remove_file(&shim).map_err(|e| io_error("failed to remove stale shim", e))?;
            }
        }
    }
    let current = std::env::current_exe()
        .and_then(|path| path.canonicalize())
        .map_err(|e| io_error("failed to locate ovm executable", e))?;
    // Earlier scaffold builds created shims for Swift even though Swift is
    // registry-only. Remove those managed stale shims so they do not intercept
    // users' system Swift installations.
    for stale in ["swift", "swiftc"] {
        let shim = paths.shims_dir().join(stale);
        if shim.symlink_metadata().is_ok() {
            fs::remove_file(&shim).map_err(|e| io_error("failed to remove stale shim", e))?;
        }
    }
    for executable in executables {
        let shim = paths.shims_dir().join(executable);
        #[cfg(unix)]
        {
            use std::os::unix::fs::symlink;
            if shim.symlink_metadata().is_ok() {
                fs::remove_file(&shim).map_err(|e| io_error("failed to replace shim", e))?;
            }
            symlink(&current, &shim).map_err(|e| io_error("failed to create shim", e))?;
        }
        #[cfg(not(unix))]
        {
            let shim = if cfg!(windows) {
                paths.shims_dir().join(format!("{executable}.exe"))
            } else {
                shim
            };
            if shim.exists() {
                fs::remove_file(&shim).map_err(|e| io_error("failed to replace shim", e))?;
            }
            if fs::hard_link(&current, &shim).is_err() {
                fs::copy(&current, &shim).map_err(|e| io_error("failed to create shim", e))?;
            }
        }
    }
    Ok(())
}

fn toolchain_env_var(tool: &str) -> String {
    format!(
        "OVM_TOOLCHAIN_{}",
        tool.chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() {
                    c.to_ascii_uppercase()
                } else {
                    '_'
                }
            })
            .collect::<String>()
    )
}

fn command_with_install_path(
    paths: &OpenVmPaths,
    tool: &str,
    version: &str,
    binary: &Path,
) -> Command {
    let mut command = if cfg!(windows)
        && binary
            .extension()
            .and_then(|extension| extension.to_str())
            .is_some_and(|extension| {
                matches!(extension.to_ascii_lowercase().as_str(), "cmd" | "bat")
            }) {
        let mut command = Command::new("cmd");
        command.arg("/c").arg(binary);
        command
    } else {
        Command::new(binary)
    };
    let canonical = Runtime::from_tool(tool)
        .map(|runtime| runtime.canonical().to_string())
        .unwrap_or_else(|| tool.to_string());
    let install_bin = paths.install_dir(&canonical, version).join("bin");
    let current_path = std::env::var("PATH").unwrap_or_default();
    let separator = if cfg!(windows) { ";" } else { ":" };
    let path_prefix = if Runtime::from_tool(tool) == Some(Runtime::Python) && cfg!(windows) {
        format!(
            "{}{}{}{}{}",
            paths.install_dir(&canonical, version).display(),
            separator,
            paths
                .install_dir(&canonical, version)
                .join("Scripts")
                .display(),
            separator,
            install_bin.display()
        )
    } else {
        install_bin.display().to_string()
    };
    command.env(
        "PATH",
        format!(
            "{}{}{}{}{current_path}",
            path_prefix,
            separator,
            paths.shims_dir().display(),
            separator,
        ),
    );
    if Runtime::from_tool(tool) == Some(Runtime::Node) {
        if std::env::var_os("COREPACK_HOME").is_none() {
            command.env("COREPACK_HOME", paths.cache_dir().join("corepack"));
        }
        if std::env::var_os("COREPACK_ENABLE_DOWNLOAD_PROMPT").is_none() {
            command.env("COREPACK_ENABLE_DOWNLOAD_PROMPT", "0");
        }
    }
    // Toolchain inheritance (mirrors RUSTUP_TOOLCHAIN): nested shim
    // invocations in this process tree reuse the resolved version instead of
    // re-resolving pins from a cwd that may sit outside the project — cargo
    // compiling registry crates spawns rustc from the cache directory.
    command.env(toolchain_env_var(tool), version);
    command
}

fn rustup_home(paths: &OpenVmPaths) -> PathBuf {
    paths.root.join("rustup-home")
}

fn cargo_home(paths: &OpenVmPaths) -> PathBuf {
    paths.root.join("cargo-home")
}

fn rustup_bin(paths: &OpenVmPaths) -> PathBuf {
    cargo_home(paths)
        .join("bin")
        .join(executable_name("rustup"))
}

fn offline_enabled() -> bool {
    std::env::var("OVM_OFFLINE")
        .map(|value| matches!(value.as_str(), "1" | "true" | "yes" | "on"))
        .unwrap_or(false)
}

fn mirrored_url(url: &str) -> String {
    let Ok(mirror) = std::env::var("OVM_MIRROR") else {
        return url.to_string();
    };
    let mirror = mirror.trim().trim_end_matches('/');
    if mirror.is_empty() {
        return url.to_string();
    }
    for scheme in ["https://", "http://"] {
        if let Some(rest) = url.strip_prefix(scheme) {
            let path = rest.find('/').map(|index| &rest[index..]).unwrap_or("/");
            return format!("{mirror}{path}");
        }
    }
    url.to_string()
}

/// Probe the upstream for a `Content-Length` with a HEAD request. Mirrors
/// apply because the effective URL is probed; failure is silent — byte totals
/// in progress output are a nicety, not a requirement.
fn content_length(effective_url: &str) -> Option<u64> {
    let output = Command::new("curl")
        .args(["-fsIL", "--max-time", "10", "-A", "ovm"])
        .arg(effective_url)
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    parse_content_length(&String::from_utf8_lossy(&output.stdout))
}

/// Parse the last `Content-Length` header out of a HEAD response. Redirected
/// responses contain several header blocks, so the last occurrence wins.
fn parse_content_length(headers: &str) -> Option<u64> {
    let mut length = None;
    for line in headers.lines() {
        if let Some(value) = line
            .split_once(':')
            .filter(|(name, _)| name.trim().eq_ignore_ascii_case("content-length"))
            .map(|(_, value)| value.trim())
            && let Ok(parsed) = value.parse::<u64>()
        {
            length = Some(parsed);
        }
    }
    length.filter(|length| *length > 0)
}

fn download_file_once(url: &str, destination: &Path) -> FetchResult<()> {
    if destination.exists() {
        return Ok(());
    }
    if offline_enabled() {
        return Err(error(format!(
            "offline mode forbids downloading {}; cache artifact {} first",
            url,
            destination.display()
        )));
    }
    let effective_url = mirrored_url(url);
    progress(format!(
        "downloading {} from {effective_url}",
        destination
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| "archive".to_string())
    ));
    if let Some(parent) = destination.parent() {
        fs::create_dir_all(parent).map_err(|e| io_error("failed to create cache dir", e))?;
    }
    let temporary = destination.with_extension("download");
    let _ = fs::remove_file(&temporary);
    let total = content_length(&effective_url);
    let mut command = Command::new("curl");
    command
        .args(["-fsSL", "--retry", "3", "--connect-timeout", "20", "-o"])
        .arg(&temporary)
        .arg(&effective_url);
    let file_name = destination
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| "archive".to_string());
    let status = match download_with_progress(&mut command, &temporary, &file_name, total) {
        Ok(status) => status,
        Err(err) => {
            let _ = fs::remove_file(&temporary);
            return Err(err);
        }
    };
    if !status.success() {
        let _ = fs::remove_file(&temporary);
        return Err(error(format!("download failed for {effective_url}")));
    }
    fs::rename(&temporary, destination).map_err(|e| io_error("failed to store download", e))?;
    progress(format!(
        "downloaded {}",
        destination
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| "archive".to_string())
    ));
    Ok(())
}

fn metadata_cache_path(url: &str) -> PathBuf {
    let mut hasher = Sha256::new();
    hasher.update(url.as_bytes());
    let key = hex::encode(hasher.finalize());
    OpenVmPaths::discover()
        .cache_dir()
        .join("metadata")
        .join(format!("{key}.txt"))
}

fn cache_metadata(path: &Path, body: &str) {
    static CACHE_WRITE: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    if let Some(parent) = path.parent()
        && fs::create_dir_all(parent).is_ok()
    {
        let sequence = CACHE_WRITE.fetch_add(1, Ordering::Relaxed);
        let temporary = path.with_extension(format!("download-{}-{sequence}", std::process::id()));
        if fs::write(&temporary, body).is_ok() {
            let _ = fs::rename(&temporary, path);
        } else {
            let _ = fs::remove_file(&temporary);
        }
    }
}

fn cancellable_output(command: &mut Command, context: &str) -> FetchResult<std::process::Output> {
    let mut child = command
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| io_error(&format!("failed to start {context}"), e))?;
    let mut stdout_pipe = child.stdout.take();
    let mut stderr_pipe = child.stderr.take();
    let stdout_reader = std::thread::spawn(move || {
        let mut bytes = Vec::new();
        if let Some(pipe) = stdout_pipe.as_mut() {
            let _ = pipe.read_to_end(&mut bytes);
        }
        bytes
    });
    let stderr_reader = std::thread::spawn(move || {
        let mut bytes = Vec::new();
        if let Some(pipe) = stderr_pipe.as_mut() {
            let _ = pipe.read_to_end(&mut bytes);
        }
        bytes
    });
    let status = loop {
        if cancellation_requested() {
            let _ = child.kill();
            let _ = child.wait();
            let _ = stdout_reader.join();
            let _ = stderr_reader.join();
            return Err(error(format!("{context} cancelled")));
        }
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) => std::thread::sleep(std::time::Duration::from_millis(50)),
            Err(err) => return Err(io_error(&format!("failed to wait for {context}"), err)),
        }
    };
    let stdout = stdout_reader.join().unwrap_or_default();
    let stderr = stderr_reader.join().unwrap_or_default();
    Ok(std::process::Output {
        status,
        stdout,
        stderr,
    })
}

fn download_string(url: &str) -> FetchResult<String> {
    let effective_url = mirrored_url(url);
    let cache_path = metadata_cache_path(&effective_url);
    if offline_enabled() {
        return fs::read_to_string(&cache_path).map_err(|_| {
            error(format!(
                "offline mode forbids downloading remote metadata {effective_url}; warm the metadata cache first"
            ))
        });
    }
    let mut command = Command::new("curl");
    command
        .args([
            "-fsSL",
            "--retry",
            "3",
            "--connect-timeout",
            "20",
            "-A",
            "ovm",
        ])
        .arg(&effective_url);
    // api.github.com rate-limits unauthenticated callers to 60 requests/hour
    // per IP — a budget shared across every job on a hosted runner image, so
    // python-build-standalone/uv/deno/bun release resolution 403s constantly
    // in CI. Authenticate when a token is present (the action injects
    // GITHUB_TOKEN); asset downloads never need it, only the API.
    if effective_url.starts_with("https://api.github.com/")
        && let Ok(token) = std::env::var("GITHUB_TOKEN").or_else(|_| std::env::var("GH_TOKEN"))
    {
        let token = token.trim();
        if !token.is_empty() {
            command
                .arg("-H")
                .arg(format!("Authorization: Bearer {token}"));
        }
    }
    let output = cancellable_output(&mut command, "metadata download")?;
    if !output.status.success() {
        return Err(error(format!(
            "download failed for {effective_url}: {}",
            String::from_utf8_lossy(&output.stderr)
        )));
    }
    let body = String::from_utf8(output.stdout)
        .map_err(|e| error(format!("invalid UTF-8 response: {e}")))?;
    cache_metadata(&cache_path, &body);
    Ok(body)
}

/// Wait for a `tar` extraction while reporting elapsed time. Entry-level
/// progress is impractical for tar because counting entries requires
/// decompressing the whole archive first; elapsed time at least shows the
/// operation is alive for large runtimes such as the JDK.
fn extract_tar_with_progress(
    command: &mut Command,
    archive: &Path,
) -> FetchResult<std::process::ExitStatus> {
    let mut child = command
        .spawn()
        .map_err(|e| io_error("failed to start archive extraction", e))?;
    let started = std::time::Instant::now();
    let mut last_report = std::time::Instant::now();
    loop {
        if cancellation_requested() {
            let _ = child.kill();
            let _ = child.wait();
            return Err(error("archive extraction cancelled"));
        }
        match child.try_wait() {
            Ok(Some(status)) => return Ok(status),
            Ok(None) => {
                if last_report.elapsed() >= std::time::Duration::from_secs(4) {
                    progress(format!(
                        "extracting {} ({}s elapsed)",
                        archive
                            .file_name()
                            .map(|name| name.to_string_lossy().into_owned())
                            .unwrap_or_else(|| "archive".to_string()),
                        started.elapsed().as_secs()
                    ));
                    last_report = std::time::Instant::now();
                }
                std::thread::sleep(std::time::Duration::from_millis(100));
            }
            Err(err) => return Err(io_error("failed to wait for archive extraction", err)),
        }
    }
}

fn extract_tar_gz(archive: &Path, destination: &Path) -> FetchResult<()> {
    progress(format!("extracting {}", archive.display()));
    if destination.exists() {
        fs::remove_dir_all(destination).map_err(|e| io_error("failed to replace install", e))?;
    }
    fs::create_dir_all(destination).map_err(|e| io_error("failed to create install dir", e))?;
    let mut command = Command::new("tar");
    command
        .arg("-xzf")
        .arg(archive)
        .arg("-C")
        .arg(destination)
        .args(["--strip-components", "1"]);
    let status = match extract_tar_with_progress(&mut command, archive) {
        Ok(status) => status,
        Err(err) => {
            let _ = fs::remove_dir_all(destination);
            return Err(err);
        }
    };
    if !status.success() {
        let _ = fs::remove_dir_all(destination);
        return Err(error(format!("failed to extract {}", archive.display())));
    }
    progress(format!("extracted {}", archive.display()));
    Ok(())
}

fn extract_zip(archive: &Path, destination: &Path) -> FetchResult<()> {
    let archive_name = archive.display().to_string();
    progress(format!("extracting {archive_name}"));
    if destination.exists() {
        fs::remove_dir_all(destination).map_err(|e| io_error("failed to replace install", e))?;
    }
    fs::create_dir_all(destination).map_err(|e| io_error("failed to create install dir", e))?;
    let file = fs::File::open(archive).map_err(|e| io_error("failed to open archive", e))?;
    let mut archive = zip::ZipArchive::new(file)
        .map_err(|e| error(format!("failed to read {}: {e}", archive.display())))?;
    let mut names = Vec::new();
    for index in 0..archive.len() {
        if cancellation_requested() {
            let _ = fs::remove_dir_all(destination);
            return Err(error("archive extraction cancelled"));
        }
        let entry = archive
            .by_index(index)
            .map_err(|e| error(format!("failed to read zip entry: {e}")))?;
        if let Some(enclosed) = entry.enclosed_name() {
            names.push((enclosed, entry.is_dir()));
        }
    }
    let first_component = names
        .iter()
        .find(|(_, is_dir)| !is_dir)
        .and_then(|(name, _)| name.components().next());
    let strip = first_component
        .filter(|component| {
            names.iter().all(|(name, is_dir)| {
                *is_dir
                    || (name.components().count() > 1
                        && name.components().next() == Some(*component))
            })
        })
        .map_or(0, |_| 1);
    let total_entries = archive.len();
    let mut last_report = std::time::Instant::now();
    for index in 0..total_entries {
        if cancellation_requested() {
            let _ = fs::remove_dir_all(destination);
            return Err(error("archive extraction cancelled"));
        }
        if last_report.elapsed() >= std::time::Duration::from_secs(2) {
            progress(format!(
                "extracting {archive_name}: {index}/{total_entries} entries"
            ));
            last_report = std::time::Instant::now();
        }
        let mut entry = archive
            .by_index(index)
            .map_err(|e| error(format!("failed to read zip entry: {e}")))?;
        let Some(enclosed) = entry.enclosed_name() else {
            continue;
        };
        let mut components = enclosed.components();
        for _ in 0..strip {
            components.next();
        }
        let relative: PathBuf = components.as_path().to_path_buf();
        if relative.as_os_str().is_empty() {
            continue;
        }
        let target = destination.join(&relative);
        if entry.is_dir() {
            fs::create_dir_all(&target).map_err(|e| io_error("failed to create install dir", e))?;
            continue;
        }
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent).map_err(|e| io_error("failed to create install dir", e))?;
        }
        let mut output =
            fs::File::create(&target).map_err(|e| io_error("failed to write install file", e))?;
        io::copy(&mut entry, &mut output)
            .map_err(|e| io_error("failed to extract archive entry", e))?;
        #[cfg(unix)]
        if let Some(mode) = entry.unix_mode() {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&target, fs::Permissions::from_mode(mode))
                .map_err(|e| io_error("failed to set install permissions", e))?;
        }
    }
    progress(format!("extracted {archive_name}"));
    Ok(())
}

fn sha256_file(path: &Path) -> FetchResult<String> {
    let mut file =
        fs::File::open(path).map_err(|e| io_error("failed to open checksum input", e))?;
    let mut hasher = Sha256::new();
    let mut buffer = [0_u8; 64 * 1024];
    loop {
        let read = file
            .read(&mut buffer)
            .map_err(|e| io_error("failed to hash download", e))?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    Ok(hex::encode(hasher.finalize()))
}

fn verify_sha256(path: &Path, expected: &str) -> FetchResult<()> {
    let actual = sha256_file(path)?;
    if actual.eq_ignore_ascii_case(expected.trim()) {
        Ok(())
    } else {
        Err(error(format!(
            "checksum mismatch for {}: expected {}, got {}",
            path.display(),
            expected.trim(),
            actual
        )))
    }
}

fn verify_download(path: &Path, expected: &str) -> FetchResult<()> {
    match verify_sha256(path, expected) {
        Ok(()) => Ok(()),
        Err(err) => {
            let _ = fs::remove_file(path);
            Err(err)
        }
    }
}

fn require_file(path: &Path, message: &str) -> FetchResult<()> {
    if path.is_file() {
        Ok(())
    } else {
        Err(error(format!("{message}: {}", path.display())))
    }
}

fn parse_checksums(contents: &str, artifact: &str) -> Option<String> {
    if let Some(sum) = contents.lines().find_map(|line| {
        let mut parts = line.split_whitespace();
        let checksum = parts.next()?;
        let file = parts.next()?.trim_start_matches('*');
        (file == artifact).then(|| checksum.to_string())
    }) {
        return Some(sum);
    }
    // PowerShell Get-FileHash format — deno publishes this for windows assets:
    //   Algorithm : SHA256\r
    //   Hash      : A450F28D...\r
    //   Path      : C:\a\deno\deno\...\deno-x86_64-pc-windows-msvc.zip\r
    let mut hash = None;
    let mut path = None;
    for line in contents.lines() {
        let Some((key, value)) = line.split_once(':') else {
            continue;
        };
        match key.trim().to_ascii_lowercase().as_str() {
            "hash" => hash = Some(value.trim().to_ascii_lowercase()),
            "path" => path = Some(value.trim().replace('\\', "/")),
            _ => {}
        }
    }
    match (hash, path) {
        (Some(hash), Some(path)) if path.ends_with(artifact) => Some(hash),
        _ => None,
    }
}

#[cfg(unix)]
fn make_executable(path: &Path) -> FetchResult<()> {
    use std::os::unix::fs::PermissionsExt;
    let mut permissions = fs::metadata(path)
        .map_err(|e| io_error("failed to inspect installer", e))?
        .permissions();
    permissions.set_mode(0o755);
    fs::set_permissions(path, permissions).map_err(|e| io_error("failed to chmod installer", e))
}

#[cfg(not(unix))]
fn make_executable(_path: &Path) -> FetchResult<()> {
    Ok(())
}

fn host_os() -> FetchResult<&'static str> {
    match std::env::consts::OS {
        "macos" => Ok("darwin"),
        "linux" => Ok("linux"),
        "windows" => Ok("windows"),
        other => Err(error(format!("unsupported operating system: {other}"))),
    }
}

fn node_os() -> FetchResult<&'static str> {
    match std::env::consts::OS {
        "macos" => Ok("darwin"),
        "linux" if cfg!(target_env = "musl") => Err(error(
            "Node.js does not publish official musl archives; use a distribution package or a glibc-based OVM runtime",
        )),
        "linux" => Ok("linux"),
        "windows" => Ok("win"),
        other => Err(error(format!("unsupported operating system: {other}"))),
    }
}

fn executable_name(executable: &str) -> String {
    if cfg!(windows)
        && !executable.ends_with(".exe")
        && !executable.ends_with(".cmd")
        && !executable.ends_with(".bat")
    {
        format!("{executable}.exe")
    } else {
        executable.to_string()
    }
}

fn platform_executable_path(bin: &Path, executable: &str) -> PathBuf {
    let direct = bin.join(executable);
    if cfg!(windows) {
        for extension in ["exe", "cmd", "bat"] {
            let candidate = bin.join(format!("{executable}.{extension}"));
            if candidate.is_file() {
                return candidate;
            }
        }
    }
    if direct.is_file() || !cfg!(windows) {
        return direct;
    }
    bin.join(executable_name(executable))
}

fn executable_in_bin(dir: &Path, executable: &str) -> PathBuf {
    platform_executable_path(&dir.join("bin"), executable)
}

fn host_arch() -> FetchResult<&'static str> {
    match std::env::consts::ARCH {
        "aarch64" => Ok("arm64"),
        "x86_64" => Ok("x64"),
        other => Err(error(format!("unsupported architecture: {other}"))),
    }
}

fn rustup_target_triple() -> FetchResult<&'static str> {
    match (std::env::consts::OS, std::env::consts::ARCH) {
        ("macos", "aarch64") => Ok("aarch64-apple-darwin"),
        ("macos", "x86_64") => Ok("x86_64-apple-darwin"),
        ("linux", "aarch64") if cfg!(target_env = "musl") => Ok("aarch64-unknown-linux-musl"),
        ("linux", "x86_64") if cfg!(target_env = "musl") => Ok("x86_64-unknown-linux-musl"),
        ("linux", "aarch64") => Ok("aarch64-unknown-linux-gnu"),
        ("linux", "x86_64") => Ok("x86_64-unknown-linux-gnu"),
        ("windows", "x86_64") => Ok("x86_64-pc-windows-msvc"),
        ("windows", "aarch64") => Ok("aarch64-pc-windows-msvc"),
        (os, arch) => Err(error(format!("unsupported rustup target: {arch}-{os}"))),
    }
}

fn deno_target_triple() -> FetchResult<&'static str> {
    match (std::env::consts::OS, std::env::consts::ARCH) {
        ("macos", "aarch64") => Ok("aarch64-apple-darwin"),
        ("macos", "x86_64") => Ok("x86_64-apple-darwin"),
        ("linux", "x86_64") if cfg!(target_env = "musl") => Ok("x86_64-unknown-linux-musl"),
        ("linux", "aarch64") if cfg!(target_env = "musl") => {
            Err(error("Deno does not publish aarch64 musl archives"))
        }
        ("linux", "aarch64") => Ok("aarch64-unknown-linux-gnu"),
        ("linux", "x86_64") => Ok("x86_64-unknown-linux-gnu"),
        ("windows", "x86_64") => Ok("x86_64-pc-windows-msvc"),
        ("windows", "aarch64") => Ok("aarch64-pc-windows-msvc"),
        (os, arch) => Err(error(format!("unsupported Deno target: {arch}-{os}"))),
    }
}

fn python_target_triple() -> FetchResult<&'static str> {
    match (std::env::consts::OS, std::env::consts::ARCH) {
        ("macos", "aarch64") => Ok("aarch64-apple-darwin"),
        ("macos", "x86_64") => Ok("x86_64-apple-darwin"),
        ("linux", "x86_64") if cfg!(target_env = "musl") => Ok("x86_64-unknown-linux-musl"),
        ("linux", "aarch64") if cfg!(target_env = "musl") => Err(error(
            "python-build-standalone does not publish aarch64 musl install archives",
        )),
        ("linux", "aarch64") => Ok("aarch64-unknown-linux-gnu"),
        ("linux", "x86_64") => Ok("x86_64-unknown-linux-gnu"),
        ("windows", "x86_64") => Ok("x86_64-pc-windows-msvc"),
        ("windows", "aarch64") => Ok("aarch64-pc-windows-msvc"),
        (os, arch) => Err(error(format!("unsupported Python target: {arch}-{os}"))),
    }
}

#[derive(Deserialize)]
struct NodeRelease {
    version: String,
    #[serde(default)]
    lts: serde_json::Value,
    #[serde(default)]
    date: Option<String>,
}

#[derive(Deserialize)]
struct GoRelease {
    version: String,
    #[serde(default)]
    stable: bool,
}

#[derive(Deserialize)]
struct GithubRelease {
    #[serde(default)]
    tag_name: String,
    #[serde(default)]
    assets: Vec<GithubAsset>,
    #[serde(default)]
    published_at: Option<String>,
    #[serde(default)]
    prerelease: bool,
}

#[derive(Deserialize)]
struct GithubAsset {
    name: String,
    browser_download_url: String,
    #[serde(default)]
    digest: Option<String>,
}

fn node_versions() -> FetchResult<Vec<String>> {
    let body = download_string("https://nodejs.org/dist/index.json")?;
    let releases: Vec<NodeRelease> = serde_json::from_str(&body)
        .map_err(|e| error(format!("invalid Node.js release index: {e}")))?;
    Ok(releases
        .into_iter()
        .map(|release| release.version.trim_start_matches('v').to_string())
        .collect())
}

fn node_latest_lts() -> FetchResult<String> {
    let body = download_string("https://nodejs.org/dist/index.json")?;
    let releases: Vec<NodeRelease> = serde_json::from_str(&body)
        .map_err(|e| error(format!("invalid Node.js release index: {e}")))?;
    releases
        .into_iter()
        .find(|release| {
            !matches!(
                release.lts,
                serde_json::Value::Bool(false) | serde_json::Value::Null
            )
        })
        .map(|release| release.version.trim_start_matches('v').to_string())
        .ok_or_else(|| error("no Node.js LTS release found"))
}

fn go_versions() -> FetchResult<Vec<String>> {
    let body = download_string("https://go.dev/dl/?mode=json&include=all")?;
    let releases: Vec<GoRelease> =
        serde_json::from_str(&body).map_err(|e| error(format!("invalid Go release index: {e}")))?;
    Ok(releases
        .into_iter()
        .filter(|release| release.stable)
        .map(|release| release.version.trim_start_matches("go").to_string())
        .collect())
}

fn python_versions() -> FetchResult<Vec<String>> {
    let mut versions = Vec::new();
    for release in python_releases(3)? {
        for asset in release.assets {
            if let Some(version) = parse_cpython_asset_version_variant(&asset.name) {
                versions.push(version);
            }
        }
    }
    versions.sort_by(|a, b| compare_versions(b, a));
    dedup_versions(&mut versions);
    Ok(versions)
}

/// Parse a python-build-standalone asset into a version, keeping the
/// free-threaded variant distinct as `<version>+freethreaded` so plain
/// installs never resolve to a different ABI.
fn parse_cpython_asset_version_variant(asset_name: &str) -> Option<String> {
    let version = parse_cpython_asset_version(asset_name)?;
    if asset_name.contains("-freethreaded-install_only") {
        Some(format!("{version}+freethreaded"))
    } else {
        Some(version)
    }
}

fn rust_versions() -> FetchResult<Vec<String>> {
    let mut versions = vec![
        "stable".to_string(),
        "beta".to_string(),
        "nightly".to_string(),
    ];
    if let Ok(body) = download_string("https://static.rust-lang.org/dist/channel-rust-stable.toml")
        && let Ok(manifest) = toml::from_str::<toml::Value>(&body)
        && let Some(version) = manifest
            .get("pkg")
            .and_then(|pkg| pkg.get("rust"))
            .and_then(|rust| rust.get("version"))
            .and_then(|version| version.as_str())
    {
        versions.insert(
            1,
            version
                .split_whitespace()
                .next()
                .unwrap_or(version)
                .to_string(),
        );
    }
    Ok(versions)
}

fn python_releases(pages: usize) -> FetchResult<Vec<GithubRelease>> {
    let mut all = Vec::new();
    for page in 1..=pages {
        let body = download_string(&format!(
            "https://api.github.com/repos/astral-sh/python-build-standalone/releases?per_page=1&page={page}"
        ))?;
        let releases: Vec<GithubRelease> = serde_json::from_str(&body).map_err(|e| {
            error(format!(
                "invalid python-build-standalone release index: {e}"
            ))
        })?;
        if releases.is_empty() {
            break;
        }
        all.extend(releases);
    }
    Ok(all)
}

fn parse_cpython_asset_version(asset_name: &str) -> Option<String> {
    if !asset_name.ends_with("install_only.tar.gz") {
        return None;
    }
    let rest = asset_name.strip_prefix("cpython-")?;
    let end = rest.find('+')?;
    let version = &rest[..end];
    version
        .split('.')
        .all(|part| !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit()))
        .then(|| version.to_string())
}

fn python_asset(version: &str) -> FetchResult<GithubAsset> {
    let target = python_target_triple()?;
    let (core, variant) = version
        .split_once('+')
        .map_or((version, ""), |(core, variant)| (core, variant));
    if !matches!(variant, "" | "freethreaded") {
        return Err(error(format!(
            "unsupported Python variant `{variant}`; use +freethreaded"
        )));
    }
    // The variant is a suffix on the archive name rather than part of the
    // target triple: `<target>-freethreaded-install_only.tar.gz` versus
    // `<target>-install_only.tar.gz`. Exact suffix matching keeps plain
    // installs from ever selecting a free-threaded build.
    let suffix = if variant == "freethreaded" {
        format!("{target}-freethreaded-install_only.tar.gz")
    } else {
        format!("{target}-install_only.tar.gz")
    };
    for release in python_releases(5)? {
        for asset in release.assets {
            if asset.name.starts_with(&format!("cpython-{core}+")) && asset.name.ends_with(&suffix)
            {
                return Ok(asset);
            }
        }
    }
    Err(error(format!(
        "no standalone CPython {version} build found for {target}"
    )))
}

#[cfg(test)]
mod tests {
    #[test]
    fn relocate_install_prefix_rewrites_boundary_occurrences() {
        let input = "'/install/lib' and /install/lib/python3.15t plus '--prefix=/install'";
        let out = relocate_install_prefix(input, "/home/u/.ovm/installs/python/3.15.3");
        assert!(out.contains("'/home/u/.ovm/installs/python/3.15.3/lib'"));
        assert!(out.contains("/home/u/.ovm/installs/python/3.15.3/lib/python3.15t"));
        assert!(out.contains("'--prefix=/home/u/.ovm/installs/python/3.15.3'"));
    }

    #[test]
    fn relocate_install_prefix_spares_lookalikes() {
        let input = "INSTALL = /usr/bin/install -c\nmake install prefix=/x\n";
        let out = relocate_install_prefix(input, "/pfx");
        assert!(out.contains("/usr/bin/install -c"));
        assert!(out.contains("make install prefix=/x"));
    }

    #[test]
    fn parse_checksums_reads_standard_sha256sum_format() {
        let contents = "ca251cc3  deno-aarch64-apple-darwin.zip\n";
        assert_eq!(
            parse_checksums(contents, "deno-aarch64-apple-darwin.zip"),
            Some("ca251cc3".to_string())
        );
    }

    #[test]
    fn parse_checksums_reads_powershell_getfilehash_format() {
        let contents = "\r\nAlgorithm : SHA256\r\nHash      : A450F28DE01BCAD49005EB4A1963883E871C19A0A1F642292882E5D079F3482D\r\nPath      : C:\\a\\deno\\deno\\target\\release\\deno-x86_64-pc-windows-msvc.zip\r\n";
        assert_eq!(
            parse_checksums(contents, "deno-x86_64-pc-windows-msvc.zip"),
            Some("a450f28de01bcad49005eb4a1963883e871c19a0a1f642292882e5d079f3482d".to_string())
        );
    }

    #[test]
    fn parse_checksums_rejects_mismatched_powershell_path() {
        let contents = "Hash      : A450F2\r\nPath      : C:\\a\\other.zip\r\n";
        assert_eq!(
            parse_checksums(contents, "deno-x86_64-pc-windows-msvc.zip"),
            None
        );
    }

    #[test]
    fn content_length_parses_last_header() {
        let headers = "HTTP/1.1 301 Moved\r\nContent-Length: 100\r\n\r\nHTTP/1.1 200 OK\r\nContent-Length: 4200\r\n\r\n";
        assert_eq!(parse_content_length(headers), Some(4200));
    }

    #[test]
    fn content_length_handles_case_and_missing_headers() {
        assert_eq!(parse_content_length("content-length: 512\r\n"), Some(512));
        assert_eq!(parse_content_length("content-length: 0\r\n"), None);
        assert_eq!(parse_content_length("server: nginx\r\n"), None);
    }

    use super::*;

    #[test]
    fn dedup_versions_handles_interleaved_variant_duplicates() {
        let mut versions = vec![
            "3.13.1+freethreaded".to_string(),
            "3.13.1".to_string(),
            "3.13.1+freethreaded".to_string(),
            "3.13.1".to_string(),
        ];
        versions.sort_by(|a, b| compare_versions(b, a));
        dedup_versions(&mut versions);
        assert_eq!(versions.len(), 2);
    }

    #[test]
    fn formats_byte_quantities() {
        assert_eq!(format_bytes(512), "512 B");
        assert_eq!(format_bytes(2048), "2.0 KiB");
        assert_eq!(format_bytes(45 * 1024 * 1024), "45.0 MiB");
    }

    #[test]
    fn parses_checksum_lines() {
        let contents = "abc  node-v22.tar.gz\ndef *go1.tar.gz\n";
        assert_eq!(
            parse_checksums(contents, "node-v22.tar.gz"),
            Some("abc".into())
        );
        assert_eq!(parse_checksums(contents, "go1.tar.gz"), Some("def".into()));
    }

    #[test]
    fn python_asset_version_marks_freethreaded_variant() {
        assert_eq!(
            parse_cpython_asset_version_variant(
                "cpython-3.13.18+20261215-x86_64-unknown-linux-gnu-freethreaded-install_only.tar.gz"
            ),
            Some("3.13.18+freethreaded".to_string())
        );
        assert_eq!(
            parse_cpython_asset_version_variant(
                "cpython-3.13.18+20261215-x86_64-unknown-linux-gnu-install_only.tar.gz"
            ),
            Some("3.13.18".to_string())
        );
    }

    #[test]
    fn adoptium_rejects_unknown_image_variant_before_network() {
        let result = adoptium_package("21.0.5+server", "linux", "x64");
        match result {
            Err(error) => assert!(error.to_string().contains("unsupported Java image variant")),
            Ok(_) => panic!("invalid Java variant should fail before any network access"),
        }
    }

    #[test]
    fn parses_python_asset_version() {
        assert_eq!(
            parse_cpython_asset_version(
                "cpython-3.12.8+20241205-aarch64-apple-darwin-install_only.tar.gz"
            ),
            Some("3.12.8".into())
        );
    }

    #[test]
    fn normalizes_runtime_versions() {
        assert_eq!(Runtime::Node.normalize("v22.1.0"), "22.1.0");
        assert_eq!(Runtime::Go.normalize("go1.23.4"), "1.23.4");
    }

    #[test]
    fn validates_locked_checksum_and_url_against_the_same_artifact() {
        let dir = std::env::temp_dir().join(format!("ovm-provenance-test-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        write_provenance(
            &dir,
            "node",
            "22.0.0",
            vec![install_artifact(
                "node.tar.gz".into(),
                "https://nodejs.org/dist/v22.0.0/node.tar.gz".into(),
                Some("ABC".into()),
            )],
        )
        .unwrap();
        assert!(
            validate_locked_provenance(
                &dir,
                "node",
                "22.0.0",
                Some("abc"),
                Some("https://nodejs.org/dist/v22.0.0/node.tar.gz"),
            )
            .is_ok()
        );
        assert!(
            validate_locked_provenance(
                &dir,
                "node",
                "22.0.0",
                Some("def"),
                Some("https://nodejs.org/dist/v22.0.0/node.tar.gz"),
            )
            .is_err()
        );
        assert!(validate_locked_provenance(&dir, "node", "22.0.0", None, None).is_ok());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn interrupted_install_backup_is_recovered_before_reinstalling() {
        let root = std::env::temp_dir().join(format!("ovm-recover-test-{}", std::process::id()));
        let final_dir = root.join("installs").join("node").join("22.0.0");
        let backup = root
            .join("installs")
            .join("node")
            .join(".22.0.0.backup-test");
        fs::create_dir_all(&backup).unwrap();
        fs::write(backup.join("placeholder"), "x").unwrap();
        assert!(recover_interrupted_install(&final_dir).unwrap());
        assert!(final_dir.exists());
        assert!(!backup.exists());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn staged_install_replaces_existing_directory_without_leaving_backup() {
        let root = std::env::temp_dir().join(format!("ovm-atomic-test-{}", std::process::id()));
        let final_dir = root.join("installs").join("node").join("22.0.0");
        let staging = root.join("installs").join("node").join(".22.0.0.tmp-test");
        fs::create_dir_all(&final_dir).unwrap();
        fs::write(final_dir.join("old"), "old").unwrap();
        fs::create_dir_all(&staging).unwrap();
        fs::write(staging.join("new"), "new").unwrap();
        commit_staged_install(&staging, &final_dir).unwrap();
        assert_eq!(fs::read_to_string(final_dir.join("new")).unwrap(), "new");
        assert!(!final_dir.join("old").exists());
        assert!(!staging.exists());
        assert!(
            !root
                .join("installs")
                .join("node")
                .join(".22.0.0.backup-test")
                .exists()
        );
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn install_presence_requires_the_runtime_executable() {
        let root = std::env::temp_dir().join(format!("ovm-present-test-{}", std::process::id()));
        let paths = OpenVmPaths { root: root.clone() };
        let dir = paths.install_dir("node", "22.0.0");
        fs::create_dir_all(dir.join("bin")).unwrap();
        assert!(!install_present(&paths, Runtime::Node, "22.0.0"));
        fs::write(executable_in_bin(&dir, "node"), "binary").unwrap();
        assert!(install_present(&paths, Runtime::Node, "22.0.0"));
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn verify_download_removes_corrupt_cached_file() {
        let file = std::env::temp_dir().join(format!("ovm-corrupt-cache-{}", std::process::id()));
        fs::write(&file, "not the expected artifact").unwrap();
        assert!(verify_download(&file, &"0".repeat(64)).is_err());
        assert!(!file.exists());
    }

    #[test]
    fn rust_dated_nightly_resolution_is_local() {
        assert_eq!(
            resolve_remote("rust", "nightly-2024-01-01").unwrap(),
            "nightly-2024-01-01"
        );
    }

    #[test]
    fn adoptium_exact_matching_uses_openjdk_and_semver_cores() {
        let version_data = AdoptiumVersionData {
            openjdk_version: "21.0.3+9-LTS".to_string(),
            semver: "21.0.3+9.0.LTS".to_string(),
        };
        assert!(adoptium_version_matches(&version_data, "21.0.3"));
        assert!(!adoptium_version_matches(&version_data, "21.0.4"));
        let four_part = AdoptiumVersionData {
            openjdk_version: "25.0.5.1+2-LTS".to_string(),
            semver: "25.0.5+100000002.0.LTS".to_string(),
        };
        assert!(adoptium_version_matches(&four_part, "25.0.5.1"));
        assert!(!adoptium_version_matches(&four_part, "25.0.5"));
        let java8_update = AdoptiumVersionData {
            openjdk_version: "8u412-b08".to_string(),
            semver: "8.0.412+8".to_string(),
        };
        assert!(adoptium_version_matches(&java8_update, "8.0.412"));
        assert!(!adoptium_version_matches(&java8_update, "8.0.422"));
        let java8_legacy = AdoptiumVersionData {
            openjdk_version: "1.8.0_412-b08".to_string(),
            semver: String::new(),
        };
        assert!(adoptium_version_matches(&java8_legacy, "8.0.412"));
    }

    #[test]
    fn compare_versions_orders_feature_releases_numerically() {
        assert!(compare_versions("21", "8").is_gt());
        assert!(compare_versions("8", "21").is_lt());
    }

    #[test]
    fn mirror_rewrites_origin_and_preserves_path() {
        unsafe {
            std::env::set_var("OVM_MIRROR", "https://mirror.example/root");
        }
        assert_eq!(
            mirrored_url("https://nodejs.org/dist/v22/node.tar.gz"),
            "https://mirror.example/root/dist/v22/node.tar.gz"
        );
        unsafe {
            std::env::remove_var("OVM_MIRROR");
        }
    }

    #[test]
    fn scan_android_archives_extracts_host_matching_entries() {
        let xml = r#"
<remotePackage path="cmdline-tools;13.0">
  <archives>
    <archive>
      <complete>
        <size>100</size>
        <checksum>aaaa1111</checksum>
        <url>commandlinetools-linux-11479570_latest.zip</url>
      </complete>
      <host-os>linux</host-os>
    </archive>
    <archive>
      <complete>
        <size>200</size>
        <checksum>bbbb2222</checksum>
        <url>commandlinetools-mac-11479570_latest.zip</url>
      </complete>
      <host-os>macosx</host-os>
    </archive>
  </archives>
</remotePackage>
<remotePackage path="cmdline-tools;12.0">
  <archives>
    <archive>
      <complete>
        <checksum>cccc3333</checksum>
        <url>commandlinetools-mac-11076708_latest.zip</url>
      </complete>
      <host-os>macosx</host-os>
    </archive>
  </archives>
</remotePackage>
<remotePackage path="ndk;29.0.1">
  <archives>
    <archive>
      <complete>
        <checksum>dddd4444</checksum>
        <url>android-ndk-r29-darwin.zip</url>
      </complete>
      <host-os>macosx</host-os>
    </archive>
  </archives>
</remotePackage>
"#;
        let archives = scan_android_archives(xml, "cmdline-tools", "macosx").unwrap();
        assert_eq!(archives.len(), 2);
        assert_eq!(archives[0].version, "13.0");
        assert_eq!(archives[1].version, "12.0");
        assert_eq!(
            archives[0].url,
            "https://dl.google.com/android/repository/commandlinetools-mac-11479570_latest.zip"
        );
        assert_eq!(archives[0].sha1, "bbbb2222");
    }

    #[test]
    fn scan_android_archives_ignores_other_hosts_and_missing_fields() {
        let xml = r#"
<remotePackage path="cmdline-tools;13.0">
  <archives>
    <archive>
      <complete><checksum>aaaa</checksum><url>tools-linux.zip</url></complete>
      <host-os>linux</host-os>
    </archive>
    <archive>
      <complete><url>no-checksum-mac.zip</url></complete>
      <host-os>macosx</host-os>
    </archive>
  </archives>
</remotePackage>
"#;
        let archives = scan_android_archives(xml, "cmdline-tools", "macosx").unwrap();
        assert!(archives.is_empty());
    }

    #[test]
    fn android_ndk_normalize_accepts_upstream_release_labels() {
        assert_eq!(Runtime::AndroidNdk.normalize("r27c"), "27");
        assert_eq!(Runtime::AndroidNdk.normalize("r29"), "29");
        assert_eq!(
            Runtime::AndroidNdk.normalize("29.0.14206865"),
            "29.0.14206865"
        );
        assert_eq!(Runtime::AndroidNdk.normalize("latest"), "latest");
    }
    #[test]
    fn dotnet_archive_selection_prefers_plain_archives_over_pkg_installers() {
        let json = r#"{
            "version": "11.0.101",
            "files": [
                {
                    "rid": "osx-arm64",
                    "url": "https://builds.dotnet.microsoft.com/dotnet/Sdk/11.0.101/dotnet-sdk-11.0.101-osx-arm64.pkg",
                    "hash": "pkgsha"
                },
                {
                    "rid": "osx-arm64",
                    "url": "https://builds.dotnet.microsoft.com/dotnet/Sdk/11.0.101/dotnet-sdk-11.0.101-osx-arm64.tar.gz",
                    "hash": "tarsha"
                },
                {
                    "rid": "win-x64",
                    "url": "https://builds.dotnet.microsoft.com/dotnet/Sdk/11.0.101/dotnet-sdk-11.0.101-win-x64.zip",
                    "hash": "zipsha"
                }
            ]
        }"#;
        let sdk: DotnetSdk = serde_json::from_str(json).unwrap();
        let files = sdk.files.as_deref().unwrap();
        let picked = select_dotnet_archive(files, "osx-arm64", ".tar.gz").unwrap();
        assert!(picked.url.ends_with(".tar.gz"));
        assert_eq!(picked.hash, "tarsha");
        let windows = select_dotnet_archive(files, "win-x64", ".zip").unwrap();
        assert_eq!(windows.hash, "zipsha");
        assert!(select_dotnet_archive(files, "linux-x64", ".tar.gz").is_none());
        assert!(select_dotnet_archive(files, "osx-arm64", ".zip").is_none());
    }
}
