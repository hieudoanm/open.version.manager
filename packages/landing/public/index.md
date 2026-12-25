# OpenVM

OpenVM is an open-source version manager for developer tools and language
runtimes, written in Rust. It installs, pins and switches versions of Node.js,
Python, Go, Rust and other tools from a single fast CLI.

## Features

- Install and switch versions of Node.js, Python, Go, Rust, Java, Ruby and
  common CLI tools
- Per-project pinning via `.ovm.toml` or `.tool-versions`
- Shim-based PATH resolution — no shell rc edits per switch
- Deterministic `ovm.lock` lockfiles for reproducible installs
- TOML-defined custom plugins for tools outside the core registry
- Content-addressed local cache; instant version switching
- `ovm outdated` / `ovm upgrade` for keeping tools current
- Single static binary for macOS, Linux and Windows

## Privacy

OpenVM is local-first. It has no accounts, analytics, telemetry or cloud
services — versions are downloaded once into `~/.ovm` and resolved locally.

## Documentation

- [OpenVM documentation](https://hieudoanm.github.io/open.version.manager/docs/)
- [Installation](https://hieudoanm.github.io/open.version.manager/docs/getting-started/installation/)
- [Quickstart](https://hieudoanm.github.io/open.version.manager/docs/getting-started/quickstart/)
- [CLI reference](https://hieudoanm.github.io/open.version.manager/docs/guides/cli-reference/)
- [Configuration](https://hieudoanm.github.io/open.version.manager/docs/guides/configuration/)
- [Custom plugins](https://hieudoanm.github.io/open.version.manager/docs/guides/custom-plugins/)

## Build from source

```sh
git clone https://github.com/hieudoanm/open.version.manager
cd open.version.manager
cargo install --path crates/ovm-cli --bin ovm
```

Quick start:

```sh
ovm install node@22
ovm use node@22
```

## How resolution works

1. **Project config** — `.ovm.toml` or `.tool-versions` in the repo pins exact
   versions for every tool the project needs.
2. **User defaults** — `ovm use` sets global defaults in `~/.ovm/config.toml`
   for tools outside any pinned project.
3. **Shim dispatch** — every tool binary on PATH is a shim that asks OpenVM
   which install to run; resolution is cached and instant.

## Frequently asked questions

### What is OpenVM?

OpenVM is an open-source version manager for developer tools and language
runtimes, written in Rust. It installs, pins and switches versions of Node.js,
Python, Go, Rust and other tools from a single fast CLI.

### How is OpenVM different from nvm or asdf?

OpenVM manages many tools in one tool instead of one tool per manager. Versions
are pinned per project in a config file, resolved through shims on PATH, and
recorded in a lockfile so installs are reproducible.

### Does OpenVM modify my shell configuration?

No. OpenVM uses a shim directory on PATH. You add it once to your shell profile,
and OpenVM never rewrites rc files when you switch versions.

### Which tools does OpenVM support?

Core plugins cover Node.js, Python, Go, Rust, Java, Ruby and common CLI
utilities. Custom plugins can be defined in TOML for anything else.

### Is OpenVM free and open source?

Yes. OpenVM is MIT licensed and built from source with Cargo. It has no
accounts, telemetry or cloud services — everything runs locally.
