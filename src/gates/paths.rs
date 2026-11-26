//! `paths`: every repo path a file names exists.
//!
//! A doc or a comment that names a file the code moved away from sends the next reader to a
//! search, and an agent often to a guess. Link checkers read Markdown links only; this reads
//! every word that looks like a repo path, in any text file.

use std::collections::{BTreeMap, BTreeSet};

use super::Ctx;
use crate::allow::Violation;
use crate::config::{Matcher, PathsConfig};
use crate::repo::{folder_of, normalize};
use crate::report::Finding;

pub const EXPLAIN: &str = "\
paths: every repo path that a file names exists.

A word counts as a repo path when it has a `/` and starts with a top-level folder of the repo
(or one of `roots`). In Markdown, a word that starts with `./` or `../` counts too (in code
those are mostly imports, which the compiler checks). With `links` on, the target of a relative Markdown
link counts too (a link that starts with `/` is a site route and is skipped). A path exists when it is a file or a folder in the working tree, from the repo
root or from the folder of the file that names it. A path the repo's .gitignore ignores
(`target/`, `dist/`, `.env`) is local by design and passes.

A word with a placeholder in it or next to it (`<name>`, `{id}`, `*`, `...`, `[x]`, `%s`) is an
example, not a path. A brace list (`src/{a,b}.rs`) names each of its members. URLs are skipped.

When it fails: point the mention at the path the file has now, or remove the mention. If the
mention is history on purpose (an old changelog), skip that file in `skip`, or except it in
.groundskeep/paths.txt as `<count> <file>: <path>`.";

/// A character that can be part of a path word.
fn path_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.' | '/' | '$' | '@' | '+' | '~')
}

/// A character that marks a word as an example when it touches the word.
fn placeholder_char(c: char) -> bool {
    matches!(c, '<' | '>' | '{' | '}' | '*' | '…' | '[' | ']' | '%')
}

/// One mention of a path in a file.
#[derive(Debug, PartialEq, Eq)]
struct Mention {
    line: usize,
    path: String,
}

pub fn measure(ctx: &Ctx, cfg: &PathsConfig) -> Result<Vec<Violation>, String> {
    let mut skip = cfg.skip.clone();
    // The allowlists name missing paths on purpose.
    skip.push(format!("{}/**", ctx.cfg.allow_dir.trim_end_matches('/')));
    let m = Matcher::new(&cfg.files, &skip, &ctx.cfg.exclude)?;
    let roots: BTreeSet<String> = if cfg.roots.is_empty() {
        ctx.repo.files.iter().filter_map(|f| f.split_once('/').map(|(top, _)| top.to_owned())).collect()
    } else {
        cfg.roots.iter().map(|r| r.trim_matches('/').to_owned()).collect()
    };

    // file -> mentions whose target is not in the tree
    let mut missing: BTreeMap<String, Vec<Mention>> = BTreeMap::new();
    let mut asked = BTreeSet::new();
    for file in ctx.repo.files.iter().filter(|f| m.matches(f)) {
        let Some(text) = ctx.repo.read(file) else { continue };
        let markdown = file.ends_with(".md") || file.ends_with(".markdown");
        let mut seen = BTreeSet::new();
        let mut found = words(&text, &roots);
        // In code, `./x` and `../x` are mostly import specifiers that a compiler resolves (with
        // no extension, through an alias): only Markdown's relative words are paths.
        if !markdown {
            found.retain(|m| !is_relative(&m.path));
        }
        if markdown && cfg.links {
            found.extend(links(&text));
        }
        for mention in found {
            if !seen.insert((mention.line, mention.path.clone())) {
                continue;
            }
            match resolve(&mention.path, file, &ctx.repo.existing) {
                Resolved::Exists => {}
                Resolved::Missing(candidates) => {
                    asked.extend(candidates);
                    missing.entry(file.clone()).or_default().push(mention);
                }
            }
        }
    }

    let ignored = ctx.repo.ignored(&asked)?;
    let mut out: BTreeMap<String, Violation> = BTreeMap::new();
    for (file, mentions) in missing {
        for mention in mentions {
            let Resolved::Missing(candidates) = resolve(&mention.path, &file, &ctx.repo.existing) else { continue };
            if candidates.iter().any(|c| ignored.contains(c)) {
                continue;
            }
            let key = format!("{file}: {}", mention.path);
            let v = out.entry(key.clone()).or_insert_with(|| Violation { key, count: 0, findings: Vec::new() });
            v.count += 1;
            v.findings.push(Finding::new(
                "paths",
                &file,
                Some(mention.line),
                format!("`{}` does not exist", mention.path),
                "point it at the path the file has now, or remove the mention",
            ));
        }
    }
    Ok(out.into_values().collect())
}

