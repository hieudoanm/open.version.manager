use anyhow::{Context, Result, bail};
use sha2::{Digest, Sha256};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;

pub fn download_file(url: &str, destination: &Path) -> Result<PathBuf> {
    if let Some(parent) = destination.parent() {
        fs::create_dir_all(parent)?;
    }
    let temporary = destination.with_extension("download");
    let _ = fs::remove_file(&temporary);
    let status = Command::new("curl")
        .args([
            "-fL",
            "--retry",
            "3",
            "--connect-timeout",
            "20",
            "-A",
            concat!("ovm/", env!("CARGO_PKG_VERSION")),
            "-o",
        ])
        .arg(&temporary)
        .arg(url)
        .status()
        .context("failed to start curl")?;
    if !status.success() {
        let _ = fs::remove_file(&temporary);
        bail!("download failed for {url} (curl exited with {status})");
    }
    fs::rename(&temporary, destination).with_context(|| {
        format!(
            "failed to move downloaded file to {}",
            destination.display()
        )
    })?;
    Ok(destination.to_path_buf())
}

pub fn download_string(url: &str) -> Result<String> {
    let output = Command::new("curl")
        .args([
            "-fsSL",
            "--retry",
            "3",
            "--connect-timeout",
            "20",
            "-A",
            concat!("ovm/", env!("CARGO_PKG_VERSION")),
        ])
        .arg(url)
        .output()
        .context("failed to start curl")?;
    if !output.status.success() {
        bail!(
            "download failed for {url}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
    Ok(String::from_utf8(output.stdout)?)
}

pub fn sha256_file(path: &Path) -> Result<String> {
    let mut file = fs::File::open(path)
        .with_context(|| format!("failed to open {}", path.display()))?;
    let mut hasher = Sha256::new();
    io::copy(&mut file, &mut hasher)?;
    Ok(hex::encode(hasher.finalize()))
}

pub fn verify_sha256(path: &Path, expected: &str) -> Result<()> {
    let actual = sha256_file(path)?;
    if !actual.eq_ignore_ascii_case(expected.trim()) {
        bail!(
            "checksum mismatch for {}: expected {}, got {}",
            path.display(),
            expected.trim(),
            actual
        );
    }
    Ok(())
}

pub fn extract_tar_gz_strip_root(archive: &Path, destination: &Path) -> Result<()> {
    if destination.exists() {
        bail!("install destination already exists: {}", destination.display());
    }
    let parent = destination
        .parent()
        .ok_or_else(|| anyhow::anyhow!("install destination has no parent"))?;
    fs::create_dir_all(parent)?;
    let temporary = parent.join(format!(
        ".extract-{}-{}",
        destination
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("ovm"),
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&temporary);
    fs::create_dir_all(&temporary)?;
    let status = Command::new("tar")
        .arg("-xzf")
        .arg(archive)
        .arg("-C")
        .arg(&temporary)
        .arg("--strip-components")
        .arg("1")
        .status()
        .context("failed to start tar")?;
    if !status.success() {
        let _ = fs::remove_dir_all(&temporary);
        bail!("failed to extract {}", archive.display());
    }
    if let Err(error) = fs::rename(&temporary, destination) {
        let _ = fs::remove_dir_all(&temporary);
        return Err(error).with_context(|| {
            format!(
                "failed to move extracted archive into {}",
                destination.display()
            )
        });
    }
    Ok(())
}

pub fn parse_checksums_file(contents: &str, artifact_name: &str) -> Option<String> {
    contents.lines().find_map(|line| {
        let mut parts = line.split_whitespace();
        let checksum = parts.next()?;
        let file = parts.next()?.trim_start_matches('*');
        (file == artifact_name).then(|| checksum.to_string())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_checksum_lines() {
        let contents = "abc123  node-v22.0.0.tar.gz\ndef456 *other.tar.gz\n";
        assert_eq!(
            parse_checksums_file(contents, "node-v22.0.0.tar.gz"),
            Some("abc123".into())
        );
        assert_eq!(
            parse_checksums_file(contents, "other.tar.gz"),
            Some("def456".into())
        );
    }
}
