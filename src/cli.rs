//! The command line. Kept by hand: a handful of flags does not need a parser crate.

use std::path::PathBuf;
use std::process::ExitCode;

use crate::config::{self, Config};
use crate::gates::{self, COUNTED, Ctx};
use crate::report::Report;
use crate::repo::Repo;
use crate::{allow, init};

const HELP: &str = "\
groundskeep: repo gates for codebases that agents write

USAGE:
    groundskeep [check] [--base <ref>] [--only <gate,...>] [--format text|json] [-C <dir>] [--config <file>]
    groundskeep init [-C <dir>]         write a starter groundskeep.toml
    groundskeep baseline [-C <dir>]     write today's exceptions to the allowlists
    groundskeep explain <gate>          what a gate checks and how to fix a finding

GATES: paths, size, chars, ratchet

EXIT CODES: 0 no findings, 1 findings, 2 a usage or config error";

#[derive(Debug)]
struct Opts {
    command: String,
    dir: PathBuf,
    base: Option<String>,
    only: Vec<String>,
    json: bool,
    config: Option<PathBuf>,
    rest: Vec<String>,
}

fn parse(args: &[String]) -> Result<Opts, String> {
    let mut o = Opts { command: "check".to_owned(), dir: PathBuf::from("."), base: None, only: Vec::new(), json: false, config: None, rest: Vec::new() };
    let mut command_seen = false;
    let mut it = args.iter();
    while let Some(a) = it.next() {
        let mut value = |flag: &str| it.next().cloned().ok_or(format!("{flag} needs a value"));
        match a.as_str() {
            "-h" | "--help" => o.command = "help".to_owned(),
            "-V" | "--version" => o.command = "version".to_owned(),
            "-C" => o.dir = PathBuf::from(value("-C")?),
            "--base" => o.base = Some(value("--base")?),
            "--config" => o.config = Some(PathBuf::from(value("--config")?)),
            "--only" => {
                o.only = value("--only")?.split(',').map(|s| s.trim().to_owned()).filter(|s| !s.is_empty()).collect();
                if let Some(bad) = o.only.iter().find(|g| !gates::ALL.contains(&g.as_str())) {
                    return Err(format!("unknown gate `{bad}` (gates: {})", gates::ALL.join(", ")));
                }
            }
            "--format" => match value("--format")?.as_str() {
                "text" => o.json = false,
                "json" => o.json = true,
                f => return Err(format!("unknown format `{f}` (text or json)")),
            },
            flag if flag.starts_with('-') => return Err(format!("unknown flag `{flag}`; see `groundskeep --help`")),
            word if !command_seen && ["check", "init", "baseline", "explain", "help"].contains(&word) => {
                o.command = word.to_owned();
                command_seen = true;
            }
            word => o.rest.push(word.to_owned()),
        }
    }
    if o.command != "explain" && !o.rest.is_empty() {
        return Err(format!("unexpected `{}`; see `groundskeep --help`", o.rest[0]));
    }
    Ok(o)
}

fn load_config(repo: &Repo, given: Option<&PathBuf>) -> Result<Config, String> {
    let path = given.cloned().unwrap_or_else(|| repo.root.join(config::FILE));
    let text = std::fs::read_to_string(&path).map_err(|_| format!("no config at {}; `groundskeep init` writes one", path.display()))?;
    Config::parse(&text)
}

pub fn run(args: &[String]) -> Result<ExitCode, String> {
    let o = parse(args)?;
    match o.command.as_str() {
        "help" => {
            println!("{HELP}");
            Ok(ExitCode::SUCCESS)
        }
        "version" => {
            println!("groundskeep {}", env!("CARGO_PKG_VERSION"));
            Ok(ExitCode::SUCCESS)
        }
        "explain" => {
            let gate = o.rest.first().ok_or("explain needs a gate name (paths, size, chars, ratchet)")?;
            println!("{}", gates::explain(gate).ok_or(format!("unknown gate `{gate}`"))?);
            Ok(ExitCode::SUCCESS)
        }
        "init" => {
            let repo = Repo::open(&o.dir)?;
            let path = repo.root.join(config::FILE);
            if path.exists() {
                return Err(format!("{} already exists; edit it, or delete it to start again", path.display()));
            }
            std::fs::write(&path, init::starter(&repo)).map_err(|e| format!("could not write {}: {e}", path.display()))?;
            println!("wrote {}. Next: `groundskeep check`, then `groundskeep baseline` to except what fails today.", config::FILE);
            Ok(ExitCode::SUCCESS)
        }
        "baseline" => {
            let repo = Repo::open(&o.dir)?;
            let cfg = load_config(&repo, o.config.as_ref())?;
            let ctx = Ctx { repo: &repo, cfg: &cfg, base: None };
            for gate in COUNTED {
                let Some(violations) = gates::measure(gate, &ctx)? else { continue };
                let rel = allow::path_of(&cfg.allow_dir, gate);
                let path = repo.root.join(&rel);
                if violations.is_empty() {
                    if path.exists() {
                        std::fs::remove_file(&path).map_err(|e| format!("could not delete {rel}: {e}"))?;
                        println!("{gate}: no exceptions needed; deleted {rel}");
                    } else {
                        println!("{gate}: no exceptions needed");
                    }
                    continue;
                }
                if let Some(dir) = path.parent() {
                    std::fs::create_dir_all(dir).map_err(|e| format!("could not create {}: {e}", dir.display()))?;
                }
                std::fs::write(&path, allow::render(gate, &violations)).map_err(|e| format!("could not write {rel}: {e}"))?;
                println!("{gate}: wrote {} exceptions to {rel}", violations.len());
            }
            println!("Commit the allowlists. From then on the `ratchet` gate fails a change that adds to them.");
            Ok(ExitCode::SUCCESS)
        }
        _ => {
            let repo = Repo::open(&o.dir)?;
            let cfg = load_config(&repo, o.config.as_ref())?;
            let ctx = Ctx { repo: &repo, cfg: &cfg, base: o.base };
            let (gates, findings) = gates::run_all(&ctx, &o.only)?;
            let failed = !findings.is_empty();
            let report = Report { gates, findings };
            print!("{}", if o.json { report.json() + "\n" } else { report.text() });
            Ok(if failed { ExitCode::from(1) } else { ExitCode::SUCCESS })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(s: &str) -> Vec<String> {
        s.split_whitespace().map(str::to_owned).collect()
    }

    #[test]
    fn check_is_the_default_command() {
        let o = parse(&args("--base origin/main --only paths,size")).unwrap();
        assert_eq!((o.command.as_str(), o.base.as_deref()), ("check", Some("origin/main")));
        assert_eq!(o.only, ["paths", "size"]);
    }

    #[test]
    fn a_typo_is_an_error_not_a_skipped_gate() {
        assert!(parse(&args("--only path")).unwrap_err().contains("unknown gate"));
        assert!(parse(&args("--bse x")).unwrap_err().contains("unknown flag"));
        assert!(parse(&args("chek")).is_err());
    }
}
