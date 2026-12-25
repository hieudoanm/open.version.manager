//! OpenVM CLI library — argument handling and command implementations.
//! `main.rs` is a thin clap wrapper over [`run`].

pub mod fetch;
#[cfg(feature = "tui")]
mod tui;

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::{Parser, Subcommand};
use ovm_core::{
    Lockfile, OpenVmPaths, ProjectConfig, Registry, ResolutionSource, UserConfig, resolve,
};

#[derive(Parser)]
#[command(
    name = "ovm",
    version,
    about = "Dev tool and runtime version manager",
    long_about = "OpenVM installs, pins and switches versions of Node.js, Go, Python 3, Rust, Java, Kotlin, Bun, Deno and Ruby. \
                  Its command surface follows nvm where practical, while project pins are stored \
                  in .ovm.toml or .tool-versions and dispatched through shims on PATH."
)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Commands,
}

pub fn shim_invocation(args: &[OsString]) -> Option<Vec<OsString>> {
    let stem = args
        .first()
        .and_then(|arg| Path::new(arg).file_stem())
        .and_then(|stem| stem.to_str())?;
    ovm_core::Registry::builtin().find(stem)?;
    let mut shim_args = vec![
        OsString::from("ovm"),
        OsString::from("shim"),
        OsString::from(stem),
    ];
    shim_args.extend(args.iter().skip(1).cloned());
    Some(shim_args)
}

pub fn run_from_args(args: Vec<OsString>) -> ExitCode {
    let args = shim_invocation(&args).unwrap_or(args);
    let cli = Cli::parse_from(args);
    run(cli)
}

#[derive(Subcommand)]
pub enum Commands {
    /// Create shims and print the PATH setup line
    Setup,
    /// Install versions: `ovm install node@22 python@3.13` or `ovm install node 22`
    #[command(alias = "i")]
    Install {
        /// `tool@version` specs or alternating `tool version` pairs
        #[arg(required = true)]
        specs: Vec<String>,
        /// Resolve and print the install plan without downloading
        #[arg(long)]
        dry_run: bool,
    },
    /// Set a default/project version: `ovm use node 22` or `ovm use node@22`
    Use {
        /// Tool name or `tool@version`
        tool: String,
        /// Version when the tool and version are separate arguments
        version: Option<String>,
        /// Write the pin to `.ovm.toml` in the current project
        #[arg(long)]
        path: bool,
    },
    /// Remove an installed version: `ovm uninstall node 22`
    #[command(alias = "remove")]
    Uninstall {
        /// Tool name or `tool@version`
        tool: String,
        /// Version when the tool and version are separate arguments
        version: Option<String>,
    },
    /// Manage version aliases: `ovm alias node default 22`
    Alias {
        /// Tool name; omit to list all aliases
        tool: Option<String>,
        /// Alias name
        name: Option<String>,
        /// Target version requirement
        version: Option<String>,
    },
    /// Remove a version alias: `ovm unalias node default`
    Unalias {
        /// Tool name
        tool: String,
        /// Alias name
        name: String,
    },
    /// List installed tools and resolved versions
    #[command(alias = "ls")]
    List,
    /// List remote versions for supported runtimes
    #[command(alias = "list-remote")]
    LsRemote {
        /// Tool name; omit to list all supported runtimes
        tool: Option<String>,
    },
    /// Show the resolved version for a tool
    Current { tool: String },
    /// Record resolved versions into ovm.lock
    Lock {
        /// Only lock the given tools
        tools: Vec<String>,
    },
    /// Print the executable path for a tool shim
    Which { tool: String },
    /// List plugins known to the registry
    Plugins,
    /// Diagnose OpenVM paths and shim PATH setup
    Doctor,
    /// Open the interactive terminal UI
    #[cfg(feature = "tui")]
    #[command(alias = "ui")]
    Tui,
    /// Internal: dispatch a shim invocation (`ovm shim <executable> [args...]`)
    #[command(hide = true)]
    Shim {
        tool: String,
        #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
        args: Vec<String>,
    },
    /// Run a tool with an explicit version (`ovm exec node@22 --version`)
    #[command(alias = "run")]
    Exec {
        /// `tool@version` or `tool version`, followed by command arguments
        #[arg(required = true, trailing_var_arg = true, allow_hyphen_values = true)]
        args: Vec<String>,
    },
}

