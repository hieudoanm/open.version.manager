use std::fs;
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::process::Command;

use serde::Deserialize;
use sha2::{Digest, Sha256};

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
            Self::Rust | Self::Swift | Self::Ruby => req.to_string(),
        }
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
        Runtime::Ruby => ruby_versions(),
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
    if looks_exact(&normalized) && normalized != "latest" {
        return Ok(normalized);
    }
    let versions = remote_versions(runtime.canonical())?;
    if normalized == "latest" {
        return versions
            .iter()
            .find(|version| !version.contains('-'))
            .or_else(|| versions.first())
            .cloned()
            .ok_or_else(|| error(format!("no remote {} versions found", runtime.canonical())));
    }
    versions
        .into_iter()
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

pub fn install(paths: &OpenVmPaths, tool: &str, version: &str) -> FetchResult<PathBuf> {
    let Some(runtime) = Runtime::from_tool(tool) else {
        return Err(error(format!("no installer for `{tool}`")));
    };
    let canonical = runtime.canonical();
    let dir = paths.install_dir(canonical, version);
    if dir.join("bin").is_dir() || runtime == Runtime::Rust && dir.is_dir() {
        return Ok(dir);
    }
    match runtime {
        Runtime::Node => install_node(paths, version)?,
        Runtime::Python => install_python(paths, version)?,
        Runtime::Go => install_go(paths, version)?,
        Runtime::Rust => install_rust(paths, version)?,
        Runtime::Java => install_java(paths, version)?,
        Runtime::Kotlin => install_kotlin(paths, version)?,
        Runtime::Swift => {
            return Err(error(
                "Swift toolchains cannot be installed by ovm; use swiftly (https://swift.org/install)",
            ));
        }
        Runtime::Bun => install_bun(paths, version)?,
        Runtime::Deno => install_deno(paths, version)?,
        Runtime::Ruby => install_ruby(paths, version)?,
    }
    Ok(dir)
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

fn install_node(paths: &OpenVmPaths, version: &str) -> FetchResult<()> {
    let os = host_os()?;
    let arch = host_arch()?;
    let artifact = format!("node-v{version}-{os}-{arch}.tar.gz");
    let url = format!("https://nodejs.org/dist/v{version}/{artifact}");
    let checksums = download_string(&format!(
        "https://nodejs.org/dist/v{version}/SHASUMS256.txt"
    ))?;
    let checksum = parse_checksums(&checksums, &artifact)
        .ok_or_else(|| error(format!("no checksum found for {artifact}")))?;
    let archive = paths.cache_dir().join(&artifact);
    download_file_once(&url, &archive)?;
    verify_sha256(&archive, &checksum)?;
    let dir = paths.install_dir("node", version);
    extract_tar_gz(&archive, &dir)?;
    require_file(
        &dir.join("bin").join("node"),
        "Node.js install did not contain bin/node",
    )?;
    enable_corepack(&dir);
    Ok(())
}

fn enable_corepack(dir: &Path) {
    let bin = dir.join("bin");
    let corepack = bin.join("corepack");
    if !corepack.is_file() {
        eprintln!("ovm: warning: Node.js install does not bundle corepack; pnpm/yarn unavailable");
        return;
    }
    let current_path = std::env::var("PATH").unwrap_or_default();
    match Command::new(&corepack)
        .arg("enable")
        .arg("--install-directory")
        .arg(&bin)
        .env("PATH", format!("{}:{current_path}", bin.display()))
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

fn install_go(paths: &OpenVmPaths, version: &str) -> FetchResult<()> {
    let os = host_os()?;
    let arch = host_arch()?;
    let artifact = format!("go{version}.{os}-{arch}.tar.gz");
    let url = format!("https://go.dev/dl/{artifact}");
    let checksum = download_string(&format!("https://dl.google.com/go/{artifact}.sha256"))?;
    let archive = paths.cache_dir().join(&artifact);
    download_file_once(&url, &archive)?;
    verify_sha256(&archive, &checksum)?;
    extract_tar_gz(&archive, &paths.install_dir("go", version))?;
    require_file(
        &paths.install_dir("go", version).join("bin").join("go"),
        "Go install did not contain bin/go",
    )
}

fn install_python(paths: &OpenVmPaths, version: &str) -> FetchResult<()> {
    let asset = python_asset(version)?;
    let archive = paths.cache_dir().join(&asset.name);
    download_file_once(&asset.browser_download_url, &archive)?;
    if let Some(digest) = asset.digest.as_deref()
        && let Some(hex_digest) = digest.strip_prefix("sha256:")
    {
        verify_sha256(&archive, hex_digest)?;
    }
    extract_tar_gz(&archive, &paths.install_dir("python", version))?;
    require_file(
        &paths
            .install_dir("python", version)
            .join("bin")
            .join("python3"),
        "Python install did not contain bin/python3",
    )
}

fn install_rust(paths: &OpenVmPaths, version: &str) -> FetchResult<()> {
    ensure_rustup(paths, Some(version))?;
    let status = Command::new(rustup_bin(paths))
        .args(["toolchain", "install", version, "--profile", "minimal"])
        .env("RUSTUP_HOME", rustup_home(paths))
        .env("CARGO_HOME", cargo_home(paths))
        .status()
        .map_err(|e| io_error("failed to run rustup toolchain install", e))?;
    if !status.success() {
        return Err(error(format!(
            "rustup failed to install Rust toolchain {version}"
        )));
    }
    fs::create_dir_all(paths.install_dir("rust", version))
        .map_err(|e| io_error("failed to record Rust install", e))
}

fn ensure_rustup(paths: &OpenVmPaths, default_toolchain: Option<&str>) -> FetchResult<()> {
    if rustup_bin(paths).is_file() {
        return Ok(());
    }
    let triple = rustup_target_triple()?;
    let installer = paths.root.join("tooling").join("rustup-init");
    if let Some(parent) = installer.parent() {
        fs::create_dir_all(parent).map_err(|e| io_error("failed to create tooling dir", e))?;
    }
    download_file_once(
        &format!("https://static.rust-lang.org/rustup/dist/{triple}/rustup-init"),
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
    let status = command
        .status()
        .map_err(|e| io_error("failed to run rustup-init", e))?;
    if !status.success() {
        return Err(error("rustup-init failed"));
    }
    Ok(())
}

fn install_java(paths: &OpenVmPaths, version: &str) -> FetchResult<()> {
    let os = adoptium_os()?;
    let arch = adoptium_arch()?;
    let feature = java_feature(version);
    let url = format!(
        "https://api.adoptium.net/v3/assets/latest/{feature}/hotspot?architecture={arch}&heap_size=normal&image_type=jdk&jvm_impl=hotspot&os={os}&vendor=eclipse"
    );
    let body = download_string(&url)?;
    let releases: Vec<AdoptiumRelease> = serde_json::from_str(&body)
        .map_err(|e| error(format!("invalid Adoptium response: {e}")))?;
    let package = releases
        .iter()
        .find_map(|release| release.binary.package.as_ref())
        .filter(|package| package.name.ends_with(".tar.gz"))
        .ok_or_else(|| error(format!("no Adoptium JDK archive for Java {version}")))?;
    let archive = paths.cache_dir().join(&package.name);
    download_file_once(&package.link, &archive)?;
    verify_sha256(&archive, &package.checksum)?;
    let dir = paths.install_dir("java", version);
    extract_tar_gz(&archive, &dir)?;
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
        &dir.join("bin").join("java"),
        "Java install did not contain bin/java",
    )
}

fn install_kotlin(paths: &OpenVmPaths, version: &str) -> FetchResult<()> {
    let asset = kotlin_asset(version)?;
    let archive = paths.cache_dir().join(&asset.name);
    download_file_once(&asset.browser_download_url, &archive)?;
    if let Some(digest) = asset.digest.as_deref()
        && let Some(hex_digest) = digest.strip_prefix("sha256:")
    {
        verify_sha256(&archive, hex_digest)?;
    }
    extract_zip(&archive, &paths.install_dir("kotlin", version))?;
    require_file(
        &paths
            .install_dir("kotlin", version)
            .join("bin")
            .join("kotlinc"),
        "Kotlin install did not contain bin/kotlinc",
    )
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
        "linux" => Ok("linux"),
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
    let body = download_string("https://api.adoptium.net/v3/info/available_releases")?;
    #[derive(Deserialize)]
    struct AvailableReleases {
        available_releases: Vec<u32>,
    }
    let index: AvailableReleases = serde_json::from_str(&body)
        .map_err(|e| error(format!("invalid Adoptium release index: {e}")))?;
    Ok(index
        .available_releases
        .into_iter()
        .map(|v| v.to_string())
        .collect())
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

fn install_bun(paths: &OpenVmPaths, version: &str) -> FetchResult<()> {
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
    if let Some(shasums) = release
        .assets
        .iter()
        .find(|asset| asset.name == "SHASUMS256.txt")
    {
        let contents = download_string(&shasums.browser_download_url)?;
        if let Some(checksum) = parse_checksums(&contents, &asset.name) {
            verify_sha256(&archive, &checksum)?;
        }
    }
    let dir = paths.install_dir("bun", version);
    extract_zip(&archive, &dir)?;
    move_root_files_into_bin(&dir)?;
    link_bunx(&dir)?;
    require_file(
        &dir.join("bin").join("bun"),
        "Bun install did not contain bin/bun",
    )
}

fn install_deno(paths: &OpenVmPaths, version: &str) -> FetchResult<()> {
    let release = deno_release(version)?;
    let target = python_target_triple()?;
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
    verify_sha256(&archive, &checksum)?;
    let dir = paths.install_dir("deno", version);
    extract_zip(&archive, &dir)?;
    move_root_files_into_bin(&dir)?;
    require_file(
        &dir.join("bin").join("deno"),
        "Deno install did not contain bin/deno",
    )
}

fn install_ruby(paths: &OpenVmPaths, version: &str) -> FetchResult<()> {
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
    let status = Command::new("bash")
        .arg(&script)
        .arg(version)
        .arg(paths.install_dir("ruby", version))
        .env("RUBY_BUILD_DEFINITIONS", &definitions)
        .status()
        .map_err(|e| io_error("failed to run ruby-build", e))?;
    if !status.success() {
        return Err(error(format!("ruby-build failed for Ruby {version}")));
    }
    require_file(
        &paths.install_dir("ruby", version).join("bin").join("ruby"),
        "Ruby install did not contain bin/ruby",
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
        if path.is_file() {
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
    Ok(format!("{}-{}", host_os()?, bun_arch()?))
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

fn ruby_build_ref() -> FetchResult<String> {
    let body = download_string("https://api.github.com/repos/rbenv/ruby-build/releases/latest")?;
    #[derive(Deserialize)]
    struct Release {
        tag_name: String,
    }
    let release: Release = serde_json::from_str(&body)
        .map_err(|e| error(format!("invalid ruby-build release: {e}")))?;
    Ok(release.tag_name)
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
    let mut path = paths
        .install_dir(&canonical, version)
        .join("bin")
        .join(executable);
    if Runtime::from_tool(tool) == Some(Runtime::Python)
        && executable == "python"
        && !path.is_file()
    {
        path = paths
            .install_dir(&canonical, version)
            .join("bin")
            .join("python3");
    }
    if Runtime::from_tool(tool) == Some(Runtime::Node)
        && matches!(executable, "pnpm" | "yarn")
        && !path.is_file()
    {
        path = paths
            .install_dir(&canonical, version)
            .join("bin")
            .join("corepack");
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
            .status()
            .map_err(|e| io_error("failed to run rustup run", e));
    }
    if Runtime::from_tool(tool) == Some(Runtime::Node) && matches!(executable, "pnpm" | "yarn") {
        let canonical = Runtime::Node.canonical();
        let direct = paths
            .install_dir(canonical, version)
            .join("bin")
            .join(executable);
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

pub fn ensure_shims(paths: &OpenVmPaths, executables: &[String]) -> FetchResult<()> {
    fs::create_dir_all(paths.shims_dir()).map_err(|e| io_error("failed to create shims dir", e))?;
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
            fs::copy(&current, &shim).map_err(|e| io_error("failed to create shim", e))?;
        }
    }
    Ok(())
}

fn command_with_install_path(
    paths: &OpenVmPaths,
    tool: &str,
    version: &str,
    binary: &Path,
) -> Command {
    let mut command = Command::new(binary);
    let canonical = Runtime::from_tool(tool)
        .map(|runtime| runtime.canonical().to_string())
        .unwrap_or_else(|| tool.to_string());
    let install_bin = paths.install_dir(&canonical, version).join("bin");
    let current_path = std::env::var("PATH").unwrap_or_default();
    command.env(
        "PATH",
        format!(
            "{}:{}:{current_path}",
            install_bin.display(),
            paths.shims_dir().display()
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
    command
}

fn rustup_home(paths: &OpenVmPaths) -> PathBuf {
    paths.root.join("rustup-home")
}

fn cargo_home(paths: &OpenVmPaths) -> PathBuf {
    paths.root.join("cargo-home")
}

fn rustup_bin(paths: &OpenVmPaths) -> PathBuf {
    cargo_home(paths).join("bin").join("rustup")
}

fn download_file_once(url: &str, destination: &Path) -> FetchResult<()> {
    if destination.exists() {
        return Ok(());
    }
    if let Some(parent) = destination.parent() {
        fs::create_dir_all(parent).map_err(|e| io_error("failed to create cache dir", e))?;
    }
    let temporary = destination.with_extension("download");
    let _ = fs::remove_file(&temporary);
    let status = Command::new("curl")
        .args(["-fL", "--retry", "3", "--connect-timeout", "20", "-o"])
        .arg(&temporary)
        .arg(url)
        .status()
        .map_err(|e| io_error("failed to start curl", e))?;
    if !status.success() {
        let _ = fs::remove_file(&temporary);
        return Err(error(format!("download failed for {url}")));
    }
    fs::rename(&temporary, destination).map_err(|e| io_error("failed to store download", e))
}

fn download_string(url: &str) -> FetchResult<String> {
    let output = Command::new("curl")
        .args([
            "-fsSL",
            "--retry",
            "3",
            "--connect-timeout",
            "20",
            "-A",
            "ovm",
        ])
        .arg(url)
        .output()
        .map_err(|e| io_error("failed to start curl", e))?;
    if !output.status.success() {
        return Err(error(format!(
            "download failed for {url}: {}",
            String::from_utf8_lossy(&output.stderr)
        )));
    }
    String::from_utf8(output.stdout).map_err(|e| error(format!("invalid UTF-8 response: {e}")))
}

fn extract_tar_gz(archive: &Path, destination: &Path) -> FetchResult<()> {
    if destination.exists() {
        fs::remove_dir_all(destination).map_err(|e| io_error("failed to replace install", e))?;
    }
    fs::create_dir_all(destination).map_err(|e| io_error("failed to create install dir", e))?;
    let status = Command::new("tar")
        .arg("-xzf")
        .arg(archive)
        .arg("-C")
        .arg(destination)
        .args(["--strip-components", "1"])
        .status()
        .map_err(|e| io_error("failed to start tar", e))?;
    if !status.success() {
        let _ = fs::remove_dir_all(destination);
        return Err(error(format!("failed to extract {}", archive.display())));
    }
    Ok(())
}

fn extract_zip(archive: &Path, destination: &Path) -> FetchResult<()> {
    if destination.exists() {
        fs::remove_dir_all(destination).map_err(|e| io_error("failed to replace install", e))?;
    }
    fs::create_dir_all(destination).map_err(|e| io_error("failed to create install dir", e))?;
    let file = fs::File::open(archive).map_err(|e| io_error("failed to open archive", e))?;
    let mut archive = zip::ZipArchive::new(file)
        .map_err(|e| error(format!("failed to read {}: {e}", archive.display())))?;
    let mut names = Vec::new();
    for index in 0..archive.len() {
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
    for index in 0..archive.len() {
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

fn require_file(path: &Path, message: &str) -> FetchResult<()> {
    if path.is_file() {
        Ok(())
    } else {
        Err(error(format!("{message}: {}", path.display())))
    }
}

fn parse_checksums(contents: &str, artifact: &str) -> Option<String> {
    contents.lines().find_map(|line| {
        let mut parts = line.split_whitespace();
        let checksum = parts.next()?;
        let file = parts.next()?.trim_start_matches('*');
        (file == artifact).then(|| checksum.to_string())
    })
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
        other => Err(error(format!("unsupported operating system: {other}"))),
    }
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
        ("linux", "aarch64") => Ok("aarch64-unknown-linux-gnu"),
        ("linux", "x86_64") => Ok("x86_64-unknown-linux-gnu"),
        (os, arch) => Err(error(format!("unsupported rustup target: {arch}-{os}"))),
    }
}

fn python_target_triple() -> FetchResult<&'static str> {
    match (std::env::consts::OS, std::env::consts::ARCH) {
        ("macos", "aarch64") => Ok("aarch64-apple-darwin"),
        ("macos", "x86_64") => Ok("x86_64-apple-darwin"),
        ("linux", "aarch64") => Ok("aarch64-unknown-linux-gnu"),
        ("linux", "x86_64") => Ok("x86_64-unknown-linux-gnu"),
        (os, arch) => Err(error(format!("unsupported Python target: {arch}-{os}"))),
    }
}

#[derive(Deserialize)]
struct NodeRelease {
    version: String,
    #[serde(default)]
    lts: serde_json::Value,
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
            if let Some(version) = parse_cpython_asset_version(&asset.name) {
                versions.push(version);
            }
        }
    }
    versions.sort_by(|a, b| compare_versions(b, a));
    versions.dedup();
    Ok(versions)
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
    for release in python_releases(5)? {
        for asset in release.assets {
            if asset.name.starts_with(&format!("cpython-{version}+"))
                && asset.name.contains(target)
                && asset.name.ends_with("install_only.tar.gz")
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
    use super::*;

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
}
