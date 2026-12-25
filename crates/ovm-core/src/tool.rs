use anyhow::{Error, anyhow};
use serde::{Deserialize, Serialize};
use std::fmt;
use std::str::FromStr;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Tool {
    Node,
    Go,
    Python,
    Rust,
}

impl Tool {
    pub const ALL: [Tool; 4] = [Tool::Node, Tool::Go, Tool::Python, Tool::Rust];

    pub fn as_str(self) -> &'static str {
        match self {
            Tool::Node => "node",
            Tool::Go => "go",
            Tool::Python => "python",
            Tool::Rust => "rust",
        }
    }

    pub fn primary_executable(self) -> &'static str {
        match self {
            Tool::Node => "node",
            Tool::Go => "go",
            Tool::Python => "python3",
            Tool::Rust => "rustc",
        }
    }

    pub fn shimmed_executables(self) -> &'static [&'static str] {
        match self {
            Tool::Node => &["node", "npm", "npx", "corepack"],
            Tool::Go => &["go", "gofmt"],
            Tool::Python => &["python", "python3", "pip", "pip3"],
            Tool::Rust => &["rustc", "cargo", "rustdoc", "rustfmt"],
        }
    }

    pub fn version_file(self) -> &'static str {
        match self {
            Tool::Node => ".nvmrc",
            Tool::Go => ".go-version",
            Tool::Python => ".python-version",
            Tool::Rust => ".rust-toolchain",
        }
    }

    pub fn normalize_exact(self, version: &str) -> String {
        let trimmed = version.trim();
        match self {
            Tool::Node => trimmed.strip_prefix('v').unwrap_or(trimmed).to_string(),
            Tool::Go => trimmed.strip_prefix("go").unwrap_or(trimmed).to_string(),
            Tool::Python => trimmed
                .strip_prefix("python-")
                .or_else(|| trimmed.strip_prefix("cpython-"))
                .unwrap_or(trimmed)
                .to_string(),
            Tool::Rust => trimmed.to_string(),
        }
    }
}

impl fmt::Display for Tool {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for Tool {
    type Err = Error;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value.to_ascii_lowercase().as_str() {
            "node" | "nodejs" | "node.js" => Ok(Tool::Node),
            "go" | "golang" => Ok(Tool::Go),
            "python" | "python3" | "py" => Ok(Tool::Python),
            "rust" | "rustlang" => Ok(Tool::Rust),
            other => Err(anyhow!(
                "unknown tool '{other}' (expected node, go, python, or rust)"
            )),
        }
    }
}

pub fn numeric_version_key(version: &str) -> (Vec<u64>, String) {
    let cleaned = version
        .trim()
        .trim_start_matches('v')
        .trim_start_matches("go")
        .trim_start_matches("cpython-");
    let mut numbers = Vec::new();
    for part in cleaned.split(['.', '-', '+']) {
        if numbers.len() == 4 {
            break;
        }
        if let Ok(number) = part.parse::<u64>() {
            numbers.push(number);
        } else {
            break;
        }
    }
    while numbers.len() < 4 {
        numbers.push(0);
    }
    (numbers, cleaned.to_string())
}

pub fn sort_versions_descending(versions: &mut Vec<String>) {
    versions.sort_by(|a, b| numeric_version_key(b).cmp(&numeric_version_key(a)));
    versions.dedup();
}

pub fn version_matches_prefix(version: &str, prefix: &str) -> bool {
    let prefix = prefix
        .trim()
        .trim_start_matches('v')
        .trim_start_matches("go");
    version == prefix || version.starts_with(&format!("{prefix}."))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_tool_aliases() {
        assert_eq!("nodejs".parse::<Tool>().unwrap(), Tool::Node);
        assert_eq!("python3".parse::<Tool>().unwrap(), Tool::Python);
    }

    #[test]
    fn sorts_versions() {
        let mut versions = vec!["1.9.0".into(), "1.10.0".into(), "1.10.1".into()];
        sort_versions_descending(&mut versions);
        assert_eq!(versions, ["1.10.1", "1.10.0", "1.9.0"]);
    }

    #[test]
    fn matches_partial_versions() {
        assert!(version_matches_prefix("22.12.0", "22"));
        assert!(version_matches_prefix("22.12.0", "22.12"));
        assert!(!version_matches_prefix("2.12.0", "22"));
    }
}