/// Split a `tool@version` spec.
pub fn parse_spec(spec: &str) -> Result<(String, String), String> {
    if let Some((tool, req)) = spec.split_once('@')
        && !tool.is_empty()
        && !req.is_empty()
    {
        return Ok((tool.to_string(), req.to_string()));
    }
    Err(format!("invalid spec `{spec}` — expected tool@version"))
}

fn parse_tool_version(tool: &str, version: Option<&str>) -> Result<(String, String), String> {
    if tool.contains('@') {
        if version.is_some() {
            return Err("pass either tool@version or `<tool> <version>`, not both".into());
        }
        parse_spec(tool)
    } else {
        version
            .map(|version| (tool.to_string(), version.to_string()))
            .ok_or_else(|| format!("missing version for `{tool}`"))
    }
}

fn parse_install_specs(args: &[String]) -> Result<Vec<(String, String)>, String> {
    let mut specs = Vec::new();
    let mut index = 0;
    while index < args.len() {
        let token = &args[index];
        if token.contains('@') {
            specs.push(parse_spec(token)?);
            index += 1;
        } else {
            let version = args.get(index + 1).ok_or_else(|| {
                format!(
                    "missing version for `{token}`; use `{token}@<version>` or `{token} <version>`"
                )
            })?;
            if version.contains('@') {
                return Err(format!("missing version for `{token}`"));
            }
            specs.push((token.clone(), version.clone()));
            index += 2;
        }
    }
    Ok(specs)
}

fn installed_versions(paths: &OpenVmPaths, tool: &str) -> Vec<String> {
    let dir = paths.installs_dir().join(tool);
    let mut versions: Vec<String> = std::fs::read_dir(&dir)
        .map(|entries| {
            entries
                .flatten()
                .filter(|entry| entry.path().is_dir())
                .filter_map(|entry| entry.file_name().into_string().ok())
                .collect()
        })
        .unwrap_or_default();
    versions.sort();
    versions
}

fn registry(paths: &OpenVmPaths) -> Result<Registry, ovm_core::plugin::PluginError> {
    Registry::load_dir(&paths.plugins_dir())
}

fn project_requirement(cwd: &Path, tool: &str) -> Option<String> {
    let project = ProjectConfig::discover(cwd).ok()?;
    let aliases: &[&str] = match tool {
        "node" => &["nodejs", "node.js"],
        "go" => &["golang"],
        "python" => &["python3", "py"],
        _ => &[],
    };
    std::iter::once(tool)
        .chain(aliases.iter().copied())
        .find_map(|name| project.get(name))
        .map(ToOwned::to_owned)
}

fn expand_user_alias(paths: &OpenVmPaths, tool: &str, req: &str) -> String {
    let Ok(user) = UserConfig::load(&paths.config_file()) else {
        return req.to_string();
    };
    let mut resolved = req.to_string();
    for _ in 0..8 {
        let Some(next) = user.get_alias(tool, &resolved) else {
            break;
        };
        if next == resolved {
            break;
        }
        resolved = next.to_string();
    }
    resolved
}

fn canonical_tool(registry: &Registry, tool: &str) -> String {
    registry
        .find(tool)
        .map(|plugin| plugin.name.clone())
        .unwrap_or_else(|| tool.to_string())
}

fn all_shim_executables(registry: &Registry) -> Vec<String> {
    let mut executables = registry
        .names()
        .filter(|name| {
            fetch::Runtime::from_tool(name).is_some_and(|runtime| runtime.supports_install())
        })
        .flat_map(|name| {
            registry
                .get(name)
                .map(|plugin| plugin.executables.clone())
                .unwrap_or_default()
        })
        .collect::<Vec<_>>();
    executables.sort();
    executables.dedup();
    executables
}

