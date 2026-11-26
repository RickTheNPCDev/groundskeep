//! `chars`: strings that may not appear in a set of files.
//!
//! The house style an agent forgets between sessions: a character the product never shows (an
//! em dash in UI copy), a word the docs never use, a leftover marker (`TODO(agent)`).

use std::collections::BTreeMap;

use super::Ctx;
use crate::allow::Violation;
use crate::config::{CharsRule, Matcher};
use crate::report::Finding;

pub const EXPLAIN: &str = "\
chars: strings that may not appear in a set of files.

Each `[[chars]]` rule has an `id`, the strings to `find` (plain text, not patterns), the
`files` it reads, and optionally `skip`, a `message` and a `fix`. Every occurrence is a finding
at its line.

When it fails: rewrite the text as the rule's fix says. Occurrences that exist today can be
excepted in .groundskeep/chars.txt as `<count> <id> <file>`.";

pub fn measure(ctx: &Ctx, rules: &[CharsRule]) -> Result<Vec<Violation>, String> {
    let mut out: BTreeMap<String, Violation> = BTreeMap::new();
    for rule in rules {
        let m = Matcher::new(&rule.files, &rule.skip, &ctx.cfg.exclude)?;
        for file in ctx.repo.files.iter().filter(|f| m.matches(f)) {
            let Some(text) = ctx.repo.read(file) else { continue };
            for (n, line) in text.lines().enumerate() {
                for needle in &rule.find {
                    let hits = line.matches(needle.as_str()).count();
                    if hits == 0 {
                        continue;
                    }
                    let key = format!("{} {file}", rule.id);
                    let v = out.entry(key.clone()).or_insert_with(|| Violation { key, count: 0, findings: Vec::new() });
                    v.count += hits;
                    let message = rule.message.clone().unwrap_or_else(|| format!("`{}` may not appear here", needle.escape_debug()));
                    let fix = rule.fix.clone().unwrap_or_else(|| "rewrite the text without it".to_owned());
                    v.findings.push(Finding::new("chars", file, Some(n + 1), format!("{}: {message}", rule.id), fix));
                }
            }
        }
    }
    Ok(out.into_values().collect())
}
