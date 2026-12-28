//! OpenVM CLI library — argument handling and command implementations.
//! `main.rs` is a thin clap wrapper over [`run`].

pub mod cache;
pub mod fetch;
pub mod mcp;
pub mod migrate;
pub mod report;
#[cfg(feature = "tui")]
mod tui;
pub mod verify;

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
    /// Emit machine-readable JSON where supported
    #[arg(long, global = true)]
    pub json: bool,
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

#[derive(Subcommand)]
pub enum ComponentCommands {
    /// List components available to a Rust toolchain
    List {
        /// Rust toolchain; omit to use the resolved toolchain
        toolchain: Option<String>,
    },
    /// Add components to a Rust toolchain
    Add {
        /// Components such as rustfmt, clippy, rust-src or rust-analyzer
        #[arg(required_unless_present = "targets")]
        components: Vec<String>,
        /// Rust toolchain; omit to use the resolved toolchain
        #[arg(long)]
        toolchain: Option<String>,
        /// Compilation targets such as aarch64-unknown-linux-gnu or wasm32-wasip2
        #[arg(long = "target", value_name = "TRIPLE")]
        targets: Vec<String>,
    },
    /// Remove components from a Rust toolchain
    Remove {
        /// Components to remove
        #[arg(required_unless_present = "targets")]
        components: Vec<String>,
        /// Rust toolchain; omit to use the resolved toolchain
        #[arg(long)]
        toolchain: Option<String>,
        /// Compilation targets to remove
        #[arg(long = "target", value_name = "TRIPLE")]
        targets: Vec<String>,
    },
}

#[derive(Subcommand)]
pub enum CacheCommands {
    /// List cached artifacts and metadata
    List,
    /// Verify cached artifacts against install provenance checksums
    Verify,
    /// Remove runtime archives and refreshable metadata (preserves the Corepack cache)
    Clean {
        /// Actually delete files (otherwise only print the plan)
        #[arg(long)]
        yes: bool,
        /// Print the plan without deleting anything
        #[arg(long)]
        dry_run: bool,
    },
    /// Remove runtime archives not referenced by installed provenance
    Prune {
        /// Actually delete files (otherwise only print the plan)
        #[arg(long)]
        yes: bool,
        /// Print the plan without deleting anything
        #[arg(long)]
        dry_run: bool,
    },
}

pub fn run_from_args(args: Vec<OsString>) -> ExitCode {
    let args = shim_invocation(&args).unwrap_or(args);
    let cli = Cli::parse_from(args);
    run(cli)
}

