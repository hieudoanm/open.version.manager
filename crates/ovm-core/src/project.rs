use crate::tool::Tool;
use std::fs;
use std::path::{Path, PathBuf};

pub fn discover_project_version(tool: Tool, start: &Path) -> Option<String> {
    for ancestor in start.ancestors() {
        let specific = ancestor.join(tool.version_file());
        if specific.is_file()
            && let Some(version) = read_version_file(tool, &specific)
        {
            return Some(version);
        }
        let tool_versions = ancestor.join(".tool-versions");
        if tool_versions.is_file()
            && let Some(version) = read_tool_versions(tool, &tool_versions)
        {
            return Some(version);
        }
    }
    None
}

fn read_version_file(tool: Tool, path: &Path) -> Option<String> {
    let text = fs::read_to_string(path).ok()?;
    if tool == Tool::Rust && path.extension().and_then(|ext| ext.to_str()) == Some("toml") {
        return parse_rust_toolchain_toml(&text);
    }
    let first = text.lines().map(str::trim).find(|line| {
        !line.is_empty() && !line.starts_with('#') && !line.starts_with('[')
    })?;
    if tool == Tool::Rust && first.contains('=') {
        return parse_rust_toolchain_toml(&text);
    }
    Some(normalize_project_token(tool, first))
}

fn read_tool_versions(tool: Tool, path: &Path) -> Option<String> {
    let text = fs::read_to_string(path).ok()?;
    for line in text.lines() {
        let uncommented = line.split('#').next()?.trim();
        if uncommented.is_empty() {
            continue;
        }
        let mut parts = uncommented.split_whitespace();
        let name = parts.next()?;
        let version = parts.next()?;
        if name.parse::<Tool>().ok() == Some(tool) {
            return Some(normalize_project_token(tool, version));
        }
    }
    None
}

fn normalize_project_token(tool: Tool, token: &str) -> String {
    let token = token.trim();
    if tool == Tool::Node && token.starts_with("lts/") {
        "lts".to_string()
    } else {
        tool.normalize_exact(token)
    }
}

fn parse_rust_toolchain_toml(text: &str) -> Option<String> {
    text.lines().find_map(|line| {
        let line = line.split('#').next()?.trim();
        let (key, value) = line.split_once('=')?;
        if key.trim() != "channel" {
            return None;
        }
        Some(value.trim().trim_matches('"').trim_matches('\'').to_string())
    })
}

pub fn find_project_file(tool: Tool, start: &Path) -> Option<PathBuf> {
    start
        .ancestors()
        .map(|ancestor| ancestor.join(tool.version_file()))
        .find(|path| path.is_file())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn discovers_nvmrc_upwards() {
        let directory = tempdir().unwrap();
        let nested = directory.path().join("a/b");
        fs::create_dir_all(&nested).unwrap();
        fs::write(directory.path().join(".nvmrc"), "v22\n").unwrap();
        assert_eq!(
            discover_project_version(Tool::Node, &nested),
            Some("22".into())
        );
    }

    #[test]
    fn discovers_tool_versions() {
        let directory = tempdir().unwrap();
        fs::write(
            directory.path().join(".tool-versions"),
            "nodejs 22.12.0\ngolang 1.23.4\npython3 3.12.8\n",
        )
        .unwrap();
        assert_eq!(
            discover_project_version(Tool::Go, directory.path()),
            Some("1.23.4".into())
        );
    }

    #[test]
    fn parses_rust_toolchain_channel() {
        let text = "[toolchain]\nchannel = \"1.85.0\"\ncomponents = [\"rustfmt\"]\n";
        assert_eq!(parse_rust_toolchain_toml(text), Some("1.85.0".into()));
    }
}
