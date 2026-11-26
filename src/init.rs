//! `groundskeep init`: a starter `groundskeep.toml` for the languages the repo has.

use std::collections::BTreeMap;

use crate::repo::Repo;

const CODE: [&str; 24] = [
    "rs", "go", "py", "ts", "tsx", "js", "jsx", "mjs", "cjs", "java", "kt", "swift", "rb", "php", "cs", "c", "cc", "cpp", "h", "hpp", "scala", "ex", "sh", "lua",
];
const CONFIG: [&str; 3] = ["yml", "yaml", "toml"];

fn ext(file: &str) -> Option<&str> {
    let name = file.rsplit('/').next()?;
    let (stem, ext) = name.rsplit_once('.')?;
    (!stem.is_empty()).then_some(ext)
}

fn globs(exts: &[&str]) -> String {
    exts.iter().map(|e| format!("\"**/*.{e}\"")).collect::<Vec<_>>().join(", ")
}

pub fn starter(repo: &Repo) -> String {
    let mut seen: BTreeMap<&str, usize> = BTreeMap::new();
    for f in &repo.files {
        if let Some(e) = ext(f) {
            *seen.entry(e).or_default() += 1;
        }
    }
    let code: Vec<&str> = CODE.iter().copied().filter(|e| seen.contains_key(e)).collect();
    let config: Vec<&str> = CONFIG.iter().copied().filter(|e| seen.contains_key(e)).collect();
    let mut read = vec!["md"];
    read.extend(&code);
    read.extend(&config);
    let size_files = if code.is_empty() { "\"**/*.rs\"".to_owned() } else { globs(&code) };
    let stop_at = if code.contains(&"rs") { "[\"#[cfg(test)]\"]" } else { "[]" };

    format!(
        r#"# groundskeep: repo gates. A gate runs when its section is here.
# `groundskeep check` runs them; `groundskeep explain <gate>` says what each one checks.
# Exceptions that exist today go in .groundskeep/<gate>.txt (`groundskeep baseline` writes them).

# Files no gate reads.
exclude = ["**/node_modules/**", "**/vendor/**", "**/*.lock", "**/*.min.js"]

# Every repo path a file names exists.
[paths]
files = [{read}]
# Files that keep old paths on purpose (an old changelog, applied migrations).
skip = ["CHANGELOG.md"]
# The first folders that make a word a path. Empty: every top-level folder of the repo.
roots = []
links = true

# No file grows past a line limit.
[size]
max_lines = 1000
files = [{size_files}]
skip = []
# Counting stops at the first line that starts with one of these (a test block at the bottom).
stop_at = {stop_at}
count_blank = false

# Strings that may not appear. One block per rule; copy it for more.
# [[chars]]
# id = "em-dash"
# find = ["\u2014"]
# files = ["docs/**/*.md"]
# message = "no em dash in the docs"
# fix = "use a colon, a comma or a full stop"

# The allowlists only shrink, compared with a base commit.
[ratchet]
# base = "origin/main"   # or pass --base in CI
lists = []
trailer = "Ratchet-Raise"
"#,
        read = globs(&read),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_dotfile_has_no_extension() {
        assert_eq!(ext(".gitignore"), None);
        assert_eq!(ext("app/a.rs"), Some("rs"));
        assert_eq!(ext("Makefile"), None);
    }

    #[test]
    fn the_starter_parses() {
        let repo = Repo { root: ".".into(), files: vec!["app/a.rs".into(), "web/b.ts".into()], existing: Default::default() };
        let text = starter(&repo);
        let cfg = crate::config::Config::parse(&text).unwrap();
        assert_eq!(cfg.size.unwrap().files, ["**/*.rs", "**/*.ts"]);
        assert!(cfg.paths.unwrap().files.contains(&"**/*.md".to_owned()));
    }
}
