//! Allowlists: the exceptions a repo has today, written down so they can only go away.
//!
//! Each gate that allows exceptions reads `<allow_dir>/<gate>.txt`. A line is `<count> <key>`
//! and `#` starts a comment. The key says what is excepted (a file, a file and a missing path)
//! and the count says how much (lines, occurrences). The count must match what the gate
//! measures: more fails like any finding, less fails too and asks for the lower number, and a
//! line with nothing left to except asks to be deleted. So the list stays exact and every fix
//! makes it shorter. The `ratchet` gate keeps a change from raising a count or adding a line.

use std::collections::BTreeMap;

use crate::report::Finding;
use crate::repo::Repo;

/// What a gate measured for one key, with the findings it would print without an exception.
pub struct Violation {
    pub key: String,
    pub count: usize,
    pub findings: Vec<Finding>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub key: String,
    pub count: usize,
    pub line: usize,
}

pub struct Allowlist {
    pub path: String,
    pub entries: Vec<Entry>,
}

pub fn path_of(allow_dir: &str, gate: &str) -> String {
    format!("{}/{gate}.txt", allow_dir.trim_end_matches('/'))
}

/// `<count> <key>` lines. A line that does not start with a number is an error, so a typo
/// cannot except something by accident.
pub fn parse(text: &str) -> Result<Vec<Entry>, (usize, String)> {
    let mut out = Vec::new();
    for (i, raw) in text.lines().enumerate() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let (n, key) = line.split_once(char::is_whitespace).ok_or((i + 1, format!("`{line}` is not `<count> <key>`")))?;
        let count = n.parse::<usize>().map_err(|_| (i + 1, format!("`{n}` is not a count")))?;
        out.push(Entry { key: key.trim().to_owned(), count, line: i + 1 });
    }
    Ok(out)
}

pub fn load(repo: &Repo, allow_dir: &str, gate: &'static str) -> Result<Allowlist, Finding> {
    let path = path_of(allow_dir, gate);
    let Some(text) = repo.read(&path) else {
        return Ok(Allowlist { path, entries: Vec::new() });
    };
    let entries = parse(&text).map_err(|(line, msg)| {
        Finding::new(gate, &path, Some(line), msg, "write each line as `<count> <key>`, or run `groundskeep baseline` to write the file again")
    })?;
    Ok(Allowlist { path, entries })
}

/// The findings left after the allowlist is applied.
pub fn resolve(gate: &'static str, list: &Allowlist, violations: Vec<Violation>) -> Vec<Finding> {
    let mut out = Vec::new();
    let mut allowed: BTreeMap<&str, &Entry> = BTreeMap::new();
    for e in &list.entries {
        if allowed.insert(e.key.as_str(), e).is_some() {
            out.push(Finding::new(gate, &list.path, Some(e.line), format!("`{}` is listed twice", e.key), "keep one line for each key"));
        }
    }
    let mut measured: BTreeMap<String, usize> = BTreeMap::new();
    for v in violations {
        measured.insert(v.key.clone(), v.count);
        match allowed.get(v.key.as_str()) {
            None => out.extend(v.findings),
            Some(e) if v.count > e.count => {
                out.extend(v.findings);
                out.push(Finding::new(
                    gate,
                    &list.path,
                    Some(e.line),
                    format!("`{}` is allowed {} and is now {}", e.key, e.count, v.count),
                    "bring it back to the allowed number; the list only shrinks",
                ));
            }
            Some(e) if v.count < e.count => out.push(Finding::new(
                gate,
                &list.path,
                Some(e.line),
                format!("`{}` is allowed {} and is now {}", e.key, e.count, v.count),
                format!("lower the number on this line to {}", v.count),
            )),
            Some(_) => {}
        }
    }
    for e in &list.entries {
        if !measured.contains_key(&e.key) {
            out.push(Finding::new(gate, &list.path, Some(e.line), format!("`{}` no longer needs an exception", e.key), "delete this line"));
        }
    }
    out
}

/// The allowlist that excepts exactly `violations`, for `groundskeep baseline`.
pub fn render(gate: &str, violations: &[Violation]) -> String {
    let mut lines: Vec<String> = violations.iter().map(|v| format!("{} {}", v.count, v.key)).collect();
    lines.sort_by(|a, b| a.split_once(' ').map(|x| x.1).cmp(&b.split_once(' ').map(|x| x.1)));
    let mut out = format!(
        "# groundskeep allowlist for the `{gate}` gate: `<count> <key>` per line.\n\
         # Every line is an exception that exists today. Fix one, then lower its count or delete its line.\n\
         # The `ratchet` gate fails a change that adds a line or raises a count.\n"
    );
    for l in lines {
        out.push_str(&l);
        out.push('\n');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(key: &str, count: usize) -> Violation {
        Violation { key: key.to_owned(), count, findings: vec![Finding::new("size", key, None, "too big", "split it")] }
    }

    fn list(text: &str) -> Allowlist {
        Allowlist { path: ".groundskeep/size.txt".to_owned(), entries: parse(text).unwrap() }
    }

    #[test]
    fn an_exact_entry_silences_the_violation() {
        assert!(resolve("size", &list("120 a.rs\n"), vec![v("a.rs", 120)]).is_empty());
    }

    #[test]
    fn growth_fails_with_the_original_finding_and_the_allowance() {
        let f = resolve("size", &list("120 a.rs\n"), vec![v("a.rs", 130)]);
        assert_eq!(f.len(), 2);
        assert!(f[1].message.contains("allowed 120 and is now 130"));
    }

    #[test]
    fn a_shrink_asks_for_the_lower_number() {
        let f = resolve("size", &list("120 a.rs\n"), vec![v("a.rs", 110)]);
        assert_eq!(f.len(), 1);
        assert_eq!(f[0].fix, "lower the number on this line to 110");
        assert_eq!(f[0].line, Some(1));
    }

    #[test]
    fn a_fixed_entry_asks_to_be_deleted() {
        let f = resolve("size", &list("# note\n120 a.rs\n"), vec![]);
        assert_eq!(f.len(), 1);
        assert_eq!((f[0].fix.as_str(), f[0].line), ("delete this line", Some(2)));
    }

    #[test]
    fn a_line_without_a_count_is_an_error() {
        assert_eq!(parse("a.rs\n").unwrap_err().0, 1);
    }

    #[test]
    fn render_then_parse_round_trips() {
        let text = render("size", &[v("b.rs", 2), v("a b.rs", 1)]);
        let e = parse(&text).unwrap();
        assert_eq!(e.iter().map(|e| (e.key.as_str(), e.count)).collect::<Vec<_>>(), [("a b.rs", 1), ("b.rs", 2)]);
    }
}