enum Resolved {
    Exists,
    /// The repo paths it could mean, all missing.
    Missing(Vec<String>),
}

fn resolve(path: &str, from_file: &str, existing: &BTreeSet<String>) -> Resolved {
    let clean = path.trim_end_matches('/');
    let mut candidates = Vec::new();
    // From the root first: a script names `./scripts/x.sh` from where it runs.
    if let Some(p) = normalize(clean) {
        candidates.push(p);
    }
    let dir = folder_of(from_file);
    let joined = if dir.is_empty() { clean.to_owned() } else { format!("{dir}/{clean}") };
    if let Some(p) = normalize(&joined) {
        candidates.push(p);
    }
    candidates.dedup();
    if candidates.iter().any(|c| c.is_empty() || existing.contains(c)) {
        Resolved::Exists
    } else {
        Resolved::Missing(candidates)
    }
}

/// The words of `text` that look like repo paths.
fn words(text: &str, roots: &BTreeSet<String>) -> Vec<Mention> {
    let chars: Vec<char> = text.chars().collect();
    let mut out = Vec::new();
    let mut line = 1;
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '\n' {
            line += 1;
            i += 1;
            continue;
        }
        if !path_char(chars[i]) {
            i += 1;
            continue;
        }
        let start = i;
        while i < chars.len() && path_char(chars[i]) {
            i += 1;
        }
        let before = start.checked_sub(1).map(|j| chars[j]);
        let mut word: String = chars[start..i].iter().collect();

        // A brace list right after the word: `src/{a,b}.rs`.
        if chars.get(i) == Some(&'{') {
            if let Some((members, end)) = brace_list(&chars, i) {
                let mut j = end;
                while j < chars.len() && path_char(chars[j]) {
                    j += 1;
                }
                let suffix: String = chars[end..j].iter().collect();
                i = j;
                for m in members {
                    let full = format!("{word}{m}{suffix}");
                    if let Some(p) = as_path(&full, roots) {
                        out.push(Mention { line, path: p });
                    }
                }
            } else {
                // `{name}`: a placeholder. Skip the whole word and its braces.
                while i < chars.len() && (path_char(chars[i]) || placeholder_char(chars[i])) {
                    i += 1;
                }
            }
            continue;
        }

        let after = chars.get(i).copied();
        if before.is_some_and(placeholder_char) || after.is_some_and(placeholder_char) || word.contains("...") {
            continue;
        }
        // `https://host/x`: the word starts after `:`, with `//`.
        if word.starts_with("//") || (before == Some(':') && word.starts_with('/')) {
            continue;
        }
        // An absolute path (`/usr/bin`) or a word glued to the end of a longer token.
        if before.is_some_and(|c| c == '/' || c == '\\') {
            continue;
        }
        while word.ends_with(['.', ',', ':', ';']) {
            word.pop();
        }
        if let Some(p) = as_path(&word, roots) {
            out.push(Mention { line, path: p });
        }
    }
    out
}

fn is_relative(path: &str) -> bool {
    path.starts_with("./") || path.starts_with("../")
}

/// The word as a repo path, when it is one.
fn as_path(word: &str, roots: &BTreeSet<String>) -> Option<String> {
    if !word.contains('/') || word.contains("//") {
        return None;
    }
    if is_relative(word) {
        // `./` or `../` alone names no file.
        let named = !word.trim_start_matches(['.', '/']).is_empty();
        return named.then(|| word.to_owned());
    }
    let first = word.split('/').next()?;
    roots.contains(first).then(|| word.to_owned())
}

