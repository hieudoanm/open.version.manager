use crate::layout::Layout;
use crate::tool::Tool;
use anyhow::{Context, Result};
use serde_json::{Map, Value, json};
use std::fs;

fn read_object(path: &std::path::Path) -> Result<Map<String, Value>> {
    if !path.exists() {
        return Ok(Map::new());
    }
    let raw = fs::read_to_string(path)
        .with_context(|| format!("failed to read {}", path.display()))?;
    if raw.trim().is_empty() {
        return Ok(Map::new());
    }
    match serde_json::from_str::<Value>(&raw)? {
        Value::Object(object) => Ok(object),
        _ => Ok(Map::new()),
    }
}

fn write_object(path: &std::path::Path, object: &Map<String, Value>) -> Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let temporary = path.with_extension("tmp");
    fs::write(&temporary, serde_json::to_string_pretty(object)? + "\n")
        .with_context(|| format!("failed to write {}", temporary.display()))?;
    fs::rename(&temporary, path)
        .with_context(|| format!("failed to replace {}", path.display()))?;
    Ok(())
}

pub fn current_versions(layout: &Layout) -> Result<Map<String, Value>> {
    read_object(&layout.state_path())
}

pub fn current_version(layout: &Layout, tool: Tool) -> Result<Option<String>> {
    Ok(current_versions(layout)?
        .get(tool.as_str())
        .and_then(Value::as_str)
        .map(ToOwned::to_owned))
}

pub fn set_current_version(layout: &Layout, tool: Tool, version: &str) -> Result<()> {
    let mut object = current_versions(layout)?;
    object.insert(tool.as_str().into(), json!(version));
    write_object(&layout.state_path(), &object)
}

pub fn clear_current_version(layout: &Layout, tool: Tool, version: &str) -> Result<()> {
    let mut object = current_versions(layout)?;
    if object.get(tool.as_str()).and_then(Value::as_str) == Some(version) {
        object.remove(tool.as_str());
        write_object(&layout.state_path(), &object)?;
    }
    Ok(())
}

pub fn aliases(layout: &Layout) -> Result<Map<String, Value>> {
    read_object(&layout.aliases_path())
}

pub fn alias_version(layout: &Layout, tool: Tool, name: &str) -> Result<Option<String>> {
    Ok(aliases(layout)?
        .get(tool.as_str())
        .and_then(Value::as_object)
        .and_then(|tool_aliases| tool_aliases.get(name))
        .and_then(Value::as_str)
        .map(ToOwned::to_owned))
}

pub fn set_alias(layout: &Layout, tool: Tool, name: &str, version: &str) -> Result<()> {
    let mut object = aliases(layout)?;
    let entry = object
        .entry(tool.as_str().to_string())
        .or_insert_with(|| json!({}));
    if !entry.is_object() {
        *entry = json!({});
    }
    entry
        .as_object_mut()
        .expect("entry was just normalized to an object")
        .insert(name.to_string(), json!(version));
    write_object(&layout.aliases_path(), &object)
}

pub fn remove_alias(layout: &Layout, tool: Tool, name: &str) -> Result<bool> {
    let mut object = aliases(layout)?;
    let removed = object
        .get_mut(tool.as_str())
        .and_then(Value::as_object_mut)
        .is_some_and(|tool_aliases| tool_aliases.remove(name).is_some());
    if removed {
        write_object(&layout.aliases_path(), &object)?;
    }
    Ok(removed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn current_version_round_trip() {
        let directory = tempdir().unwrap();
        let layout = Layout::new(directory.path().to_path_buf());
        layout.ensure().unwrap();
        set_current_version(&layout, Tool::Node, "22.12.0").unwrap();
        assert_eq!(
            current_version(&layout, Tool::Node).unwrap(),
            Some("22.12.0".into())
        );
        clear_current_version(&layout, Tool::Node, "22.12.0").unwrap();
        assert_eq!(current_version(&layout, Tool::Node).unwrap(), None);
    }

    #[test]
    fn alias_round_trip() {
        let directory = tempdir().unwrap();
        let layout = Layout::new(directory.path().to_path_buf());
        layout.ensure().unwrap();
        set_alias(&layout, Tool::Node, "default", "22").unwrap();
        assert_eq!(
            alias_version(&layout, Tool::Node, "default").unwrap(),
            Some("22".into())
        );
        assert!(remove_alias(&layout, Tool::Node, "default").unwrap());
        assert_eq!(alias_version(&layout, Tool::Node, "default").unwrap(), None);
    }
}
