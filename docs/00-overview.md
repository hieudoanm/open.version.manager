# 00 — Overview

## Vision

One fast, open-source binary that manages the versions of every developer tool
on a machine — the "mise/asdf done in Rust" niche, without per-tool plugins
written in bash.

## Problem

Developers today run nvm for Node, pyenv for Python, rustup for Rust, goenv for
Go… Each tool has its own config file, shim mechanism, plugin format and upgrade
path. Version state is scattered, CI reproduction is manual, and every new
runtime means another tool to learn.

## Solution

`ovm` — a single static binary that:

- installs tool versions from a plugin registry (builtin + user TOML plugins)
- pins versions per project (`.ovm.toml` / `.tool-versions`) or globally
  (`~/.ovm/config.toml`)
- resolves the active version at exec time through shims on PATH
- records resolved versions in `ovm.lock` for reproducible installs

## Non-goals (v1)

- No cloud-hosted control plane or managed desktop service
- No cloud sync, accounts or telemetry
- No automatic tool building from arbitrary source beyond plugin-defined
  commands
- No Windows service integration or shell-hook automation beyond explicit PATH
  setup/restore commands; Windows runtime support remains initial/experimental
  even though real-host validation workflows now exist

## Success criteria

- `cargo install`-able in under a minute; sub-10ms shim resolution
- Runtime state under `$OVM_HOME`/`~/.ovm`; project files are written only by
  explicit pin/lock commands
- Resolution semantics covered by unit tests in `ovm-core`
