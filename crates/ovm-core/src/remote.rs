use crate::download::download_string;
use crate::tool::{Tool, sort_versions_descending, version_matches_prefix};
use anyhow::{Context, Result, bail};
use serde::Deserialize;

#[derive(Debug, Deserialize)]
struct NodeRelease {
    version: String,
    #[serde(default)]
    lts: serde_json::Value,
}

#[derive(Debug, Deserialize)]
struct GoRelease {
    version: String,
    #[serde(default)]
    stable: bool,
}

#[derive(Debug, Deserialize)]
struct GithubRelease {
    tag_name: String,
    #[serde(default)]
    assets: Vec<GithubAsset>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct GithubAsset {
    pub name: String,
    pub browser_download_url: String,
    #[serde(default)]
    pub digest: Option<String>,
}

pub fn remote_versions(tool: Tool) -> Result<Vec<String>> {
    let mut versions = match tool {
        Tool::Node => node_versions()?,
        Tool::Go => go_versions()?,
        Tool::Python => python_versions()?,
        Tool::Rust => rust_versions()?,
    };
    if tool != Tool::Rust {
        sort_versions_descending(&mut versions);
    }
    Ok(versions)
}

pub fn latest_remote_matching(tool: Tool, prefix: &str) -> Result<Option<String>> {
    let normalized = tool.normalize_exact(prefix);
    let versions = remote_versions(tool)?;
    if matches!(normalized.as_str(), "latest" | "stable") && tool == Tool::Rust {
        return Ok(Some("stable".into()));
    }
    if normalized == "latest" {
        return Ok(versions.first().cloned());
    }
    if tool == Tool::Node && normalized == "lts" {
        return node_latest_lts().map(Some);
    }
    Ok(versions
        .into_iter()
        .find(|version| version_matches_prefix(version, &normalized)))
}

fn node_versions() -> Result<Vec<String>> {
    let body = download_string("https://nodejs.org/dist/index.json")?;
    let releases: Vec<NodeRelease> = serde_json::from_str(&body).context("invalid Node.js release index")?;
    Ok(releases
        .into_iter()
        .map(|release| release.version.trim_start_matches('v').to_string())
        .collect())
}

pub fn node_latest_lts() -> Result<String> {
    let body = download_string("https://nodejs.org/dist/index.json")?;
    let releases: Vec<NodeRelease> = serde_json::from_str(&body).context("invalid Node.js release index")?;
    releases
        .into_iter()
        .find(|release| !matches!(release.lts, serde_json::Value::Bool(false) | serde_json::Value::Null))
        .map(|release| release.version.trim_start_matches('v').to_string())
        .ok_or_else(|| anyhow::anyhow!("no Node.js LTS release found"))
}

fn go_versions() -> Result<Vec<String>> {
    let body = download_string("https://go.dev/dl/?mode=json")?;
    let releases: Vec<GoRelease> = serde_json::from_str(&body).context("invalid Go release index")?;
    Ok(releases
        .into_iter()
        .filter(|release| release.stable)
        .map(|release| release.version.trim_start_matches("go").to_string())
        .collect())
}

fn python_versions() -> Result<Vec<String>> {
    let mut versions = Vec::new();
    for page in 1..=3 {
        let url = format!(
            "https://api.github.com/repos/astral-sh/python-build-standalone/releases?per_page=100&page={page}"
        );
        let body = download_string(&url)?;
        let releases: Vec<GithubRelease> = serde_json::from_str(&body)
            .with_context(|| format!("invalid python-build-standalone release response on page {page}"))?;
        if releases.is_empty() {
            break;
        }
        for release in releases {
            for asset in release.assets {
                if !asset.name.ends_with("install_only.tar.gz") {
                    continue;
                }
                if let Some(version) = parse_cpython_asset_version(&asset.name) {
                    versions.push(version);
                }
            }
        }
    }
    Ok(versions)
}

fn rust_versions() -> Result<Vec<String>> {
    let mut versions = vec!["stable".to_string(), "beta".to_string(), "nightly".to_string()];
    if let Ok(body) = download_string("https://static.rust-lang.org/dist/channel-rust-stable.toml") {
        if let Some(version) = body.lines().find_map(|line| {
            line.trim()
                .strip_prefix("version = \"")
                .and_then(|rest| rest.strip_suffix('\"'))
                .map(ToOwned::to_owned)
        }) {
            versions.insert(1, version);
        }
    }
    Ok(versions)
}

pub fn parse_cpython_asset_version(asset_name: &str) -> Option<String> {
    let rest = asset_name.strip_prefix("cpython-")?;
    let end = rest.find('+')?;
    let version = &rest[..end];
    version
        .split('.')
        .all(|part| !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit()))
        .then(|| version.to_string())
}

pub fn python_asset_for(version: &str) -> Result<GithubAsset> {
    let target = python_target_triple()?;
    for page in 1..=5 {
        let url = format!(
            "https://api.github.com/repos/astral-sh/python-build-standalone/releases?per_page=100&page={page}"
        );
        let body = download_string(&url)?;
        let releases: Vec<GithubRelease> = serde_json::from_str(&body)
            .with_context(|| format!("invalid python-build-standalone release response on page {page}"))?;
        if releases.is_empty() {
            break;
        }
        for release in releases {
            for asset in release.assets {
                if asset.name.starts_with(&format!("cpython-{version}+"))
                    && asset.name.contains(target)
                    && asset.name.ends_with("install_only.tar.gz")
                {
                    return Ok(asset);
                }
            }
        }
    }
    bail!("no standalone CPython {version} build found for {target}")
}

pub fn host_os() -> Result<&'static str> {
    match std::env::consts::OS {
        "macos" => Ok("darwin"),
        "linux" => Ok("linux"),
        other => bail!("unsupported operating system for ovm archives: {other}"),
    }
}

pub fn host_arch() -> Result<&'static str> {
    match std::env::consts::ARCH {
        "aarch64" => Ok("arm64"),
        "x86_64" => Ok("x64"),
        other => bail!("unsupported CPU architecture for ovm archives: {other}"),
    }
}

fn python_target_triple() -> Result<&'static str> {
    match (std::env::consts::OS, std::env::consts::ARCH) {
        ("macos", "aarch64") => Ok("aarch64-apple-darwin"),
        ("macos", "x86_64") => Ok("x86_64-apple-darwin"),
        ("linux", "aarch64") => Ok("aarch64-unknown-linux-gnu"),
        ("linux", "x86_64") => Ok("x86_64-unknown-linux-gnu"),
        (os, arch) => bail!("unsupported Python standalone target: {arch}-{os}"),
    }
}

pub fn rustup_target_triple() -> Result<&'static str> {
    match (std::env::consts::OS, std::env::consts::ARCH) {
        ("macos", "aarch64") => Ok("aarch64-apple-darwin"),
        ("macos", "x86_64") => Ok("x86_64-apple-darwin"),
        ("linux", "aarch64") => Ok("aarch64-unknown-linux-gnu"),
        ("linux", "x86_64") => Ok("x86_64-unknown-linux-gnu"),
        (os, arch) => bail!("unsupported rustup target: {arch}-{os}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_python_asset_versions() {
        assert_eq!(
            parse_cpython_asset_version(
                "cpython-3.12.8+20241205-aarch64-apple-darwin-install_only.tar.gz"
            ),
            Some("3.12.8".into())
        );
        assert_eq!(parse_cpython_asset_version("pypy-3.10.tar.gz"), None);
    }
}
