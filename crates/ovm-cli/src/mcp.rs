//! Minimal stdio Model Context Protocol server for editor and agent integrations.

use std::io::{self, Read, Write};
use std::path::Path;

use ovm_core::{Lockfile, OpenVmPaths, resolve};
use serde_json::{Value, json};

use crate::{fetch, report};

const PROTOCOL_VERSION: &str = "2024-11-05";

pub fn run(paths: &OpenVmPaths, cwd: &Path) -> Result<(), String> {
    let stdin = io::stdin();
    let stdout = io::stdout();
    let mut input = stdin.lock();
    let mut output = stdout.lock();
    while let Some(frame) = read_frame(&mut input).map_err(|error| error.to_string())? {
        let request: Value = match serde_json::from_slice(&frame) {
            Ok(request) => request,
            Err(error) => {
                write_message(
                    &mut output,
                    &error_response(Value::Null, -32700, &format!("parse error: {error}")),
                )
                .map_err(|error| error.to_string())?;
                continue;
            }
        };
        let Some(method) = request.get("method").and_then(Value::as_str) else {
            continue;
        };
        let id = request.get("id").cloned();
        let params = request.get("params").cloned().unwrap_or(Value::Null);
        let response = match method {
            "initialize" => id.map(|id| {
                success_response(
                    id,
                    json!({
                        "protocolVersion": params
                            .get("protocolVersion")
                            .and_then(Value::as_str)
                            .unwrap_or(PROTOCOL_VERSION),
                        "capabilities": { "tools": {} },
                        "serverInfo": {
                            "name": "ovm",
                            "version": env!("CARGO_PKG_VERSION"),
                        },
                    }),
                )
            }),
            "notifications/initialized" | "notifications/cancelled" => None,
            "ping" => id.map(|id| success_response(id, json!({}))),
            "tools/list" => id.map(|id| success_response(id, tools_list())),
            "tools/call" => id.map(|id| {
                let name = params.get("name").and_then(Value::as_str).unwrap_or("");
                let arguments = params
                    .get("arguments")
                    .cloned()
                    .unwrap_or_else(|| json!({}));
                match call_tool(paths, cwd, name, &arguments) {
                    Ok(result) => success_response(id, tool_result(result, false)),
                    Err(error) => {
                        success_response(id, tool_result(json!({ "error": error }), true))
                    }
                }
            }),
            _ => id.map(|id| error_response(id, -32601, &format!("method not found: {method}"))),
        };
        if let Some(response) = response {
            write_message(&mut output, &response).map_err(|error| error.to_string())?;
        }
    }
    Ok(())
}

fn tools_list() -> Value {
    json!({
        "tools": [
            {
                "name": "ovm_inventory",
                "description": "List known tools, installed versions and current resolution state",
                "inputSchema": { "type": "object", "properties": {} },
            },
            {
                "name": "ovm_current",
                "description": "Resolve the current version for one tool",
                "inputSchema": {
                    "type": "object",
                    "properties": { "tool": { "type": "string" } },
                    "required": ["tool"],
                },
            },
            {
                "name": "ovm_install",
                "description": "Install a tool version requirement after resolving it remotely",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "tool": { "type": "string" },
                        "version": { "type": "string" },
                    },
                    "required": ["tool", "version"],
                },
            },
            {
                "name": "ovm_sync",
                "description": "Install exact versions recorded in the project ovm.lock",
                "inputSchema": { "type": "object", "properties": {} },
            },
            {
                "name": "ovm_outdated",
                "description": "Compare installed versions with compatible remote versions",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "tools": { "type": "array", "items": { "type": "string" } },
                    },
                },
            },
            {
                "name": "ovm_doctor",
                "description": "Inspect OpenVM paths, shims and plugin state",
                "inputSchema": { "type": "object", "properties": {} },
            },
        ]
    })
}