/// The members of the brace list `{a,b}` that starts at `chars[i]`, and the index after `}`.
/// `None` for one name in braces (`{name}`) or a list with a placeholder in it.
fn brace_list(chars: &[char], i: usize) -> Option<(Vec<String>, usize)> {
    let close = chars[i..].iter().position(|c| *c == '}')? + i;
    let inner: String = chars[i + 1..close].iter().collect();
    if !inner.contains(',') || inner.chars().any(|c| c == '\n' || placeholder_char(c)) {
        return None;
    }
    let members: Vec<String> = inner.split(',').map(|m| m.trim().to_owned()).collect();
    if members.iter().any(|m| m.is_empty() || !m.chars().all(path_char)) {
        return None;
    }
    Some((members, close + 1))
}

/// The targets of relative Markdown links and images: `[text](target)`.
fn links(text: &str) -> Vec<Mention> {
    let mut out = Vec::new();
    for (n, l) in text.lines().enumerate() {
        let mut rest = l;
        while let Some(at) = rest.find("](") {
            rest = &rest[at + 2..];
            let end = rest.find([')', ' ']).unwrap_or(rest.len());
            let target = &rest[..end];
            rest = &rest[end..];
            let target = target.trim_start_matches('<').trim_end_matches('>');
            let target = target.split(['#', '?']).next().unwrap_or("");
            if target.is_empty() || target.contains(':') || target.chars().any(placeholder_char) {
                continue;
            }
            // `/pricing` in a site's content is a route of the site, not a file of the repo.
            if target.starts_with('/') {
                continue;
            }
            let path = if is_relative(target) { target.to_owned() } else { format!("./{target}") };
            out.push(Mention { line: n + 1, path });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn roots() -> BTreeSet<String> {
        ["src", "docs"].iter().map(|s| s.to_string()).collect()
    }

    fn paths(text: &str) -> Vec<String> {
        words(text, &roots()).into_iter().map(|m| m.path).collect()
    }

    #[test]
    fn a_word_that_starts_with_a_root_folder_is_a_path() {
        assert_eq!(paths("see `src/main.rs`, and docs/guide.md."), ["src/main.rs", "docs/guide.md"]);
    }

    #[test]
    fn other_slashes_are_not_paths() {
        assert!(paths("and/or 1/2 https://x.org/src/a /src/a.rs github.com/src/x @types/node").is_empty());
    }

    #[test]
    fn placeholders_are_examples() {
        assert!(paths("src/<name>.rs docs/*.md src/{id}/x docs/[slug].md src/... src/%s").is_empty());
    }

    #[test]
    fn a_brace_list_names_each_member() {
        assert_eq!(paths("src/{a,b}.rs"), ["src/a.rs", "src/b.rs"]);
    }

    #[test]
    fn relative_words_count_and_lines_are_right() {
        let m = words("one\ntwo ../x/y.md\n", &roots());
        assert_eq!(m, [Mention { line: 2, path: "../x/y.md".to_owned() }]);
        assert!(paths("go up with ../ or stay in ./").is_empty());
    }

    #[test]
    fn markdown_links_are_relative_to_the_file() {
        let m: Vec<String> = links("[a](guide.md#top) [b](https://x.org) [c](/src/x.rs) [d](#here) ![e](../img.png)")
            .into_iter()
            .map(|m| m.path)
            .collect();
        assert_eq!(m, ["./guide.md", "../img.png"]);
    }

    #[test]
    fn resolve_tries_the_root_then_the_folder_of_the_file() {
        let existing: BTreeSet<String> = ["docs", "docs/a.md", "src", "src/x.rs"].iter().map(|s| s.to_string()).collect();
        assert!(matches!(resolve("src/x.rs", "docs/a.md", &existing), Resolved::Exists));
        assert!(matches!(resolve("./a.md", "docs/b.md", &existing), Resolved::Exists));
        assert!(matches!(resolve("../src/x.rs", "docs/b.md", &existing), Resolved::Exists));
        assert!(matches!(resolve("src/gone.rs", "docs/a.md", &existing), Resolved::Missing(_)));
    }
}
