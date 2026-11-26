//! `ratchet`: exception lists only shrink.
//!
//! An allowlist that anyone can add to is not a limit. An agent that meets a failing gate will
//! often add its case to the list, because that is the shortest way to green. This gate
//! compares every list with the list at a base commit and fails a new line or a higher count,
//! unless a commit of the range says why in a trailer that a reviewer reads.

use std::collections::{BTreeMap, BTreeSet};

use super::{COUNTED, Ctx, Outcome};
use crate::allow;
use crate::report::Finding;

pub const EXPLAIN: &str = "\
ratchet: exception lists only shrink.

Compares each allowlist in the allow folder (.groundskeep/<gate>.txt) and each file in
`[ratchet] lists` with the same file at the base commit (`--base <ref>`, or `base` in the
config). A line the base does not have, or a count higher than the base's, fails. A list the
base does not have yet is compared with the list as the commit that added it wrote it, so the
change that adopts a gate can write today's exceptions once.

When it fails: fix the code so the exception is not needed. If the exception is right, add a
trailer to a commit of the change, on its own line at the end of the message:

    Ratchet-Raise: <key>; <why it is needed>

The key is the line's text after the count (for a plain list, the whole line).";

/// One list: entries by key, with the line they are on.
type Entries = BTreeMap<String, (usize, usize)>;

pub fn run(ctx: &Ctx) -> Result<Outcome, String> {
    let Some(cfg) = &ctx.cfg.ratchet else {
        return Ok(Outcome::Skipped("not configured".to_owned()));
    };
    let (base, asked) = match (&ctx.base, &cfg.base) {
        (Some(b), _) => (b.clone(), true),
        (None, Some(b)) => (b.clone(), false),
        (None, None) => return Ok(Outcome::Skipped("no base; pass --base <ref>".to_owned())),
    };
    if !ctx.repo.has_rev(&base) {
        // A base named on the command line must exist: a CI job that silently skips the gate
        // would pass every change. The config's default may be missing in a fresh local clone.
        if asked {
            return Err(format!("the base `{base}` is not a commit in this clone. In CI, fetch it first (for example `git fetch origin main` with a full history)"));
        }
        return Ok(Outcome::Skipped(format!("the base `{base}` is not in this clone")));
    }

    let mut lists: Vec<(String, bool)> = COUNTED.iter().map(|g| (allow::path_of(&ctx.cfg.allow_dir, g), true)).collect();
    lists.extend(cfg.lists.iter().map(|l| (l.clone(), false)));

    let mut raises = BTreeSet::new();
    let mut out = Vec::new();
    for value in ctx.repo.trailers(&base, &cfg.trailer)? {
        match value.split_once(';') {
            Some((key, why)) if !why.trim().is_empty() => {
                raises.insert(key.trim().to_owned());
            }
            _ => out.push(Finding::new(
                "ratchet",
                "(commit message)",
                None,
                format!("`{}: {value}` does not say why", cfg.trailer),
                format!("write it as `{}: <key>; <why it is needed>`", cfg.trailer),
            )),
        }
    }

    for (path, counted) in lists {
        let Some(head) = ctx.repo.read(&path) else { continue };
        let before = match ctx.repo.show(&base, &path) {
            Some(text) => text,
            None => match ctx.repo.first_adder(&base, &path).and_then(|sha| ctx.repo.show(&sha, &path)) {
                Some(text) => text,
                // New in the working tree and not committed yet: nothing to compare with.
                None => continue,
            },
        };
        let (Some(now), Some(then)) = (entries(&head, counted), entries(&before, counted)) else {
            out.push(Finding::new("ratchet", &path, None, "the list cannot be read as `<count> <key>` lines", "fix the line the gate that owns this list reports"));
            continue;
        };
        for (key, (count, line)) in &now {
            let grew = match then.get(key) {
                None => Some(format!("`{key}` is new since {base}")),
                Some((was, _)) if count > was => Some(format!("`{key}` went from {was} to {count} since {base}")),
                Some(_) => None,
            };
            if let Some(message) = grew
                && !raises.contains(key)
            {
                out.push(Finding::new(
                    "ratchet",
                    &path,
                    Some(*line),
                    message,
                    format!("fix the code instead; if the exception is right, add the commit trailer `{}: {key}; <why>`", cfg.trailer),
                ));
            }
        }
    }
    Ok(Outcome::Ran(out))
}

fn entries(text: &str, counted: bool) -> Option<Entries> {
    if counted {
        let parsed = allow::parse(text).ok()?;
        return Some(parsed.into_iter().map(|e| (e.key, (e.count, e.line))).collect());
    }
    Some(
        text.lines()
            .enumerate()
            .filter(|(_, l)| !l.trim().is_empty() && !l.trim_start().starts_with('#'))
            .map(|(i, l)| (l.trim().to_owned(), (1, i + 1)))
            .collect(),
    )
}
