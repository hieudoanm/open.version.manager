//! OpenVM CLI library — argument handling and command implementations.
//! `main.rs` is a thin clap wrapper over [`run`].

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::{Parser, Subcommand};
use ovm_core::{
    Lockfile, OpenVmPaths, PluginKind, ProjectConfig, Registry, ResolutionSource, UserConfig,
    resolve,
};

#[derive(Parser)]
#[command(
    name = "ovm",
    version,
    about = "Dev tool and runtime version manager",
    long_about = "OpenVM installs, pins and switches versions of developer tools and \
                  language runtimes. Versions are declared per project in .ovm.toml \
                  or .tool-versions and resolved through shims on PATH."
)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Commands,
}

#[derive(Subcommand)]
pub enum Commands {
    /// Install a tool version: `ovm install node@22 python@3.13`
    Install {
        /// tool@version pairs
        #[arg(required = true)]
        specs: Vec<String>,
        /// Resolve and record without downloading
        #[arg(long)]
        dry_run: bool,
    },
    /// Set the active version: `ovm use node@22` (global) or
    /// `ovm use --path node@22` (project pin)
    Use {
        /// tool@version pair
        spec: String,
        /// Write to the project config instead of the user config
        #[arg(long)]
        path: bool,
    },
    /// List installed tools and the resolved version for this directory
    List,
    /// Show the resolved version and its source for a tool
    Current { tool: String },
    /// Record resolved versions into ovm.lock
    Lock {
        /// Only lock the given tools
        tools: Vec<String>,
    },
    /// Print the shim dispatch path for a tool
    Which { tool: String },
    /// List plugins known to the registry
    Plugins,
    /// Print OpenVM paths for debugging
    Doctor,
    /// Internal: dispatch a shim invocation (`ovm shim <tool> [args...]`)
    #[command(hide = true)]
    Shim {
        tool: String,
        #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
        args: Vec<String>,
    },
    /// Internal: run a tool with an explicit version
    /// (`ovm exec node@22 --version`)
    #[command(hide = true)]
    Exec {
        spec: String,
        #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
        args: Vec<String>,
    },
}

/// Split `tool@version` or `tool version` specs.
pub fn parse_spec(spec: &str) -> Result<(String, String), String> {
    if let Some((tool, req)) = spec.split_once('@') {
        if tool.is_empty() || req.is_empty() {
            return Err(format!("invalid spec `{spec}` — expected tool@version"));
        }
        return Ok((tool.to_string(), req.to_string()));
    }
    let mut parts = spec.split_whitespace();
    match (parts.next(), parts.next()) {
        (Some(tool), Some(req)) if !parts.next().is_some() => {
            Ok((tool.to_string(), req.to_string()))
        }
        _ => Err(format!("invalid spec `{spec}` — expected tool@version")),
    }
}

fn installed_versions(paths: &OpenVmPaths, tool: &str) -> Vec<String> {
    let dir = paths.installs_dir().join(tool);
    let mut versions: Vec<String> = std::fs::read_dir(&dir)
        .map(|rd| {
            rd.flatten()
                .filter(|e| e.path().is_dir())
                .filter_map(|e| e.file_name().into_string().ok())
                .collect()
        })
        .unwrap_or_default();
    versions.sort();
    versions
}

fn registry(paths: &OpenVmPaths) -> Result<Registry, ovm_core::plugin::PluginError> {
    Registry::load_dir(&paths.plugins_dir())
}

pub fn run(cli: Cli) -> ExitCode {
    let paths = OpenVmPaths::discover();
    let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    match cli.command {
        Commands::Install { specs, dry_run } => cmd_install(&paths, &cwd, &specs, dry_run),
        Commands::Use { spec, path } => cmd_use(&paths, &cwd, &spec, path),
        Commands::List => cmd_list(&paths, &cwd),
        Commands::Current { tool } => cmd_current(&paths, &cwd, &tool),
        Commands::Lock { tools } => cmd_lock(&paths, &cwd, &tools),
        Commands::Which { tool } => cmd_which(&paths, &cwd, &tool),
        Commands::Plugins => cmd_plugins(&paths),
        Commands::Doctor => cmd_doctor(&paths),
        Commands::Shim { tool, args } => cmd_shim(&paths, &cwd, &tool, &args),
        Commands::Exec { spec, args } => cmd_exec(&paths, &cwd, &spec, &args),
    }
}

