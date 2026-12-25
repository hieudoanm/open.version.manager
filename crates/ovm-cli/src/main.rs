//! `ovm` — dev tool and runtime version manager.
//!
//! When invoked through a shim (argv\[0\]'s file stem matches a known tool and
//! argv\[1] is not an `ovm` subcommand), dispatches to the resolved install.

use std::ffi::OsString;
use std::path::Path;
use std::process::ExitCode;

use clap::Parser;
use ovm_cli::{Cli, run};

const SUBCOMMANDS: &[&str] = &[
    "setup",
    "install",
    "i",
    "use",
    "uninstall",
    "remove",
    "alias",
    "unalias",
    "list",
    "ls",
    "ls-remote",
    "list-remote",
    "current",
    "lock",
    "which",
    "plugins",
    "doctor",
    "shim",
    "exec",
    "run",
];

fn main() -> ExitCode {
    let mut args: Vec<OsString> = std::env::args_os().collect();
    if args.len() > 1 {
        let stem = Path::new(&args[0])
            .file_stem()
            .and_then(|s| s.to_str())
            .map(str::to_string);
        let is_tool = stem
            .as_deref()
            .map(|s| ovm_core::Registry::builtin().find(s).is_some())
            .unwrap_or(false);
        let is_subcommand = args[1]
            .to_str()
            .map(|a| SUBCOMMANDS.contains(&a))
            .unwrap_or(false);
        if is_tool && !is_subcommand {
            let tool = stem.expect("stem checked above");
            let mut shim_args = vec![
                OsString::from("ovm"),
                OsString::from("shim"),
                OsString::from(tool),
            ];
            shim_args.extend(args.drain(1..));
            args = shim_args;
        }
    }
    let cli = Cli::parse_from(args);
    run(cli)
}
