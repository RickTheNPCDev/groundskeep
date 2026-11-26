//! `groundskeep`: repo gates for codebases that agents write.
//!
//! Each gate reads the working tree (tracked files plus new files git does not ignore) and
//! reports findings that say where, what, and how to fix it. Exit code 0 means every gate that
//! ran passed, 1 means at least one finding, 2 means the command or the config is wrong.

mod allow;
mod cli;
mod config;
mod gates;
mod init;
mod report;
mod repo;

use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match cli::run(&args) {
        Ok(code) => code,
        Err(e) => {
            eprintln!("groundskeep: {e}");
            ExitCode::from(2)
        }
    }
}