pub fn run(cli: Cli) -> ExitCode {
    let paths = OpenVmPaths::discover();
    let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    match cli.command {
        Commands::Setup => cmd_setup(&paths),
        Commands::Install { specs, dry_run } => cmd_install(&paths, &cwd, &specs, dry_run),
        Commands::Use {
            tool,
            version,
            path,
        } => cmd_use(&paths, &cwd, &tool, version.as_deref(), path),
        Commands::Uninstall { tool, version } => {
            cmd_uninstall(&paths, &cwd, &tool, version.as_deref())
        }
        Commands::Alias {
            tool,
            name,
            version,
        } => cmd_alias(&paths, tool.as_deref(), name.as_deref(), version.as_deref()),
        Commands::Unalias { tool, name } => cmd_unalias(&paths, &tool, &name),
        Commands::List => cmd_list(&paths, &cwd),
        Commands::LsRemote { tool } => cmd_ls_remote(tool.as_deref()),
        Commands::Current { tool } => cmd_current(&paths, &cwd, &tool),
        Commands::Lock { tools } => cmd_lock(&paths, &cwd, &tools),
        Commands::Which { tool } => cmd_which(&paths, &cwd, &tool),
        Commands::Plugins => cmd_plugins(&paths),
        Commands::Doctor => cmd_doctor(&paths),
        #[cfg(feature = "tui")]
        Commands::Tui => cmd_tui(&paths, &cwd),
        Commands::Shim { tool, args } => cmd_shim(&paths, &cwd, &tool, &args),
        Commands::Exec { args } => cmd_exec(&paths, &args),
    }
}

fn cmd_setup(paths: &OpenVmPaths) -> ExitCode {
    let registry = match registry(paths) {
        Ok(registry) => registry,
        Err(error) => {
            eprintln!("ovm: failed to load plugins: {error}");
            return ExitCode::FAILURE;
        }
    };
    match fetch::ensure_shims(paths, &all_shim_executables(&registry)) {
        Ok(()) => {
            println!("created shims in {}", paths.shims_dir().display());
            println!("add this to your shell profile:");
            println!("  export PATH=\"{}:$PATH\"", paths.shims_dir().display());
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("ovm: failed to create shims: {error}");
            ExitCode::FAILURE
        }
    }
}