fn cmd_install(paths: &OpenVmPaths, _cwd: &Path, specs: &[String], dry_run: bool) -> ExitCode {
    let registry = match registry(paths) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("ovm: failed to load plugins: {e}");
            return ExitCode::FAILURE;
        }
    };
    let mut failed = false;
    for spec in specs {
        let (tool, req) = match parse_spec(spec) {
            Ok(v) => v,
            Err(e) => {
                eprintln!("ovm: {e}");
                failed = true;
                continue;
            }
        };
        let plugin = registry.find(&tool);
        let kind_desc = match plugin.map(|p| &p.kind) {
            Some(PluginKind::Source { command }) => format!("source: {}", command.join(" ")),
            Some(PluginKind::System) => "system package".to_string(),
            Some(PluginKind::Download { url_template }) => {
                format!("download: {}", url_template.replace("{version}", &req))
            }
            None => "no plugin — manual install required".to_string(),
        };
        if dry_run {
            println!("{tool}@{req} → {kind_desc}");
            continue;
        }
        let dir = paths.install_dir(&tool, &req);
        match std::fs::create_dir_all(&dir) {
            Ok(()) => {
                // Scaffold stage: record the install layout; plugin fetchers
                // populate `bin/` in a follow-up.
                println!("installed {tool}@{req} → {}", dir.display());
                println!("  ({kind_desc})");
            }
            Err(e) => {
                eprintln!("ovm: failed to create {}: {e}", dir.display());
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

fn cmd_use(paths: &OpenVmPaths, cwd: &Path, spec: &str, to_project: bool) -> ExitCode {
    let (tool, req) = match parse_spec(spec) {
        Ok(v) => v,
        Err(e) => {
            eprintln!("ovm: {e}");
            return ExitCode::FAILURE;
        }
    };
    if to_project {
        let target = cwd.join(".ovm.toml");
        let mut doc = if target.is_file() {
            std::fs::read_to_string(&target)
                .ok()
                .and_then(|t| toml::from_str::<toml::Table>(&t).ok())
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
            Err(e) => {
                eprintln!("ovm: failed to write {}: {e}", target.display());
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
            Err(e) => {
                eprintln!("ovm: failed to write config: {e}");
                ExitCode::FAILURE
            }
        }
    }
}

fn cmd_list(paths: &OpenVmPaths, cwd: &Path) -> ExitCode {
    let registry = registry(paths).unwrap_or_default();
    let project = ProjectConfig::discover(cwd).unwrap_or_default();
    let user = UserConfig::load(&paths.config_file()).unwrap_or_default();
    println!(
        "{:<10} {:<14} {:<10} source",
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
        let res = resolve(paths, &registry, &tool, cwd, &available);
        let (resolved, source) = match res {
            Ok(r) => {
                let src = match r.source {
                    ResolutionSource::Project => "project",
                    ResolutionSource::User => "user",
                    ResolutionSource::Explicit => "explicit",
                };
                (r.version, src.to_string())
            }
            Err(_) => ("—".to_string(), "unpinned".to_string()),
        };
        println!(
            "{:<10} {:<14} {:<10} {}",
            tool,
            resolved,
            if available.is_empty() {
                "none".to_string()
            } else {
                available.join(",")
            },
            source
        );
    }
    ExitCode::SUCCESS
}

fn cmd_current(paths: &OpenVmPaths, cwd: &Path, tool: &str) -> ExitCode {
    let registry = match registry(paths) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("ovm: failed to load plugins: {e}");
            return ExitCode::FAILURE;
        }
    };
    let available = installed_versions(paths, tool);
    match resolve(paths, &registry, tool, cwd, &available) {
        Ok(r) => {
            let src = match r.source {
                ResolutionSource::Project => "project",
                ResolutionSource::User => "user",
                ResolutionSource::Explicit => "explicit",
            };
            println!("{}", r.version);
            eprintln!("# {tool} {} → {} ({src})", r.req, r.version);
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("ovm: {e}");
            ExitCode::FAILURE
        }
    }
}

fn cmd_lock(paths: &OpenVmPaths, cwd: &Path, tools: &[String]) -> ExitCode {
    let registry = match registry(paths) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("ovm: failed to load plugins: {e}");
            return ExitCode::FAILURE;
        }
    };
    let project = ProjectConfig::discover(cwd).unwrap_or_default();
    let wanted: Vec<String> = if tools.is_empty() {
        project.pins.iter().map(|p| p.tool.clone()).collect()
    } else {
        tools.to_vec()
    };
    let lock_path = paths.lock_file(cwd);
    let mut lock = Lockfile::load(&lock_path).unwrap_or_default();
    for tool in &wanted {
        let available = installed_versions(paths, tool);
        match resolve(paths, &registry, tool, cwd, &available) {
            Ok(r) => {
                lock.lock(&r.tool, &r.version, None);
                println!("locked {} = {}", r.tool, r.version);
            }
            Err(e) => {
                eprintln!("ovm: {e}");
                return ExitCode::FAILURE;
            }
        }
    }
    match lock.save(&lock_path) {
        Ok(()) => {
            println!("wrote {}", lock_path.display());
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("ovm: failed to write lockfile: {e}");
            ExitCode::FAILURE
        }
    }
}