fn call_tool(
    paths: &OpenVmPaths,
    cwd: &Path,
    name: &str,
    arguments: &Value,
) -> Result<Value, String> {
    let registry = ovm_core::Registry::load_dir(&paths.plugins_dir())
        .map_err(|error| format!("failed to load plugins: {error}"))?;
    match name {
        "ovm_inventory" => serde_json::to_value(report::inventory(paths, cwd, &registry))
            .map_err(|error| error.to_string()),
        "ovm_current" => {
            let requested = arguments
                .get("tool")
                .and_then(Value::as_str)
                .ok_or_else(|| "missing tool".to_string())?;
            let tool = report::canonical_tool(&registry, requested);
            let installed = report::installed_versions(paths, &tool);
            let resolution = resolve(paths, &registry, &tool, cwd, &installed)
                .map_err(|error| error.to_string())?;
            Ok(json!({
                "tool": resolution.tool,
                "version": resolution.version,
                "requirement": resolution.req,
                "source": report::source_name(&resolution.source),
            }))
        }
        "ovm_install" => {
            let requested = arguments
                .get("tool")
                .and_then(Value::as_str)
                .ok_or_else(|| "missing tool".to_string())?;
            let version = arguments
                .get("version")
                .and_then(Value::as_str)
                .ok_or_else(|| "missing version".to_string())?;
            let tool = report::canonical_tool(&registry, requested);
            let resolved = fetch::resolve_remote(&tool, version)
                .map_err(|error| format!("could not resolve {tool}@{version}: {error}"))?;
            let dir = fetch::install(paths, &tool, &resolved)
                .map_err(|error| format!("failed to install {tool}@{resolved}: {error}"))?;
            Ok(json!({
                "tool": tool,
                "version": resolved,
                "path": dir,
            }))
        }
        "ovm_sync" => {
            let lock_path = paths.lock_file(cwd);
            let lock = Lockfile::load(&lock_path)
                .map_err(|error| format!("failed to read {}: {error}", lock_path.display()))?;
            if lock.tools.is_empty() {
                return Err(format!("{} contains no locked tools", lock_path.display()));
            }
            let mut installed = Vec::new();
            let mut errors = Vec::new();
            for (tool, locked) in &lock.tools {
                match fetch::install(paths, tool, &locked.version).and_then(|path| {
                    fetch::validate_locked_provenance(
                        &path,
                        tool,
                        &locked.version,
                        locked.checksum.as_deref(),
                        locked.url.as_deref(),
                    )
                    .map(|()| path)
                }) {
                    Ok(path) => installed.push(json!({
                        "tool": tool,
                        "version": locked.version,
                        "path": path,
                    })),
                    Err(error) => errors.push(format!("{tool}@{}: {error}", locked.version)),
                }
            }
            if errors.is_empty() {
                Ok(json!({ "installed": installed, "errors": errors }))
            } else {
                Err(format!("sync incomplete: {}", errors.join("; ")))
            }
        }
        "ovm_outdated" => {
            let tools = arguments
                .get("tools")
                .and_then(Value::as_array)
                .map(|tools| {
                    tools
                        .iter()
                        .filter_map(Value::as_str)
                        .map(ToOwned::to_owned)
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default();
            serde_json::to_value(report::outdated(paths, cwd, &registry, &tools))
                .map_err(|error| error.to_string())
        }
        "ovm_doctor" => serde_json::to_value(report::doctor(paths, &registry))
            .map_err(|error| error.to_string()),
        _ => Err(format!("unknown tool: {name}")),
    }
}

fn tool_result(value: Value, is_error: bool) -> Value {
    let text = serde_json::to_string_pretty(&value).unwrap_or_else(|_| value.to_string());
    json!({
        "content": [{ "type": "text", "text": text }],
        "isError": is_error,
    })
}

fn success_response(id: Value, result: Value) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "result": result })
}

fn error_response(id: Value, code: i64, message: &str) -> Value {
    json!({
        "jsonrpc": "2.0",
        "id": id,
        "error": { "code": code, "message": message },
    })
}

fn read_frame(input: &mut impl Read) -> io::Result<Option<Vec<u8>>> {
    let mut headers = Vec::new();
    let mut byte = [0_u8; 1];
    loop {
        match input.read(&mut byte) {
            Ok(0) if headers.is_empty() => return Ok(None),
            Ok(0) => {
                return Err(io::Error::new(
                    io::ErrorKind::UnexpectedEof,
                    "eof in headers",
                ));
            }
            Ok(_) => {
                headers.push(byte[0]);
                if headers.ends_with(b"\r\n\r\n") {
                    break;
                }
                if headers.len() > 16 * 1024 {
                    return Err(io::Error::new(
                        io::ErrorKind::InvalidData,
                        "headers too large",
                    ));
                }
            }
            Err(error) => return Err(error),
        }
    }
    let headers = String::from_utf8(headers)
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
    let length = headers
        .lines()
        .find_map(|line| line.split_once(':'))
        .filter(|(name, _)| name.eq_ignore_ascii_case("content-length"))
        .and_then(|(_, value)| value.trim().parse::<usize>().ok())
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "missing content-length"))?;
    let mut body = vec![0_u8; length];
    input.read_exact(&mut body)?;
    Ok(Some(body))
}

fn write_message(output: &mut impl Write, value: &Value) -> io::Result<()> {
    let body = serde_json::to_vec(value)?;
    write!(output, "Content-Length: {}\r\n\r\n", body.len())?;
    output.write_all(&body)?;
    output.flush()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_and_reads_content_length_frame() {
        let mut encoded = Vec::new();
        write_message(&mut encoded, &json!({"jsonrpc":"2.0","id":1,"result":{}})).unwrap();
        let mut input = encoded.as_slice();
        let frame = read_frame(&mut input).unwrap().unwrap();
        let value: Value = serde_json::from_slice(&frame).unwrap();
        assert_eq!(value["id"], 1);
    }
}