#[derive(Subcommand)]
pub enum Commands {
    /// Create shims and print or manage PATH setup
    Setup {
        /// Windows only: back up and prepend the shims directory to the user PATH
        #[arg(long, conflicts_with = "restore_path")]
        apply_path: bool,
        /// Windows only: restore the user PATH saved by --apply-path
        #[arg(long)]
        restore_path: bool,
    },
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
    /// Remove installed versions: `ovm uninstall node 22` or several specs at once
    #[command(alias = "remove")]
    Uninstall {
        /// `tool@version` specs or alternating `tool version` pairs
        #[arg(required = true)]
        specs: Vec<String>,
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
    /// Compare installed versions with the latest compatible remote versions
    Outdated {
        /// Tools to check; omit to check pinned and installed tools
        tools: Vec<String>,
    },
    /// Install the newest version compatible with each tool's requirement
    Upgrade {
        /// Tools to upgrade (`node`, `node@22` or `node 22`); omit with --all for all pinned/installed tools
        tools: Vec<String>,
        /// Upgrade every pinned or installed tool
        #[arg(long)]
        all: bool,
        /// Resolve and print the upgrade plan without downloading
        #[arg(long)]
        dry_run: bool,
    },
    /// Inspect, verify, clean and prune the download cache
    Cache {
        #[command(subcommand)]
        action: CacheCommands,
    },
    /// Remove installed versions not referenced by the current project or user config
    Prune {
        /// Actually delete the unreferenced versions (otherwise only print the plan)
        #[arg(long)]
        yes: bool,
        /// Print the plan without deleting anything
        #[arg(long)]
        dry_run: bool,
    },
    /// Verify installations, provenance, checksums and shims
    Verify {
        /// `tool@version` specs to verify; omit with --all for every install
        specs: Vec<String>,
        /// Verify every installed version
        #[arg(long)]
        all: bool,
    },
    /// Recreate shims, clean interrupted installs and remove corrupt cache files
    Repair,
    /// Report how to migrate from another version manager (read-only)
    Migrate {
        /// Manager to inspect: nvm, pyenv, asdf or mise; omit to inspect all
        manager: Option<String>,
    },
    /// Install exact versions recorded in ovm.lock
    Sync {
        /// Print the lockfile installation plan without downloading
        #[arg(long)]
        dry_run: bool,
    },
    /// Manage Rust toolchain components such as rustfmt and clippy
    Component {
        #[command(subcommand)]
        action: ComponentCommands,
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
    /// Benchmark shim resolution latency
    Bench {
        /// Executable or tool to resolve
        #[arg(default_value = "node")]
        tool: String,
        /// Number of resolution iterations
        #[arg(long, default_value_t = 200)]
        iterations: usize,
    },
    /// Start a minimal Model Context Protocol server on stdio
    Mcp,
    /// Download and install the newest verified ovm release binary
    SelfUpdate {
        /// Install a specific release tag instead of the latest release
        #[arg(long)]
        tag: Option<String>,
    },
    /// Open the interactive terminal UI
    #[cfg(feature = "tui")]
    #[command(alias = "ui")]
    Tui,
    /// Internal: dispatch a shim invocation (`ovm shim <executable> [args...]`)
    #[command(hide = true, disable_help_flag = true, disable_version_flag = true)]
    Shim {
        tool: String,
        #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
        args: Vec<String>,
    },
    /// Open a subshell with explicit tool versions first on PATH
    Shell {
        /// `tool@version` specs or alternating `tool version` pairs
        #[arg(required = true)]
        specs: Vec<String>,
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
    report::installed_versions(paths, tool)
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
    report::canonical_tool(registry, tool)
}

pub(crate) fn all_shim_executables(registry: &Registry) -> Vec<String> {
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

/// Shimmed executables restricted to tools with at least one ovm-installed
/// version. Shims win PATH over system toolchains, so creating them for tools
/// ovm does not manage would shadow the user's system rustup, python3 and
/// similar with hard failures instead of the system fallback.
pub fn installed_shim_executables(paths: &OpenVmPaths, registry: &Registry) -> Vec<String> {
    let mut executables = registry
        .names()
        .filter(|name| {
            fetch::Runtime::from_tool(name).is_some_and(|runtime| runtime.supports_install())
        })
        .filter(|name| !installed_versions(paths, name).is_empty())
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
    let json = cli.json;
    // Terminal progress: the TUI and desktop register their own handlers, but
    // plain command invocations otherwise see nothing during long downloads
    // or extractions. Stderr keeps stdout clean for scripting and `--json`.
    let terminal_progress = {
        #[cfg(feature = "tui")]
        {
            !matches!(cli.command, Commands::Tui)
        }
        #[cfg(not(feature = "tui"))]
        {
            true
        }
    };
    if terminal_progress {
        fetch::set_progress_handler(Some(Box::new(|message| {
            eprintln!("ovm: {message}");
        })));
    }
    match cli.command {
        Commands::Setup {
            apply_path,
            restore_path,
        } => cmd_setup(&paths, apply_path, restore_path),
        Commands::Install { specs, dry_run } => cmd_install(&paths, &cwd, &specs, dry_run),
        Commands::Use {
            tool,
            version,
            path,
        } => cmd_use(&paths, &cwd, &tool, version.as_deref(), path),
        Commands::Uninstall { specs } => cmd_uninstall(&paths, &cwd, &specs),
        Commands::Alias {
            tool,
            name,
            version,
        } => cmd_alias(&paths, tool.as_deref(), name.as_deref(), version.as_deref()),
        Commands::Unalias { tool, name } => cmd_unalias(&paths, &tool, &name),
        Commands::List => cmd_list(&paths, &cwd, json),
        Commands::LsRemote { tool } => cmd_ls_remote(tool.as_deref(), json),
        Commands::Outdated { tools } => cmd_outdated(&paths, &cwd, &tools, json),
        Commands::Upgrade {
            tools,
            all,
            dry_run,
        } => cmd_upgrade(&paths, &cwd, &tools, all, dry_run),
        Commands::Cache { action } => cmd_cache(&paths, action, json),
        Commands::Prune { yes, dry_run } => cmd_prune(&paths, &cwd, yes, dry_run),
        Commands::Verify { specs, all } => cmd_verify(&paths, &specs, all, json),
        Commands::Repair => cmd_repair(&paths, json),
        Commands::Migrate { manager } => cmd_migrate(&cwd, manager.as_deref(), json),
        Commands::Sync { dry_run } => cmd_sync(&paths, &cwd, dry_run),
        Commands::Component { action } => cmd_component(&paths, &cwd, action),
        Commands::Current { tool } => cmd_current(&paths, &cwd, &tool, json),
        Commands::Lock { tools } => cmd_lock(&paths, &cwd, &tools),
        Commands::Which { tool } => cmd_which(&paths, &cwd, &tool, json),
        Commands::Plugins => cmd_plugins(&paths, json),
        Commands::Doctor => cmd_doctor(&paths, json),
        Commands::Bench { tool, iterations } => cmd_bench(&paths, &cwd, &tool, iterations, json),
        Commands::Mcp => cmd_mcp(&paths, &cwd),
        Commands::SelfUpdate { tag } => cmd_self_update(tag.as_deref()),
        #[cfg(feature = "tui")]
        Commands::Tui => cmd_tui(&paths, &cwd),
        Commands::Shim { tool, args } => cmd_shim(&paths, &cwd, &tool, &args),
        Commands::Exec { args } => cmd_exec(&paths, &args),
        Commands::Shell { specs } => cmd_shell(&paths, &specs),
    }
}

fn path_setup_line(shims: &Path) -> String {
    let path = shims.display().to_string();
    if cfg!(windows) {
        format!("$env:Path = '{};' + $env:Path", path.replace('\'', "''"))
    } else {
        format!("export PATH='{}':$PATH", path.replace('\'', "'\\''"))
    }
}

fn cmd_setup(paths: &OpenVmPaths, apply_path: bool, restore_path: bool) -> ExitCode {
    let registry = match registry(paths) {
        Ok(registry) => registry,
        Err(error) => {
            eprintln!("ovm: failed to load plugins: {error}");
            return ExitCode::FAILURE;
        }
    };
    match fetch::ensure_shims(
        paths,
        &installed_shim_executables(paths, &registry),
        &all_shim_executables(&registry),
    ) {
        Ok(()) => {
            println!("created shims in {}", paths.shims_dir().display());
            if restore_path {
                return match restore_windows_user_path(paths) {
                    Ok(()) => {
                        println!("restored user PATH from backup; restart the shell to use it");
                        ExitCode::SUCCESS
                    }
                    Err(error) => {
                        eprintln!("ovm: failed to restore user PATH: {error}");
                        ExitCode::FAILURE
                    }
                };
            }
            if apply_path {
                return match apply_windows_user_path(paths) {
                    Ok(changed) => {
                        if changed {
                            println!(
                                "prepended shims to the user PATH; restart the shell to use it"
                            );
                        } else {
                            println!("shims are already present in the user PATH");
                        }
                        ExitCode::SUCCESS
                    }
                    Err(error) => {
                        eprintln!("ovm: failed to update user PATH: {error}");
                        ExitCode::FAILURE
                    }
                };
            }
            if cfg!(windows) {
                println!(
                    "add {} to your user PATH; for the current PowerShell session:",
                    paths.shims_dir().display()
                );
            } else {
                println!("add this to your shell profile:");
            }
            println!("  {}", path_setup_line(&paths.shims_dir()));
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("ovm: failed to create shims: {error}");
            ExitCode::FAILURE
        }
    }
}

fn windows_path_backup_file(paths: &OpenVmPaths) -> PathBuf {
    paths.root.join("windows-user-path.backup")
}

fn powershell_single_quoted(value: &str) -> String {
    format!("'{}'", value.replace('\'', "''"))
}

fn run_powershell(script: &str) -> Result<String, String> {
    let output = std::process::Command::new("powershell")
        .args(["-NoProfile", "-NonInteractive", "-Command", script])
        .output()
        .map_err(|error| format!("failed to start powershell: {error}"))?;
    if !output.status.success() {
        return Err(format!(
            "powershell failed: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    Ok(String::from_utf8_lossy(&output.stdout)
        .trim_end_matches(['\r', '\n'])
        .to_string())
}

fn read_windows_user_path() -> Result<String, String> {
    run_powershell("[Environment]::GetEnvironmentVariable('Path','User')")
}

fn write_windows_user_path(path: &str) -> Result<(), String> {
    let value = powershell_single_quoted(path);
    run_powershell(&format!(
        "[Environment]::SetEnvironmentVariable('Path',{value},'User')"
    ))
    .map(|_| ())
}

fn apply_windows_user_path(paths: &OpenVmPaths) -> Result<bool, String> {
    if !cfg!(windows) {
        return Err("--apply-path is only supported on Windows".to_string());
    }
    let current = read_windows_user_path()?;
    let backup = windows_path_backup_file(paths);
    if !backup.exists() {
        if let Some(parent) = backup.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|error| format!("failed to create PATH backup directory: {error}"))?;
        }
        std::fs::write(&backup, &current)
            .map_err(|error| format!("failed to write PATH backup: {error}"))?;
    }
    let shims = paths.shims_dir().display().to_string();
    if current
        .split(';')
        .any(|part| part.eq_ignore_ascii_case(&shims))
    {
        return Ok(false);
    }
    let updated = if current.is_empty() {
        shims
    } else {
        format!("{shims};{current}")
    };
    write_windows_user_path(&updated)?;
    Ok(true)
}

fn restore_windows_user_path(paths: &OpenVmPaths) -> Result<(), String> {
    if !cfg!(windows) {
        return Err("--restore-path is only supported on Windows".to_string());
    }
    let backup = windows_path_backup_file(paths);
    let original = std::fs::read_to_string(&backup)
        .map_err(|error| format!("failed to read PATH backup {}: {error}", backup.display()))?;
    write_windows_user_path(&original)
}

fn cmd_cache(paths: &OpenVmPaths, action: CacheCommands, json: bool) -> ExitCode {
    match action {
        CacheCommands::List => {
            let entries = cache::entries(paths);
            if json {
                return match report::print_json(&entries) {
                    Ok(()) => ExitCode::SUCCESS,
                    Err(error) => {
                        eprintln!("ovm: failed to encode JSON: {error}");
                        ExitCode::FAILURE
                    }
                };
            }
            if entries.is_empty() {
                println!("cache is empty");
                return ExitCode::SUCCESS;
            }
            let total: u64 = entries.iter().map(|entry| entry.size).sum();
            for entry in &entries {
                let reference = if entry.referenced {
                    "referenced"
                } else {
                    "unreferenced"
                };
                println!(
                    "{}  {:>10}  {}  {}",
                    entry.kind,
                    entry.size,
                    reference,
                    entry.path.display()
                );
            }
            println!("total: {total} bytes");
            ExitCode::SUCCESS
        }
        CacheCommands::Verify => {
            let report = cache::verify(paths);
            if json {
                let healthy = report.healthy();
                if let Err(error) = report::print_json(&report) {
                    eprintln!("ovm: failed to encode JSON: {error}");
                    return ExitCode::FAILURE;
                }
                return if healthy {
                    ExitCode::SUCCESS
                } else {
                    ExitCode::FAILURE
                };
            }
            if report.results.is_empty() {
                println!("no checksum-backed cached artifacts are referenced by installs");
            } else {
                for result in &report.results {
                    let detail = result
                        .detail
                        .as_deref()
                        .map(|detail| format!(" ({detail})"))
                        .unwrap_or_default();
                    println!(
                        "{}  {}  {}@{}{}",
                        result.status, result.artifact, result.tool, result.version, detail
                    );
                }
            }
            println!(
                "verified: {} ok, {} missing, {} corrupt",
                report.ok, report.missing, report.corrupt
            );
            if report.healthy() {
                ExitCode::SUCCESS
            } else {
                ExitCode::FAILURE
            }
        }
        CacheCommands::Clean { yes, dry_run } => {
            cmd_cache_remove(cache::clean_plan(paths), yes, dry_run, "clean")
        }
        CacheCommands::Prune { yes, dry_run } => {
            cmd_cache_remove(cache::prune_plan(paths), yes, dry_run, "prune")
        }
    }
}

fn cmd_cache_remove(files: Vec<PathBuf>, yes: bool, dry_run: bool, action: &str) -> ExitCode {
    if files.is_empty() {
        println!("cache {action}: nothing to remove");
        return ExitCode::SUCCESS;
    }
    if dry_run || !yes {
        for file in &files {
            println!("would remove {}", file.display());
        }
        println!("rerun with `ovm cache {action} --yes` to delete these files");
        return ExitCode::SUCCESS;
    }
    match cache::remove_files(&files) {
        Ok(()) => {
            println!("cache {action}: removed {} files", files.len());
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("ovm: cache {action} failed: {error}");
            ExitCode::FAILURE
        }
    }
}

fn install_parallel(
    paths: &OpenVmPaths,
    jobs: &[(String, String)],
) -> Vec<(String, String, Result<PathBuf, String>)> {
    if jobs.len() == 1 {
        let (tool, version) = &jobs[0];
        return vec![(
            tool.clone(),
            version.clone(),
            fetch::install(paths, tool, version).map_err(|error| error.to_string()),
        )];
    }
    std::thread::scope(|scope| {
        let handles: Vec<_> = jobs
            .iter()
            .enumerate()
            .map(|(index, (tool, version))| {
                scope.spawn(move || {
                    (
                        index,
                        tool.clone(),
                        version.clone(),
                        fetch::install(paths, tool, version).map_err(|error| error.to_string()),
                    )
                })
            })
            .collect();
        let mut results: Vec<_> = handles
            .into_iter()
            .map(|handle| handle.join().expect("install worker panicked"))
            .collect();
        results.sort_by_key(|(index, _, _, _)| *index);
        results
            .into_iter()
            .map(|(_, tool, version, result)| (tool, version, result))
            .collect()
    })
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
        // Bare-tool install contract: the project pin wins when one exists,
        // otherwise the latest remote version (matching the setup action's
        // documented "pinned or latest" behavior).
        let req = project_requirement(cwd, &tool).unwrap_or_else(|| "latest".to_string());
        spec_args.push(req);
    }
    let specs = match parse_install_specs(&spec_args) {
        Ok(specs) => specs,
        Err(error) => {
            eprintln!("ovm: {error}");
            return ExitCode::FAILURE;
        }
    };
    let mut failed = false;
    let mut jobs = Vec::new();
    let mut seen = std::collections::BTreeSet::new();
    for (requested_tool, req) in specs {
        let tool = canonical_tool(&registry, &requested_tool);
        let normalized =
            fetch::Runtime::from_tool(&tool).map_or(req.clone(), |runtime| runtime.normalize(&req));
        let normalized = expand_user_alias(paths, &tool, &normalized);
        match fetch::resolve_remote(&tool, &normalized) {
            Ok(resolved) => {
                if dry_run {
                    println!("{tool}@{req} → {resolved}");
                } else if seen.insert((tool.clone(), resolved.clone())) {
                    jobs.push((tool, resolved));
                }
            }
            Err(error) => {
                eprintln!("ovm: could not resolve {tool}@{req}: {error}");
                failed = true;
            }
        }
    }
    if !dry_run {
        let results = install_parallel(paths, &jobs);
        for (tool, resolved, result) in results {
            match result {
                Ok(dir) => println!("installed {tool}@{resolved} → {}", dir.display()),
                Err(error) => {
                    eprintln!("ovm: failed to install {tool}@{resolved}: {error}");
                    failed = true;
                }
            }
        }
        if jobs.len() > 1 {
            println!("completed {} parallel install jobs", jobs.len());
        }
    }
    if !dry_run
        && let Err(error) = fetch::ensure_shims(
            paths,
            &installed_shim_executables(paths, &registry),
            &all_shim_executables(&registry),
        )
    {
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

fn resolve_uninstall_target(
    paths: &OpenVmPaths,
    registry: &Registry,
    cwd: &Path,
    tool: &str,
    req: &str,
) -> String {
    let available = installed_versions(paths, tool);
    if available.iter().any(|version| version == req) {
        return req.to_string();
    }
    match resolve(paths, registry, tool, cwd, &available) {
        Ok(resolution) if resolution.req == req || req.is_empty() => resolution.version,
        _ => report::select_installed(req, &available),
    }
}

fn cmd_uninstall(paths: &OpenVmPaths, cwd: &Path, spec_args: &[String]) -> ExitCode {
    let registry = match registry(paths) {
        Ok(registry) => registry,
        Err(error) => {
            eprintln!("ovm: failed to load plugins: {error}");
            return ExitCode::FAILURE;
        }
    };
    let specs = match parse_install_specs(spec_args) {
        Ok(specs) => specs,
        Err(error) => {
            eprintln!("ovm: {error}");
            return ExitCode::FAILURE;
        }
    };
    let mut failed = false;
    let mut removed = 0;
    for (requested_tool, req) in specs {
        let tool = canonical_tool(&registry, &requested_tool);
        let resolved = resolve_uninstall_target(paths, &registry, cwd, &tool, &req);
        if !paths.install_dir(&tool, &resolved).is_dir() {
            eprintln!("ovm: {tool}@{resolved} is not installed");
            failed = true;
            continue;
        }
        match fetch::uninstall(paths, &tool, &resolved) {
            Ok(()) => {
                removed += 1;
                println!("uninstalled {tool}@{resolved}");
            }
            Err(error) => {
                eprintln!("ovm: failed to uninstall {tool}@{resolved}: {error}");
                failed = true;
            }
        }
    }
    if removed > 1 {
        println!("uninstalled {removed} versions");
    }
    if failed {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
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

fn cmd_list(paths: &OpenVmPaths, cwd: &Path, json: bool) -> ExitCode {
    let registry = registry(paths).unwrap_or_default();
    let report = report::inventory(paths, cwd, &registry);
    if json {
        return match report::print_json(&report) {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("ovm: failed to encode JSON: {error}");
                ExitCode::FAILURE
            }
        };
    }
    println!(
        "{:<10} {:<14} {:<24} source",
        "tool", "resolved", "installed"
    );
    for row in report.tools {
        println!(
            "{:<10} {:<14} {:<24} {}",
            row.tool,
            row.resolved.unwrap_or_else(|| "—".into()),
            if row.installed.is_empty() {
                "none".into()
            } else {
                row.installed.join(",")
            },
            row.source
        );
    }
    ExitCode::SUCCESS
}

fn cmd_ls_remote(tool: Option<&str>, json: bool) -> ExitCode {
    let tools = tool.map_or_else(
        || {
            vec![
                "node", "go", "python", "rust", "java", "kotlin", "bun", "deno", "ruby",
            ]
        },
        |tool| vec![tool],
    );
    let mut failed = false;
    let mut output = serde_json::Map::new();
    for tool in &tools {
        match fetch::remote_version_info(tool) {
            Ok(versions) => {
                if json {
                    output.insert((*tool).to_string(), serde_json::json!(versions));
                    continue;
                }
                if tools.len() > 1 {
                    println!("{tool}:");
                }
                for version in versions.iter().take(50) {
                    let mut annotations = Vec::new();
                    if let Some(label) = &version.label {
                        annotations.push(label.clone());
                    }
                    if version.prerelease {
                        annotations.push("prerelease".to_string());
                    }
                    let date = version
                        .date
                        .as_deref()
                        .and_then(|date| date.get(..10))
                        .unwrap_or("");
                    if annotations.is_empty() && date.is_empty() {
                        println!("{}", version.version);
                    } else {
                        println!(
                            "{:<24} {:<10} {}",
                            version.version,
                            date,
                            annotations.join(" ")
                        );
                    }
                }
                if versions.len() > 50 {
                    println!("… {} more", versions.len() - 50);
                }
            }
            Err(error) => {
                if json {
                    output.insert(
                        (*tool).to_string(),
                        serde_json::json!({"error": error.to_string()}),
                    );
                } else {
                    eprintln!("ovm: failed to list remote {tool} versions: {error}");
                }
                failed = true;
            }
        }
    }
    if json && report::print_json(&output).is_err() {
        eprintln!("ovm: failed to encode JSON");
        return ExitCode::FAILURE;
    }
    if failed {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}

fn cmd_outdated(paths: &OpenVmPaths, cwd: &Path, tools: &[String], json: bool) -> ExitCode {
    let registry = match registry(paths) {
        Ok(registry) => registry,
        Err(error) => {
            eprintln!("ovm: failed to load plugins: {error}");
            return ExitCode::FAILURE;
        }
    };
    let report = report::outdated(paths, cwd, &registry, tools);
    if json {
        return match report::print_json(&report) {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("ovm: failed to encode JSON: {error}");
                ExitCode::FAILURE
            }
        };
    }
    println!(
        "{:<10} {:<14} {:<14} {:<14} status",
        "tool", "requirement", "installed", "latest"
    );
    let mut failed = false;
    for row in &report.tools {
        if let Some(error) = &row.error {
            println!(
                "{:<10} {:<14} {:<14} {:<14} error: {}",
                row.tool,
                row.requirement,
                row.installed.as_deref().unwrap_or("—"),
                "—",
                error
            );
            failed = true;
        } else {
            println!(
                "{:<10} {:<14} {:<14} {:<14} {}",
                row.tool,
                row.requirement,
                row.installed.as_deref().unwrap_or("—"),
                row.latest.as_deref().unwrap_or("—"),
                if row.outdated { "outdated" } else { "current" }
            );
        }
    }
    if failed {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}

fn parse_upgrade_specs(
    args: &[String],
    registry: &Registry,
) -> Result<Vec<(String, Option<String>)>, String> {
    let mut specs = Vec::new();
    let mut index = 0;
    while index < args.len() {
        let token = &args[index];
        if token.contains('@') {
            let (tool, req) = parse_spec(token)?;
            specs.push((tool, Some(req)));
            index += 1;
            continue;
        }
        let next = args.get(index + 1);
        if next.is_some_and(|next| !next.contains('@') && registry.find(next).is_none()) {
            specs.push((token.clone(), next.cloned()));
            index += 2;
        } else {
            specs.push((token.clone(), None));
            index += 1;
        }
    }
    Ok(specs)
}

fn cmd_upgrade(
    paths: &OpenVmPaths,
    cwd: &Path,
    tools: &[String],
    all: bool,
    dry_run: bool,
) -> ExitCode {
    let registry = match registry(paths) {
        Ok(registry) => registry,
        Err(error) => {
            eprintln!("ovm: failed to load plugins: {error}");
            return ExitCode::FAILURE;
        }
    };
    if all && !tools.is_empty() {
        eprintln!("ovm: pass either tool names or --all, not both");
        return ExitCode::FAILURE;
    }
    if !all && tools.is_empty() {
        eprintln!("ovm: pass tools to upgrade or use --all");
        return ExitCode::FAILURE;
    }
    let targets: Vec<(String, Option<String>)> = if all {
        report::inventory(paths, cwd, &registry)
            .tools
            .into_iter()
            .filter(|row| row.requirement.is_some() || !row.installed.is_empty())
            .map(|row| (row.tool, row.requirement))
            .collect()
    } else {
        match parse_upgrade_specs(tools, &registry) {
            Ok(specs) => specs
                .into_iter()
                .map(|(tool, req)| (canonical_tool(&registry, &tool), req))
                .collect(),
            Err(error) => {
                eprintln!("ovm: {error}");
                return ExitCode::FAILURE;
            }
        }
    };
    let mut failed = false;
    let mut jobs = Vec::new();
    for (tool, configured_req) in targets {
        let req = configured_req
            .or_else(|| report::requirement_for(paths, cwd, &registry, &tool))
            .unwrap_or_else(|| "latest".to_string());
        let normalized =
            fetch::Runtime::from_tool(&tool).map_or(req.clone(), |runtime| runtime.normalize(&req));
        let normalized = expand_user_alias(paths, &tool, &normalized);
        let latest = match fetch::resolve_remote(&tool, &normalized) {
            Ok(latest) => latest,
            Err(error) => {
                eprintln!("ovm: could not resolve {tool}@{req}: {error}");
                failed = true;
                continue;
            }
        };
        let installed = installed_versions(paths, &tool)
            .iter()
            .filter(|version| {
                ovm_core::Version::parse(version)
                    .is_ok_and(|version| version.satisfies(&normalized))
            })
            .max_by(|a, b| report::compare_versions(a, b))
            .cloned();
        if installed
            .as_ref()
            .is_some_and(|installed| installed == &latest)
        {
            println!("{tool} is current at {latest}");
            continue;
        }
        if dry_run {
            println!(
                "would upgrade {} {} → {} (requirement {})",
                tool,
                installed.as_deref().unwrap_or("none"),
                latest,
                req
            );
            continue;
        }
        jobs.push((tool, latest));
    }
    if !dry_run {
        for (tool, latest, result) in install_parallel(paths, &jobs) {
            match result {
                Ok(dir) => println!("installed {tool}@{latest} → {}", dir.display()),
                Err(error) => {
                    eprintln!("ovm: failed to upgrade {tool} to {latest}: {error}");
                    failed = true;
                }
            }
        }
        if jobs.len() > 1 {
            println!("completed {} parallel upgrade jobs", jobs.len());
        }
    }
    if !dry_run
        && let Err(error) = fetch::ensure_shims(
            paths,
            &installed_shim_executables(paths, &registry),
            &all_shim_executables(&registry),
        )
    {
        eprintln!("ovm: failed to refresh shims: {error}");
        failed = true;
    }
    if failed {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}

fn prune_plan(paths: &OpenVmPaths, cwd: &Path, registry: &Registry) -> Vec<(String, String)> {
    let inventory = report::inventory(paths, cwd, registry);
    let user = UserConfig::load(&paths.config_file()).unwrap_or_default();
    let mut keep: std::collections::BTreeSet<(String, String)> = inventory
        .tools
        .iter()
        .filter_map(|row| {
            row.resolved
                .clone()
                .map(|version| (row.tool.clone(), version))
        })
        .collect();
    for row in &inventory.tools {
        let mut requirements: Vec<String> = user
            .get(&row.tool)
            .map(ToOwned::to_owned)
            .into_iter()
            .collect();
        requirements.extend(user.aliases_for(&row.tool).map(|(_, req)| req.to_string()));
        if let Some(req) = row.requirement.clone() {
            requirements.push(req);
        }
        for req in requirements {
            let req = report::expand_user_alias(paths, &row.tool, &req);
            if !row.installed.is_empty() {
                keep.insert((
                    row.tool.clone(),
                    report::select_installed(&req, &row.installed),
                ));
            }
        }
    }
    let mut candidates = Vec::new();
    for row in inventory.tools {
        for version in row.installed {
            if !keep.contains(&(row.tool.clone(), version.clone())) {
                candidates.push((row.tool.clone(), version));
            }
        }
    }
    candidates
}

fn cmd_prune(paths: &OpenVmPaths, cwd: &Path, yes: bool, dry_run: bool) -> ExitCode {
    let registry = registry(paths).unwrap_or_default();
    let candidates = prune_plan(paths, cwd, &registry);
    if candidates.is_empty() {
        println!("nothing to prune");
        return ExitCode::SUCCESS;
    }
    if dry_run || !yes {
        for (tool, version) in &candidates {
            println!("would prune {tool}@{version}");
        }
        println!(
            "prune is limited to versions referenced by the current project, user defaults and aliases"
        );
        println!("rerun with `ovm prune --yes` to delete these versions");
        return ExitCode::SUCCESS;
    }
    let mut failed = false;
    for (tool, version) in candidates {
        match fetch::uninstall(paths, &tool, &version) {
            Ok(()) => println!("pruned {tool}@{version}"),
            Err(error) => {
                eprintln!("ovm: failed to prune {tool}@{version}: {error}");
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

fn cmd_verify(paths: &OpenVmPaths, specs: &[String], all: bool, json: bool) -> ExitCode {
    let registry = registry(paths).unwrap_or_default();
    let rows = if all || specs.is_empty() {
        verify::verify_all(paths).rows
    } else {
        let mut rows = Vec::new();
        for spec in specs {
            let parsed = if spec.contains('@') {
                parse_spec(spec)
            } else {
                Err(format!(
                    "missing version for `{spec}`; use {spec}@<version>"
                ))
            };
            match parsed {
                Ok((tool, req)) => {
                    let tool = canonical_tool(&registry, &tool);
                    let req = expand_user_alias(paths, &tool, &req);
                    let available = installed_versions(paths, &tool);
                    let version = select_installed(&req, &available);
                    rows.push(verify::verify_install(paths, &tool, &version));
                }
                Err(error) => {
                    eprintln!("ovm: {error}");
                    return ExitCode::FAILURE;
                }
            }
        }
        rows
    };
    let report = verify::VerifyReport { rows };
    let healthy = report.healthy();
    if json {
        return match report::print_json(&report) {
            Ok(()) => {
                if healthy {
                    ExitCode::SUCCESS
                } else {
                    ExitCode::FAILURE
                }
            }
            Err(error) => {
                eprintln!("ovm: failed to encode JSON: {error}");
                ExitCode::FAILURE
            }
        };
    }
    if report.rows.is_empty() {
        println!("no installations to verify");
        return ExitCode::SUCCESS;
    }
    for row in &report.rows {
        if row.healthy() {
            println!("ok       {}@{}", row.tool, row.version);
        } else {
            println!("broken   {}@{}", row.tool, row.version);
        }
        for error in &row.errors {
            println!("         error:   {error}");
        }
        for warning in &row.warnings {
            println!("         warning: {warning}");
        }
    }
    let broken = report.rows.iter().filter(|row| !row.healthy()).count();
    println!(
        "verified: {} ok, {} broken",
        report.rows.len() - broken,
        broken
    );
    if healthy {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

fn cmd_repair(paths: &OpenVmPaths, json: bool) -> ExitCode {
    let registry = registry(paths).unwrap_or_default();
    let report = verify::repair(
        paths,
        &installed_shim_executables(paths, &registry),
        &all_shim_executables(&registry),
    );
    if json {
        return match report::print_json(&report) {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("ovm: failed to encode JSON: {error}");
                ExitCode::FAILURE
            }
        };
    }
    for path in &report.staging_removed {
        println!("removed interrupted staging {}", path.display());
    }
    for path in &report.backups_recovered {
        println!("recovered interrupted install {}", path.display());
    }
    for path in &report.backups_removed {
        println!("removed superseded backup {}", path.display());
    }
    for path in &report.corrupt_cache_removed {
        println!("removed corrupt cache file {}", path.display());
    }
    for path in &report.broken_shims_removed {
        println!("removed broken shim {}", path.display());
    }
    if report.shims_recreated {
        println!("recreated shims in {}", paths.shims_dir().display());
    } else {
        eprintln!("ovm: failed to recreate shims");
    }
    if report.broken_installs.is_empty() {
        println!("no broken installations remain");
    } else {
        println!("broken installations requiring reinstall:");
        for row in &report.broken_installs {
            println!("  {}@{}", row.tool, row.version);
            for error in &row.errors {
                println!("    - {error}");
            }
        }
    }
    if !report.changed() && report.broken_installs.is_empty() {
        println!("nothing to repair");
    }
    if report.shims_recreated {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

fn print_migration(report: &migrate::MigrationReport) {
    println!("manager: {}", report.manager);
    if !report.detected {
        println!("  not detected on this machine");
        return;
    }
    if report.installs.is_empty() {
        println!("  no installed versions found");
    }
    for install in &report.installs {
        println!(
            "  {} versions: {}",
            install.tool,
            install.versions.join(", ")
        );
    }
    if !report.shell_hooks.is_empty() {
        println!("  shell startup files that hook {}:", report.manager);
        for file in &report.shell_hooks {
            println!("    {}", file.display());
        }
        println!("  these hooks take PATH precedence over ovm shims; remove them after migrating");
    }
    if !report.project_pins.is_empty() {
        println!("  project pin files ovm already reads:");
        for file in &report.project_pins {
            println!("    {}", file.display());
        }
    }
    if !report.suggested_commands.is_empty() {
        println!("  equivalent ovm commands:");
        for command in &report.suggested_commands {
            println!("    {command}");
        }
    }
    println!("  nothing was modified; this report is read-only");
}

fn cmd_migrate(cwd: &Path, manager: Option<&str>, json: bool) -> ExitCode {
    let Some(home) = std::env::var_os("HOME").map(PathBuf::from) else {
        eprintln!("ovm: HOME is not set");
        return ExitCode::FAILURE;
    };
    let names: Vec<String> = match manager {
        Some(name) => {
            if !migrate::MANAGERS.contains(&name) {
                eprintln!(
                    "ovm: unknown manager `{name}`; expected one of {}",
                    migrate::MANAGERS.join(", ")
                );
                return ExitCode::FAILURE;
            }
            vec![name.to_string()]
        }
        None => migrate::MANAGERS
            .iter()
            .map(|name| name.to_string())
            .collect(),
    };
    let reports: Vec<migrate::MigrationReport> = names
        .iter()
        .filter_map(|name| migrate::detect(name, &home, cwd))
        .collect();
    if json {
        return match report::print_json(&reports) {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("ovm: failed to encode JSON: {error}");
                ExitCode::FAILURE
            }
        };
    }
    let mut first = true;
    for migration in &reports {
        if !first {
            println!();
        }
        first = false;
        print_migration(migration);
    }
    if reports.iter().all(|migration| !migration.detected) {
        println!();
        println!("no other version managers detected");
    }
    ExitCode::SUCCESS
}

fn cmd_sync(paths: &OpenVmPaths, cwd: &Path, dry_run: bool) -> ExitCode {
    let lock_path = paths.lock_file(cwd);
    let lock = match Lockfile::load(&lock_path) {
        Ok(lock) => lock,
        Err(error) => {
            eprintln!("ovm: failed to read {}: {error}", lock_path.display());
            return ExitCode::FAILURE;
        }
    };
    if lock.tools.is_empty() {
        eprintln!("ovm: {} contains no locked tools", lock_path.display());
        return ExitCode::FAILURE;
    }
    let registry = registry(paths).unwrap_or_default();
    let mut failed = false;
    for (tool, locked) in &lock.tools {
        if dry_run {
            println!("would install {}@{}", tool, locked.version);
            continue;
        }
        match fetch::install(paths, tool, &locked.version) {
            Ok(dir) => {
                match fetch::validate_locked_provenance(
                    &dir,
                    tool,
                    &locked.version,
                    locked.checksum.as_deref(),
                    locked.url.as_deref(),
                ) {
                    Ok(()) => {
                        println!("installed {}@{} → {}", tool, locked.version, dir.display())
                    }
                    Err(error) => {
                        eprintln!(
                            "ovm: locked provenance mismatch for {}@{}: {error}; refusing to treat the install as reproducible",
                            tool, locked.version
                        );
                        failed = true;
                    }
                }
            }
            Err(error) => {
                eprintln!(
                    "ovm: failed to install locked {}@{}: {}",
                    tool, locked.version, error
                );
                failed = true;
            }
        }
    }
    if !dry_run
        && let Err(error) = fetch::ensure_shims(
            paths,
            &installed_shim_executables(paths, &registry),
            &all_shim_executables(&registry),
        )
    {
        eprintln!("ovm: failed to refresh shims: {error}");
        failed = true;
    }
    if failed {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}

fn component_toolchain(
    paths: &OpenVmPaths,
    cwd: &Path,
    registry: &Registry,
    explicit: Option<&str>,
) -> Result<String, String> {
    if let Some(toolchain) = explicit {
        return Ok(toolchain.to_string());
    }
    let installed = installed_versions(paths, "rust");
    resolve(paths, registry, "rust", cwd, &installed)
        .map(|resolution| resolution.version)
        .map_err(|error| format!("no Rust toolchain selected: {error}"))
}

fn cmd_component(paths: &OpenVmPaths, cwd: &Path, action: ComponentCommands) -> ExitCode {
    let registry = registry(paths).unwrap_or_default();
    let (operation, components, targets, explicit) = match action {
        ComponentCommands::List { toolchain } => ("list", Vec::new(), Vec::new(), toolchain),
        ComponentCommands::Add {
            components,
            toolchain,
            targets,
        } => ("add", components, targets, toolchain),
        ComponentCommands::Remove {
            components,
            toolchain,
            targets,
        } => ("remove", components, targets, toolchain),
    };
    let toolchain = match component_toolchain(paths, cwd, &registry, explicit.as_deref()) {
        Ok(toolchain) => toolchain,
        Err(error) => {
            eprintln!("ovm: {error}");
            return ExitCode::FAILURE;
        }
    };
    if !fetch::rustup_installed(paths, &toolchain) {
        eprintln!(
            "ovm: Rust toolchain {toolchain} is not installed; run `ovm install rust {toolchain}`"
        );
        return ExitCode::FAILURE;
    }
    let mut worst = ExitCode::SUCCESS;
    if !targets.is_empty() || (components.is_empty() && operation != "list") {
        let mut args = vec![operation];
        args.extend(targets.iter().map(String::as_str));
        match fetch::rustup_target_command(paths, &toolchain, &args) {
            Ok(status) => worst = exit_status(status),
            Err(error) => {
                eprintln!("ovm: failed to manage Rust targets: {error}");
                return ExitCode::FAILURE;
            }
        }
    }
    if !components.is_empty() || targets.is_empty() {
        let mut args = vec![operation];
        args.extend(components.iter().map(String::as_str));
        match fetch::rustup_component_command(paths, &toolchain, &args) {
            Ok(status) => worst = exit_status(status),
            Err(error) => {
                eprintln!("ovm: failed to manage Rust components: {error}");
                return ExitCode::FAILURE;
            }
        }
    }
    worst
}

fn cmd_current(paths: &OpenVmPaths, cwd: &Path, tool: &str, json: bool) -> ExitCode {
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
            if json {
                let value = serde_json::json!({
                    "tool": resolution.tool,
                    "version": resolution.version,
                    "requirement": resolution.req,
                    "source": source_name(&resolution.source),
                });
                if report::print_json(&value).is_err() {
                    eprintln!("ovm: failed to encode JSON");
                    return ExitCode::FAILURE;
                }
            } else {
                println!("{}", resolution.version);
            }
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("ovm: {error}");
            ExitCode::FAILURE
        }
    }
}

fn lock_target_tools(
    project: &ProjectConfig,
    registry: &Registry,
    tools: &[String],
) -> Vec<String> {
    let mut wanted: Vec<String> = if tools.is_empty() {
        project
            .pins
            .iter()
            .map(|pin| canonical_tool(registry, &pin.tool))
            .collect()
    } else {
        tools
            .iter()
            .map(|tool| canonical_tool(registry, tool))
            .collect()
    };
    wanted.sort();
    wanted.dedup();
    wanted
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
    let wanted = lock_target_tools(&project, &registry, tools);
    let lock_path = paths.lock_file(cwd);
    let mut lock = Lockfile::load(&lock_path).unwrap_or_default();
    for tool in &wanted {
        let available = installed_versions(paths, tool);
        match resolve(paths, &registry, tool, cwd, &available) {
            Ok(resolution) => {
                let provenance =
                    fetch::provenance(&paths.install_dir(&resolution.tool, &resolution.version));
                let artifact =
                    provenance.and_then(|provenance| provenance.artifacts.into_iter().next());
                lock.lock_with_source(
                    &resolution.tool,
                    &resolution.version,
                    artifact
                        .as_ref()
                        .and_then(|artifact| artifact.checksum.clone()),
                    artifact.as_ref().map(|artifact| artifact.url.clone()),
                );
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

fn cmd_which(paths: &OpenVmPaths, cwd: &Path, executable: &str, json: bool) -> ExitCode {
    match resolve_executable(paths, cwd, executable) {
        Ok((tool, version, path)) => {
            if json {
                let value = serde_json::json!({
                    "executable": executable,
                    "tool": tool,
                    "version": version,
                    "path": path,
                });
                if report::print_json(&value).is_err() {
                    eprintln!("ovm: failed to encode JSON");
                    return ExitCode::FAILURE;
                }
            } else {
                println!("{}", path.display());
            }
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

fn cmd_plugins(paths: &OpenVmPaths, json: bool) -> ExitCode {
    let registry = match registry(paths) {
        Ok(registry) => registry,
        Err(error) => {
            eprintln!("ovm: failed to load plugins: {error}");
            return ExitCode::FAILURE;
        }
    };
    let rows = report::plugin_rows(&registry);
    if json {
        return match report::print_json(&rows) {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("ovm: failed to encode JSON: {error}");
                ExitCode::FAILURE
            }
        };
    }
    for row in rows {
        println!("{:<10} {:<40}", row.name, row.executables.join(", "));
    }
    ExitCode::SUCCESS
}

fn cmd_doctor(paths: &OpenVmPaths, json: bool) -> ExitCode {
    let registry = registry(paths).unwrap_or_default();
    let report = report::doctor(paths, &registry);
    if json {
        return match report::print_json(&report) {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("ovm: failed to encode JSON: {error}");
                ExitCode::FAILURE
            }
        };
    }
    println!("root:      {}", report.root.display());
    println!("config:    {}", report.config.display());
    println!("shims:     {}", report.shims.display());
    println!("installs:  {}", report.installs.display());
    println!("cache:     {}", report.cache.display());
    println!("plugins:   {}", report.plugins.display());
    println!("plugins loaded: {}", report.plugins_loaded);
    println!("shim count: {}", report.shim_count);
    if report.broken_shims.is_empty() {
        println!("broken shims: none");
    } else {
        println!("broken shims: {}", report.broken_shims.join(", "));
    }
    if report.shims_on_path {
        println!("shims on PATH: yes");
    } else {
        println!("shims on PATH: no");
        println!("hint:        {}", path_setup_line(&report.shims));
    }
    ExitCode::SUCCESS
}

fn percentile(sorted_samples: &[u64], percentile: usize) -> u64 {
    if sorted_samples.is_empty() {
        return 0;
    }
    let rank = (sorted_samples.len() * percentile).div_ceil(100).max(1);
    sorted_samples[rank.saturating_sub(1).min(sorted_samples.len() - 1)]
}

fn cmd_bench(
    paths: &OpenVmPaths,
    cwd: &Path,
    executable: &str,
    iterations: usize,
    json: bool,
) -> ExitCode {
    if iterations == 0 {
        eprintln!("ovm: --iterations must be greater than zero");
        return ExitCode::FAILURE;
    }
    let mut samples = Vec::with_capacity(iterations);
    for _ in 0..iterations {
        let started = std::time::Instant::now();
        if let Err(error) = resolve_executable(paths, cwd, executable) {
            eprintln!("ovm: benchmark target cannot resolve: {error}");
            return ExitCode::FAILURE;
        }
        samples.push(started.elapsed().as_micros() as u64);
    }
    samples.sort_unstable();
    let total: u128 = samples.iter().map(|sample| u128::from(*sample)).sum();
    let mean = total / iterations as u128;
    let p50 = percentile(&samples, 50);
    let p95 = percentile(&samples, 95);
    let min = samples.first().copied().unwrap_or_default();
    let max = samples.last().copied().unwrap_or_default();
    if json {
        let value = serde_json::json!({
            "executable": executable,
            "iterations": iterations,
            "unit": "microseconds",
            "min": min,
            "mean": mean,
            "p50": p50,
            "p95": p95,
            "max": max,
        });
        if report::print_json(&value).is_err() {
            eprintln!("ovm: failed to encode JSON");
            return ExitCode::FAILURE;
        }
    } else {
        println!("shim resolution benchmark for `{executable}` ({iterations} iterations)");
        println!("min:  {min}µs");
        println!("mean: {mean}µs");
        println!("p50:  {p50}µs");
        println!("p95:  {p95}µs");
        println!("max:  {max}µs");
    }
    if mean >= 10_000 {
        eprintln!("ovm: warning: mean shim resolution is above the 10ms target");
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}

fn cmd_mcp(paths: &OpenVmPaths, cwd: &Path) -> ExitCode {
    match mcp::run(paths, cwd) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("ovm: mcp server failed: {error}");
            ExitCode::FAILURE
        }
    }
}

fn cmd_self_update(tag: Option<&str>) -> ExitCode {
    match fetch::self_update(tag) {
        Ok(backup) => {
            println!(
                "updated ovm; previous binary retained at {}",
                backup.display()
            );
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("ovm: self-update failed: {error}");
            ExitCode::FAILURE
        }
    }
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

fn cmd_shell(paths: &OpenVmPaths, spec_args: &[String]) -> ExitCode {
    let registry = match registry(paths) {
        Ok(registry) => registry,
        Err(error) => {
            eprintln!("ovm: failed to load plugins: {error}");
            return ExitCode::FAILURE;
        }
    };
    let specs = match parse_install_specs(spec_args) {
        Ok(specs) => specs,
        Err(error) => {
            eprintln!("ovm: {error}");
            return ExitCode::FAILURE;
        }
    };
    let mut bin_dirs: Vec<PathBuf> = Vec::new();
    for (requested_tool, req) in &specs {
        let tool = canonical_tool(&registry, requested_tool);
        let Some(plugin) = registry.find(&tool) else {
            eprintln!("ovm: no plugin provides `{tool}`");
            return ExitCode::FAILURE;
        };
        let Some(primary) = plugin.executables.first() else {
            eprintln!("ovm: plugin `{tool}` declares no executables");
            return ExitCode::FAILURE;
        };
        let req = expand_user_alias(paths, &tool, req);
        let available = installed_versions(paths, &tool);
        let version = select_installed(&req, &available);
        match fetch::executable_path(paths, &tool, &version, primary) {
            Ok(executable) => {
                if let Some(parent) = executable.parent()
                    && !bin_dirs.contains(&parent.to_path_buf())
                {
                    bin_dirs.push(parent.to_path_buf());
                }
            }
            Err(error) => {
                eprintln!("ovm: {tool}@{version} is not installed or cannot run: {error}");
                return ExitCode::FAILURE;
            }
        }
    }
    let shell = std::env::var("SHELL").unwrap_or_else(|_| {
        if cfg!(windows) {
            windows_shell()
        } else {
            "/bin/sh".to_string()
        }
    });
    let separator = if cfg!(windows) { ";" } else { ":" };
    let existing = std::env::var("PATH").unwrap_or_default();
    let prefix = bin_dirs
        .iter()
        .map(|dir| dir.display().to_string())
        .collect::<Vec<_>>()
        .join(separator);
    let path = if existing.is_empty() {
        prefix
    } else {
        format!("{prefix}{separator}{existing}")
    };
    println!(
        "ovm: starting {shell} with {} on PATH; exit the shell to leave",
        specs
            .iter()
            .map(|(tool, req)| format!("{tool}@{req}"))
            .collect::<Vec<_>>()
            .join(" ")
    );
    let mut command = shell_command(&shell);
    match command.env("PATH", path).env("OVM_SHELL", "1").status() {
        Ok(status) => exit_status(status),
        Err(error) => {
            eprintln!("ovm: failed to start shell `{shell}`: {error}");
            ExitCode::FAILURE
        }
    }
}

/// Pick a Windows shell when `SHELL` is unset: prefer PowerShell 7 (`pwsh`)
/// when installed, fall back to the Windows PowerShell that ships with the
/// OS, then `cmd` as the last resort.
fn windows_shell() -> String {
    for candidate in ["pwsh.exe", "powershell.exe"] {
        if executable_on_path(candidate) {
            return candidate.trim_end_matches(".exe").to_string();
        }
    }
    "cmd".to_string()
}

fn executable_on_path(name: &str) -> bool {
    let Some(path) = std::env::var_os("PATH") else {
        return false;
    };
    std::env::split_paths(&path).any(|dir| dir.join(name).is_file())
}

/// Build the subshell invocation. POSIX shells are started directly; Windows
/// shells get prompt indication because `OVM_SHELL=1` is otherwise invisible:
/// PowerShell/pwsh receive a `prompt` function prefixed with `[ovm]`, and
/// `cmd` honors the `PROMPT` environment variable.
fn shell_command(shell: &str) -> std::process::Command {
    let stem = Path::new(shell)
        .file_stem()
        .map(|stem| stem.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    let mut command = std::process::Command::new(shell);
    if cfg!(windows) {
        match stem.as_str() {
            "powershell" | "pwsh" => {
                command.args([
                    "-NoLogo",
                    "-NoExit",
                    "-Command",
                    "function global:prompt { '[ovm] ' + $PWD.Path + '> ' }",
                ]);
            }
            "cmd" => {
                command.arg("/K");
                command.env("PROMPT", "[ovm] $P$G");
            }
            _ => {}
        }
    }
    command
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
    // Toolchain inheritance: a shimmed process exports OVM_TOOLCHAIN_<TOOL>
    // for its children (mirroring RUSTUP_TOOLCHAIN), so nested invocations —
    // rustc spawned by cargo inside a registry-cache cwd, node spawned by a
    // package manager — reuse the parent's resolved version instead of
    // re-resolving pins from a directory tree that has none.
    let override_var = format!(
        "OVM_TOOLCHAIN_{}",
        tool.chars()
            .map(|c| if c.is_ascii_alphanumeric() {
                c.to_ascii_uppercase()
            } else {
                '_'
            })
            .collect::<String>()
    );
    let inherited = std::env::var(&override_var)
        .ok()
        .filter(|value| !value.is_empty() && available.iter().any(|v| v == value));
    let resolution = if let Some(version) = inherited {
        ovm_core::resolve::Resolution {
            tool: tool.clone(),
            req: version.clone(),
            version,
            source: ovm_core::resolve::ResolutionSource::Explicit,
        }
    } else {
        resolve(paths, &registry, &tool, cwd, &available).map_err(|error| error.to_string())?
    };
    let path = fetch::executable_path(paths, &tool, &resolution.version, executable)
        .or_else(|error| {
            // pip dispatches through `python -m pip` — python-build-standalone's
            // windows layout ships no Scripts\pip.exe entry point, so the
            // existence gate must target the interpreter instead.
            if fetch::Runtime::from_tool(&tool) == Some(fetch::Runtime::Python)
                && matches!(executable, "pip" | "pip3")
            {
                if let Ok(path) =
                    fetch::executable_path(paths, &tool, &resolution.version, "python3")
                {
                    return Ok(path);
                }
            }
            Err(error)
        })
        .map_err(|error| {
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
        ResolutionSource::Installed => "installed",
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
    fn parses_upgrade_tool_version_pairs_without_confusing_tools() {
        let registry = Registry::builtin();
        let args = vec![
            "node".to_string(),
            "22".to_string(),
            "python".to_string(),
            "go".to_string(),
        ];
        assert_eq!(
            parse_upgrade_specs(&args, &registry).unwrap(),
            vec![
                ("node".to_string(), Some("22".to_string())),
                ("python".to_string(), None),
                ("go".to_string(), None),
            ]
        );
    }

    #[test]
    fn percentile_uses_nearest_rank_for_small_samples() {
        let samples = vec![10, 20, 30, 40, 50];
        assert_eq!(percentile(&samples, 50), 30);
        assert_eq!(percentile(&samples, 95), 50);
    }

    #[test]
    fn prune_plan_keeps_versions_matching_user_requirements() {
        let root = std::env::temp_dir().join(format!("ovm-cli-prune-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let home = root.join("home");
        let cwd = root.join("project");
        std::fs::create_dir_all(home.join("installs/node/20.0.0")).unwrap();
        std::fs::create_dir_all(home.join("installs/node/22.11.0")).unwrap();
        std::fs::create_dir_all(&cwd).unwrap();
        let paths = OpenVmPaths { root: home };
        let mut user = UserConfig::default();
        user.set("node", "22");
        user.save(&paths.config_file()).unwrap();
        let registry = Registry::builtin();
        let candidates = prune_plan(&paths, &cwd, &registry);
        assert_eq!(candidates, vec![("node".to_string(), "20.0.0".to_string())]);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn lock_target_tools_canonicalizes_project_aliases() {
        let project = ProjectConfig {
            pins: vec![ovm_core::config::Pin {
                tool: "nodejs".into(),
                req: "22".into(),
            }],
            path: None,
        };
        assert_eq!(
            lock_target_tools(&project, &Registry::builtin(), &[]),
            vec!["node".to_string()]
        );
    }

    #[test]
    fn powershell_single_quoted_escapes_quotes() {
        assert_eq!(
            powershell_single_quoted(r"C:\Users\O'Hara\.ovm\shims"),
            r"'C:\Users\O''Hara\.ovm\shims'"
        );
    }

    #[test]
    fn windows_path_backup_is_inside_ovm_home() {
        let paths = OpenVmPaths {
            root: PathBuf::from(r"C:\ovm-home"),
        };
        assert_eq!(
            windows_path_backup_file(&paths),
            PathBuf::from(r"C:\ovm-home").join("windows-user-path.backup")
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