fn cmd_which(paths: &OpenVmPaths, cwd: &Path, tool: &str) -> ExitCode {
    let registry = match registry(paths) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("ovm: failed to load plugins: {e}");
            return ExitCode::FAILURE;
        }
    };
    let available = installed_versions(paths, tool);
    match resolve(paths, &registry, tool, cwd, &available) {
        Ok(r) => {
            let bin = paths.bin_dir(&r.tool, &r.version).join(if cfg!(windows) {
                format!("{tool}.exe")
            } else {
                tool.to_string()
            });
            if bin.exists() {
                println!("{}", bin.display());
                ExitCode::SUCCESS
            } else {
                eprintln!(
                    "ovm: {} resolved to {} but {} is not installed",
                    tool,
                    r.version,
                    bin.display()
                );
                ExitCode::FAILURE
            }
        }
        Err(e) => {
            eprintln!("ovm: {e}");
            ExitCode::FAILURE
        }
    }
}

fn cmd_plugins(paths: &OpenVmPaths) -> ExitCode {
    let registry = match registry(paths) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("ovm: failed to load plugins: {e}");
            return ExitCode::FAILURE;
        }
    };
    for name in registry.names() {
        let p = registry.get(name).expect("name from registry");
        println!("{:<10} {:<40}", p.name, p.executables.join(", "));
    }
    ExitCode::SUCCESS
}

fn cmd_doctor(paths: &OpenVmPaths) -> ExitCode {
    println!("root:      {}", paths.root.display());
    println!("config:    {}", paths.config_file().display());
    println!("shims:     {}", paths.shims_dir().display());
    println!("installs:  {}", paths.installs_dir().display());
    println!("plugins:   {}", paths.plugins_dir().display());
    let registry = registry(paths).unwrap_or_default();
    println!("plugins loaded: {}", registry.names().count());
    ExitCode::SUCCESS
}

fn cmd_shim(paths: &OpenVmPaths, cwd: &Path, tool: &str, args: &[String]) -> ExitCode {
    let registry = match registry(paths) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("ovm: failed to load plugins: {e}");
            return ExitCode::FAILURE;
        }
    };
    let available = installed_versions(paths, tool);
    match resolve(paths, &registry, tool, cwd, &available) {
        Ok(r) => {
            let exe_name = if cfg!(windows) {
                format!("{tool}.exe")
            } else {
                tool.to_string()
            };
            let bin = paths.bin_dir(&r.tool, &r.version).join(&exe_name);
            if !bin.exists() {
                eprintln!(
                    "ovm: {}@{} is not installed — run `ovm install {}@{}`",
                    r.tool, r.version, r.tool, r.version
                );
                return ExitCode::FAILURE;
            }
            let status = std::process::Command::new(&bin).args(args).status();
            match status {
                Ok(s) => s.code().map_or(ExitCode::FAILURE, |c| {
                    ExitCode::from(u8::try_from(c).unwrap_or(1))
                }),
                Err(e) => {
                    eprintln!("ovm: failed to exec {}: {e}", bin.display());
                    ExitCode::FAILURE
                }
            }
        }
        Err(e) => {
            eprintln!("ovm: {e}");
            ExitCode::FAILURE
        }
    }
}

fn cmd_exec(paths: &OpenVmPaths, _cwd: &Path, spec: &str, args: &[String]) -> ExitCode {
    let (tool, req) = match parse_spec(spec) {
        Ok(v) => v,
        Err(e) => {
            eprintln!("ovm: {e}");
            return ExitCode::FAILURE;
        }
    };
    let bin = paths.bin_dir(&tool, &req).join(if cfg!(windows) {
        format!("{tool}.exe")
    } else {
        tool.clone()
    });
    if !bin.exists() {
        eprintln!("ovm: {tool}@{req} is not installed");
        return ExitCode::FAILURE;
    }
    match std::process::Command::new(&bin).args(args).status() {
        Ok(s) => s.code().map_or(ExitCode::FAILURE, |c| {
            ExitCode::from(u8::try_from(c).unwrap_or(1))
        }),
        Err(e) => {
            eprintln!("ovm: failed to exec {}: {e}", bin.display());
            ExitCode::FAILURE
        }
    }
}