fn cmd_install(paths: &OpenVmPaths, cwd: &Path, specs: &[String], dry_run: bool) -> ExitCode {
    let registry = match registry(paths) {
        Ok(registry) => registry,
        Err(error) => {
            eprintln!("ovm: failed to load plugins: {error}");
            return ExitCode::FAILURE;
        }
    };
    let mut spec_args = specs.to_vec();
    if spec_args.len() == 1 && !spec_args[0].contains('@') {
        let tool = canonical_tool(&registry, &spec_args[0]);
        if let Some(req) = project_requirement(cwd, &tool) {
            spec_args.push(req);
        }
    }
    let specs = match parse_install_specs(&spec_args) {
        Ok(specs) => specs,
        Err(error) => {
            eprintln!("ovm: {error}");
            return ExitCode::FAILURE;
        }
    };
    let mut failed = false;
    for (requested_tool, req) in specs {
        let tool = canonical_tool(&registry, &requested_tool);
        let normalized =
            fetch::Runtime::from_tool(&tool).map_or(req.clone(), |runtime| runtime.normalize(&req));
        let normalized = expand_user_alias(paths, &tool, &normalized);
        let resolved = match fetch::resolve_remote(&tool, &normalized) {
            Ok(version) => version,
            Err(error) => {
                eprintln!("ovm: could not resolve {tool}@{req}: {error}");
                failed = true;
                continue;
            }
        };
        if dry_run {
            println!("{tool}@{req} → {resolved}");
            continue;
        }
        match fetch::install(paths, &tool, &resolved) {
            Ok(dir) => {
                println!("installed {tool}@{resolved} → {}", dir.display());
            }
            Err(error) => {
                eprintln!("ovm: failed to install {tool}@{resolved}: {error}");
                failed = true;
            }
        }
    }
    if !dry_run && let Err(error) = fetch::ensure_shims(paths, &all_shim_executables(&registry)) {
        eprintln!("ovm: failed to refresh shims: {error}");
        failed = true;
    }
    if failed {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}

fn cmd_use(
    paths: &OpenVmPaths,
    cwd: &Path,
    tool_arg: &str,
    version_arg: Option<&str>,
    to_project: bool,
) -> ExitCode {
    let registry = registry(paths).unwrap_or_default();
    let requested_tool = if tool_arg.contains('@') {
        tool_arg.split('@').next().unwrap_or(tool_arg)
    } else {
        tool_arg
    };
    let canonical = canonical_tool(&registry, requested_tool);
    let parsed = parse_tool_version(tool_arg, version_arg).or_else(|error| {
        if version_arg.is_none() && !tool_arg.contains('@') {
            project_requirement(cwd, &canonical)
                .map(|req| (requested_tool.to_string(), req))
                .ok_or(error)
        } else {
            Err(error)
        }
    });
    let (tool, req) = match parsed {
        Ok((tool, req)) => (canonical_tool(&registry, &tool), req),
        Err(error) => {
            eprintln!("ovm: {error}");
            return ExitCode::FAILURE;
        }
    };
    if to_project {
        let target = cwd.join(".ovm.toml");
        let mut doc = if target.is_file() {
            std::fs::read_to_string(&target)
                .ok()
                .and_then(|text| toml::from_str::<toml::Table>(&text).ok())
                .unwrap_or_default()
        } else {
            toml::Table::new()
        };
        doc.entry("tools")
            .or_insert_with(|| toml::Value::Table(toml::Table::new()))
            .as_table_mut()
            .expect("tools is a table")
            .insert(tool.clone(), toml::Value::String(req.clone()));
        match std::fs::write(&target, toml::to_string_pretty(&doc).unwrap_or_default()) {
            Ok(()) => {
                println!("pinned {tool} = \"{req}\" in {}", target.display());
                ExitCode::SUCCESS
            }
            Err(error) => {
                eprintln!("ovm: failed to write {}: {error}", target.display());
                ExitCode::FAILURE
            }
        }
    } else {
        let mut config = UserConfig::load(&paths.config_file()).unwrap_or_default();
        config.set(&tool, &req);
        match config.save(&paths.config_file()) {
            Ok(()) => {
                println!(
                    "set {tool} = \"{req}\" in {}",
                    paths.config_file().display()
                );
                ExitCode::SUCCESS
            }
            Err(error) => {
                eprintln!("ovm: failed to write config: {error}");
                ExitCode::FAILURE
            }
        }
    }
}

fn cmd_uninstall(
    paths: &OpenVmPaths,
    cwd: &Path,
    tool_arg: &str,
    version_arg: Option<&str>,
) -> ExitCode {
    let registry = match registry(paths) {
        Ok(registry) => registry,
        Err(error) => {
            eprintln!("ovm: failed to load plugins: {error}");
            return ExitCode::FAILURE;
        }
    };
    let (tool, req) = match parse_tool_version(tool_arg, version_arg) {
        Ok((tool, req)) => (canonical_tool(&registry, &tool), req),
        Err(error) => {
            eprintln!("ovm: {error}");
            return ExitCode::FAILURE;
        }
    };
    let available = installed_versions(paths, &tool);
    let resolved = if available.iter().any(|version| version == &req) {
        req.clone()
    } else {
        match resolve(paths, &registry, &tool, cwd, &available) {
            Ok(resolution) if resolution.req == req || req.is_empty() => resolution.version,
            _ => available
                .iter()
                .filter(|version| {
                    ovm_core::Version::parse(version).is_ok_and(|version| version.satisfies(&req))
                })
                .max_by(
                    |a, b| match (ovm_core::Version::parse(a), ovm_core::Version::parse(b)) {
                        (Ok(a), Ok(b)) => a.cmp(&b),
                        _ => a.cmp(b),
                    },
                )
                .cloned()
                .unwrap_or_else(|| req.clone()),
        }
    };
    if !paths.install_dir(&tool, &resolved).is_dir() {
        eprintln!("ovm: {tool}@{resolved} is not installed");
        return ExitCode::FAILURE;
    }
    match fetch::uninstall(paths, &tool, &resolved) {
        Ok(()) => {
            println!("uninstalled {tool}@{resolved}");
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("ovm: failed to uninstall {tool}@{resolved}: {error}");
            ExitCode::FAILURE
        }
    }
}

fn cmd_alias(
    paths: &OpenVmPaths,
    tool: Option<&str>,
    name: Option<&str>,
    version: Option<&str>,
) -> ExitCode {
    let registry = registry(paths).unwrap_or_default();
    let mut config = UserConfig::load(&paths.config_file()).unwrap_or_default();
    match (tool, name, version) {
        (Some(tool), Some(name), Some(version)) => {
            let tool = canonical_tool(&registry, tool);
            config.set_alias(&tool, name, version);
            match config.save(&paths.config_file()) {
                Ok(()) => {
                    println!("aliased {tool}/{name} → {version}");
                    ExitCode::SUCCESS
                }
                Err(error) => {
                    eprintln!("ovm: failed to write config: {error}");
                    ExitCode::FAILURE
                }
            }
        }
        (Some(tool), None, None) => {
            let tool = canonical_tool(&registry, tool);
            for (name, version) in config.aliases_for(&tool) {
                println!("{tool}/{name} → {version}");
            }
            ExitCode::SUCCESS
        }
        (None, None, None) => {
            for tool in config.aliases.keys() {
                for (name, version) in config.aliases_for(tool) {
                    println!("{tool}/{name} → {version}");
                }
            }
            ExitCode::SUCCESS
        }
        _ => {
            eprintln!("ovm: usage: ovm alias [tool] [name] [version]");
            ExitCode::FAILURE
        }
    }
}

fn cmd_unalias(paths: &OpenVmPaths, tool: &str, name: &str) -> ExitCode {
    let registry = registry(paths).unwrap_or_default();
    let tool = canonical_tool(&registry, tool);
    let mut config = UserConfig::load(&paths.config_file()).unwrap_or_default();
    if !config.remove_alias(&tool, name) {
        eprintln!("ovm: alias {tool}/{name} does not exist");
        return ExitCode::FAILURE;
    }
    match config.save(&paths.config_file()) {
        Ok(()) => {
            println!("removed alias {tool}/{name}");
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("ovm: failed to write config: {error}");
            ExitCode::FAILURE
        }
    }
}

fn cmd_list(paths: &OpenVmPaths, cwd: &Path) -> ExitCode {
    let registry = registry(paths).unwrap_or_default();
    let project = ProjectConfig::discover(cwd).unwrap_or_default();
    let user = UserConfig::load(&paths.config_file()).unwrap_or_default();
    println!(
        "{:<10} {:<14} {:<24} source",
        "tool", "resolved", "installed"
    );
    let mut tools: Vec<String> = registry.names().map(str::to_string).collect();
    for pin in &project.pins {
        if !tools.contains(&pin.tool) {
            tools.push(pin.tool.clone());
        }
    }
    for tool in user.tools.keys() {
        if !tools.contains(tool) {
            tools.push(tool.clone());
        }
    }
    tools.sort();
    tools.dedup();
    for tool in tools {
        let available = installed_versions(paths, &tool);
        let resolution = resolve(paths, &registry, &tool, cwd, &available);
        let (resolved, source) = match resolution {
            Ok(resolution) => (
                resolution.version,
                source_name(&resolution.source).to_string(),
            ),
            Err(_) => ("—".to_string(), "unpinned".to_string()),
        };
        println!(
            "{:<10} {:<14} {:<24} {}",
            tool,
            resolved,
            if available.is_empty() {
                "none".into()
            } else {
                available.join(",")
            },
            source
        );
    }
    ExitCode::SUCCESS
}

fn cmd_ls_remote(tool: Option<&str>) -> ExitCode {
    let tools = tool.map_or_else(
        || {
            vec![
                "node", "go", "python", "rust", "java", "kotlin", "bun", "deno", "ruby",
            ]
        },
        |tool| vec![tool],
    );
    let mut failed = false;
    for tool in &tools {
        match fetch::remote_versions(tool) {
            Ok(versions) => {
                if tools.len() > 1 {
                    println!("{tool}:");
                }
                for version in versions.iter().take(50) {
                    println!("{version}");
                }
                if versions.len() > 50 {
                    println!("… {} more", versions.len() - 50);
                }
            }
            Err(error) => {
                eprintln!("ovm: failed to list remote {tool} versions: {error}");
                failed = true;
            }
        }
    }
    if failed {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}

fn cmd_current(paths: &OpenVmPaths, cwd: &Path, tool: &str) -> ExitCode {
    let registry = match registry(paths) {
        Ok(registry) => registry,
        Err(error) => {
            eprintln!("ovm: failed to load plugins: {error}");
            return ExitCode::FAILURE;
        }
    };
    let tool = canonical_tool(&registry, tool);
    let available = installed_versions(paths, &tool);
    match resolve(paths, &registry, &tool, cwd, &available) {
        Ok(resolution) => {
            println!("{}", resolution.version);
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("ovm: {error}");
            ExitCode::FAILURE
        }
    }
}

fn cmd_lock(paths: &OpenVmPaths, cwd: &Path, tools: &[String]) -> ExitCode {
    let registry = match registry(paths) {
        Ok(registry) => registry,
        Err(error) => {
            eprintln!("ovm: failed to load plugins: {error}");
            return ExitCode::FAILURE;
        }
    };
    let project = ProjectConfig::discover(cwd).unwrap_or_default();
    let wanted: Vec<String> = if tools.is_empty() {
        project.pins.iter().map(|pin| pin.tool.clone()).collect()
    } else {
        tools
            .iter()
            .map(|tool| canonical_tool(&registry, tool))
            .collect()
    };
    let lock_path = paths.lock_file(cwd);
    let mut lock = Lockfile::load(&lock_path).unwrap_or_default();
    for tool in &wanted {
        let available = installed_versions(paths, tool);
        match resolve(paths, &registry, tool, cwd, &available) {
            Ok(resolution) => {
                lock.lock(&resolution.tool, &resolution.version, None);
                println!("locked {} = {}", resolution.tool, resolution.version);
            }
            Err(error) => {
                eprintln!("ovm: {error}");
                return ExitCode::FAILURE;
            }
        }
    }
    match lock.save(&lock_path) {
        Ok(()) => {
            println!("wrote {}", lock_path.display());
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("ovm: failed to write lockfile: {error}");
            ExitCode::FAILURE
        }
    }
}

fn cmd_which(paths: &OpenVmPaths, cwd: &Path, executable: &str) -> ExitCode {
    match resolve_executable(paths, cwd, executable) {
        Ok((_, _, path)) => {
            println!("{}", path.display());
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("ovm: {error}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(feature = "tui")]
fn cmd_tui(paths: &OpenVmPaths, cwd: &Path) -> ExitCode {
    use std::io::IsTerminal;

    if !std::io::stdout().is_terminal() {
        eprintln!("ovm: tui requires an interactive terminal");
        return ExitCode::FAILURE;
    }
    match tui::run(paths, cwd) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("ovm: tui failed: {error}");
            ExitCode::FAILURE
        }
    }
}

fn cmd_plugins(paths: &OpenVmPaths) -> ExitCode {
    let registry = match registry(paths) {
        Ok(registry) => registry,
        Err(error) => {
            eprintln!("ovm: failed to load plugins: {error}");
            return ExitCode::FAILURE;
        }
    };
    for name in registry.names() {
        let plugin = registry.get(name).expect("name from registry");
        println!("{:<10} {:<40}", plugin.name, plugin.executables.join(", "));
    }
    ExitCode::SUCCESS
}

fn cmd_doctor(paths: &OpenVmPaths) -> ExitCode {
    println!("root:      {}", paths.root.display());
    println!("config:    {}", paths.config_file().display());
    println!("shims:     {}", paths.shims_dir().display());
    println!("installs:  {}", paths.installs_dir().display());
    println!("cache:     {}", paths.cache_dir().display());
    println!("plugins:   {}", paths.plugins_dir().display());
    let registry = registry(paths).unwrap_or_default();
    println!("plugins loaded: {}", registry.names().count());
    let shims_on_path = std::env::var_os("PATH")
        .is_some_and(|path| std::env::split_paths(&path).any(|entry| entry == paths.shims_dir()));
    if shims_on_path {
        println!("shims on PATH: yes");
    } else {
        println!("shims on PATH: no");
        println!(
            "hint:        export PATH=\"{}:$PATH\"",
            paths.shims_dir().display()
        );
    }
    ExitCode::SUCCESS
}

fn cmd_shim(paths: &OpenVmPaths, cwd: &Path, executable: &str, args: &[String]) -> ExitCode {
    match resolve_executable(paths, cwd, executable) {
        Ok((tool, version, _)) => {
            match fetch::run_executable(paths, &tool, &version, executable, args) {
                Ok(status) => exit_status(status),
                Err(error) => {
                    eprintln!("ovm: failed to exec {executable}: {error}");
                    ExitCode::FAILURE
                }
            }
        }
        Err(error) => {
            eprintln!("ovm: {error}");
            ExitCode::FAILURE
        }
    }
}

fn cmd_exec(paths: &OpenVmPaths, exec_args: &[String]) -> ExitCode {
    let registry = match registry(paths) {
        Ok(registry) => registry,
        Err(error) => {
            eprintln!("ovm: failed to load plugins: {error}");
            return ExitCode::FAILURE;
        }
    };
    let parsed = (|| {
        let first = exec_args.first()?;
        if first.contains('@') {
            let (tool, req) = parse_spec(first).ok()?;
            Some((tool, req, exec_args.get(1..).unwrap_or(&[]).to_vec()))
        } else {
            let req = exec_args.get(1)?.clone();
            Some((
                first.clone(),
                req,
                exec_args.get(2..).unwrap_or(&[]).to_vec(),
            ))
        }
    })();
    let Some((requested_tool, req, mut args)) = parsed else {
        eprintln!("ovm: usage: ovm exec <tool@version|tool version> [args…]");
        return ExitCode::FAILURE;
    };
    if args.first().is_some_and(|arg| arg == "--") {
        args.remove(0);
    }
    let executable = requested_tool.clone();
    let tool = canonical_tool(&registry, &requested_tool);
    let req = expand_user_alias(paths, &tool, &req);
    let available = installed_versions(paths, &tool);
    let version = select_installed(&req, &available);
    match fetch::run_executable(paths, &tool, &version, &executable, &args) {
        Ok(status) => exit_status(status),
        Err(error) => {
            eprintln!("ovm: {tool}@{version} is not installed or cannot run: {error}");
            ExitCode::FAILURE
        }
    }
}

fn resolve_executable(
    paths: &OpenVmPaths,
    cwd: &Path,
    executable: &str,
) -> Result<(String, String, PathBuf), String> {
    let registry = registry(paths).map_err(|error| format!("failed to load plugins: {error}"))?;
    let plugin = registry
        .find(executable)
        .ok_or_else(|| format!("no plugin provides `{executable}`"))?;
    let tool = plugin.name.clone();
    let available = installed_versions(paths, &tool);
    let resolution =
        resolve(paths, &registry, &tool, cwd, &available).map_err(|error| error.to_string())?;
    let path =
        fetch::executable_path(paths, &tool, &resolution.version, executable).map_err(|error| {
            format!(
                "{}@{} is not installed — run `ovm install {} {}` ({error})",
                tool, resolution.version, tool, resolution.version
            )
        })?;
    Ok((tool, resolution.version, path))
}

fn select_installed(req: &str, available: &[String]) -> String {
    if available.iter().any(|version| version == req) {
        return req.to_string();
    }
    available
        .iter()
        .filter(|version| {
            ovm_core::Version::parse(version).is_ok_and(|version| version.satisfies(req))
        })
        .max_by(
            |a, b| match (ovm_core::Version::parse(a), ovm_core::Version::parse(b)) {
                (Ok(a), Ok(b)) => a.cmp(&b),
                _ => a.cmp(b),
            },
        )
        .cloned()
        .unwrap_or_else(|| req.to_string())
}

fn source_name(source: &ResolutionSource) -> &'static str {
    match source {
        ResolutionSource::Project => "project",
        ResolutionSource::User => "user",
        ResolutionSource::Explicit => "explicit",
    }
}

fn exit_status(status: std::process::ExitStatus) -> ExitCode {
    status.code().map_or(ExitCode::FAILURE, |code| {
        ExitCode::from(u8::try_from(code).unwrap_or(1))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shim_invocation_rewrites_tool_even_without_args() {
        let args = vec![OsString::from("/tmp/node")];
        assert_eq!(
            shim_invocation(&args),
            Some(vec![
                OsString::from("ovm"),
                OsString::from("shim"),
                OsString::from("node"),
            ])
        );
    }

    #[test]
    fn shim_invocation_preserves_tool_arguments_and_unknown_binaries() {
        let node_install = vec![OsString::from("node"), OsString::from("install")];
        assert_eq!(
            shim_invocation(&node_install),
            Some(vec![
                OsString::from("ovm"),
                OsString::from("shim"),
                OsString::from("node"),
                OsString::from("install"),
            ])
        );
        let ovm = vec![OsString::from("ovm"), OsString::from("--version")];
        assert_eq!(shim_invocation(&ovm), None);
    }

    #[test]
    fn parses_at_spec() {
        assert_eq!(
            parse_spec("node@22").unwrap(),
            ("node".to_string(), "22".to_string())
        );
        assert!(parse_spec("node").is_err());
    }

    #[test]
    fn parses_mixed_install_specs() {
        let args = vec![
            "node@22".to_string(),
            "python".to_string(),
            "3.13".to_string(),
        ];
        assert_eq!(
            parse_install_specs(&args).unwrap(),
            vec![
                ("node".to_string(), "22".to_string()),
                ("python".to_string(), "3.13".to_string())
            ]
        );
    }

    #[test]
    fn project_requirement_reads_runtime_files() {
        let dir = std::env::temp_dir().join(format!("ovm-cli-pin-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join(".nvmrc"), "22\n").unwrap();
        assert_eq!(project_requirement(&dir, "node"), Some("22".into()));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
