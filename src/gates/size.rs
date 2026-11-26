//! `size`: no file grows past a line limit.
//!
//! Agents add to the file they already have open. Without a limit, the file that holds a
//! feature keeps every later feature too, and each reader (human or agent) must load all of it.

use super::Ctx;
use crate::allow::Violation;
use crate::config::{Matcher, SizeConfig};
use crate::report::Finding;

pub const EXPLAIN: &str = "\
size: no file grows past `max_lines` lines.

Counts the lines of every file that `files` matches (blank lines only with `count_blank`).
Counting stops at the first line that starts, after its indent, with a `stop_at` marker, so a
test block at the bottom of a file (for example `#[cfg(test)]`) does not count.

When it fails: split the file along a seam (one concern per file), then run the gate again.
A file that is over the limit today can be excepted in .groundskeep/size.txt as
`<lines> <path>`; the number must match the file, so every split lowers it.";

pub fn measure(ctx: &Ctx, cfg: &SizeConfig) -> Result<Vec<Violation>, String> {
    let m = Matcher::new(&cfg.files, &cfg.skip, &ctx.cfg.exclude)?;
    let mut out = Vec::new();
    for file in ctx.repo.files.iter().filter(|f| m.matches(f)) {
        let Some(text) = ctx.repo.read(file) else { continue };
        let n = count(&text, cfg);
        if n > cfg.max_lines {
            let what = if cfg.count_blank { "lines" } else { "non-blank lines" };
            out.push(Violation {
                key: file.clone(),
                count: n,
                findings: vec![Finding::new(
                    "size",
                    file,
                    None,
                    format!("{n} {what}, over the limit of {}", cfg.max_lines),
                    "split the file along a seam so each part holds one concern",
                )],
            });
        }
    }
    Ok(out)
}

fn count(text: &str, cfg: &SizeConfig) -> usize {
    let mut n = 0;
    for line in text.lines() {
        let t = line.trim_start();
        if cfg.stop_at.iter().any(|s| t.starts_with(s.as_str())) {
            break;
        }
        if cfg.count_blank || !t.is_empty() {
            n += 1;
        }
    }
    n
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cfg(stop: &[&str], blank: bool) -> SizeConfig {
        SizeConfig { max_lines: 0, files: vec![], skip: vec![], stop_at: stop.iter().map(|s| s.to_string()).collect(), count_blank: blank }
    }

    #[test]
    fn blank_lines_and_the_test_block_do_not_count() {
        let text = "fn a() {}\n\nfn b() {}\n    #[cfg(test)]\nmod tests {}\n";
        assert_eq!(count(text, &cfg(&["#[cfg(test)]"], false)), 2);
        assert_eq!(count(text, &cfg(&[], true)), 5);
    }
}
