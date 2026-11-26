//! The gates. Each one measures the tree; the ones that allow exceptions return what they
//! measured per key, and `allow` decides what is left.

pub mod chars;
pub mod paths;
pub mod ratchet;
pub mod size;

use crate::allow::{self, Violation};
use crate::config::Config;
use crate::report::{Finding, GateRun};
use crate::repo::Repo;

pub struct Ctx<'a> {
    pub repo: &'a Repo,
    pub cfg: &'a Config,
    pub base: Option<String>,
}

/// Every gate, in the order they run.
pub const ALL: [&str; 4] = ["paths", "size", "chars", "ratchet"];

/// The gates that read an allowlist.
pub const COUNTED: [&str; 3] = ["paths", "size", "chars"];

pub enum Outcome {
    Ran(Vec<Finding>),
    Skipped(String),
}

/// What a counted gate measured, or `None` when it is not configured.
pub fn measure(gate: &str, ctx: &Ctx) -> Result<Option<Vec<Violation>>, String> {
    match gate {
        "paths" => ctx.cfg.paths.as_ref().map(|c| paths::measure(ctx, c)).transpose(),
        "size" => ctx.cfg.size.as_ref().map(|c| size::measure(ctx, c)).transpose(),
        "chars" => (!ctx.cfg.chars.is_empty()).then(|| chars::measure(ctx, &ctx.cfg.chars)).transpose(),
        _ => Ok(None),
    }
}

pub fn run(gate: &'static str, ctx: &Ctx) -> Result<Outcome, String> {
    if gate == "ratchet" {
        return ratchet::run(ctx);
    }
    let Some(violations) = measure(gate, ctx)? else {
        return Ok(Outcome::Skipped("not configured".to_owned()));
    };
    let list = match allow::load(ctx.repo, &ctx.cfg.allow_dir, gate) {
        Ok(l) => l,
        Err(f) => return Ok(Outcome::Ran(vec![f])),
    };
    Ok(Outcome::Ran(allow::resolve(gate, &list, violations)))
}

pub fn run_all(ctx: &Ctx, only: &[String]) -> Result<(Vec<GateRun>, Vec<Finding>), String> {
    let mut runs = Vec::new();
    let mut findings = Vec::new();
    for gate in ALL {
        if !only.is_empty() && !only.iter().any(|o| o == gate) {
            continue;
        }
        match run(gate, ctx)? {
            Outcome::Ran(f) => {
                runs.push(GateRun { gate, ran: true, note: None, findings: f.len() });
                findings.extend(f);
            }
            Outcome::Skipped(why) => runs.push(GateRun { gate, ran: false, note: Some(why), findings: 0 }),
        }
    }
    Ok((runs, findings))
}

/// What `groundskeep explain <gate>` prints.
pub fn explain(gate: &str) -> Option<&'static str> {
    Some(match gate {
        "paths" => paths::EXPLAIN,
        "size" => size::EXPLAIN,
        "chars" => chars::EXPLAIN,
        "ratchet" => ratchet::EXPLAIN,
        _ => return None,
    })
}
