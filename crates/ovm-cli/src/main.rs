//! `ovm` — dev tool and runtime version manager.
//!
//! When invoked through a shim (argv\[0\]'s file stem matches a known tool),
//! dispatches to the resolved install before clap parsing.

mod figlet;

use std::process::ExitCode;

fn main() -> ExitCode {
    eprintln!("{}", figlet::self_banner());
    ovm_cli::run_from_args(std::env::args_os().collect())
}
