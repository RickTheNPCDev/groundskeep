//! `groundskeep.toml`, at the repo root. A gate runs when its section is present.

use globset::{Glob, GlobSet, GlobSetBuilder};
use serde::Deserialize;

pub const FILE: &str = "groundskeep.toml";

#[derive(Debug, Deserialize, Default)]
#[serde(deny_unknown_fields)]
pub struct Config {
    /// Files no gate reads (globs from the repo root).
    #[serde(default)]
    pub exclude: Vec<String>,
    /// Where the allowlists live (one `<gate>.txt` per gate).
    #[serde(default = "default_allow_dir")]
    pub allow_dir: String,
    pub paths: Option<PathsConfig>,
    pub size: Option<SizeConfig>,
    #[serde(default)]
    pub chars: Vec<CharsRule>,
    pub ratchet: Option<RatchetConfig>,
}

fn default_allow_dir() -> String {
    ".groundskeep".to_owned()
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PathsConfig {
    /// The files whose text is read.
    pub files: Vec<String>,
    /// Files that are never read (for example applied migrations, which may not change).
    #[serde(default)]
    pub skip: Vec<String>,
    /// The first folders that make a word a repo path. Empty means every top-level folder.
    #[serde(default)]
    pub roots: Vec<String>,
    /// Check the target of relative Markdown links too.
    #[serde(default = "yes")]
    pub links: bool,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SizeConfig {
    pub max_lines: usize,
    pub files: Vec<String>,
    #[serde(default)]
    pub skip: Vec<String>,
    /// Counting stops at the first line that starts (after its indent) with one of these, so a
    /// test block at the bottom of a file does not count.
    #[serde(default)]
    pub stop_at: Vec<String>,
    #[serde(default)]
    pub count_blank: bool,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CharsRule {
    /// A short name, used in the allowlist key.
    pub id: String,
    /// The strings that may not appear.
    pub find: Vec<String>,
    pub files: Vec<String>,
    #[serde(default)]
    pub skip: Vec<String>,
    pub message: Option<String>,
    pub fix: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RatchetConfig {
    /// The ref to compare with when `--base` is not given.
    pub base: Option<String>,
    /// More shrink-only lists, one entry per line (`#` starts a comment).
    #[serde(default)]
    pub lists: Vec<String>,
    /// The commit trailer that allows one entry to grow: `<trailer>: <key>; <why>`.
    #[serde(default = "default_trailer")]
    pub trailer: String,
}

fn default_trailer() -> String {
    "Ratchet-Raise".to_owned()
}

fn yes() -> bool {
    true
}

impl Config {
    pub fn parse(text: &str) -> Result<Self, String> {
        let c: Config = toml::from_str(text).map_err(|e| format!("{FILE}: {e}"))?;
        for (i, r) in c.chars.iter().enumerate() {
            if r.id.trim().is_empty() || r.id.contains(char::is_whitespace) {
                return Err(format!("{FILE}: chars rule {} needs an `id` with no spaces", i + 1));
            }
            if r.find.iter().any(String::is_empty) {
                return Err(format!("{FILE}: chars rule `{}` has an empty string in `find`", r.id));
            }
        }
        Ok(c)
    }
}

/// A compiled include list with its skip list.
pub struct Matcher {
    include: GlobSet,
    skip: GlobSet,
}

impl Matcher {
    pub fn new(include: &[String], skip: &[String], global_skip: &[String]) -> Result<Self, String> {
        let all_skip: Vec<String> = skip.iter().chain(global_skip).cloned().collect();
        Ok(Self { include: set(include)?, skip: set(&all_skip)? })
    }

    pub fn matches(&self, file: &str) -> bool {
        self.include.is_match(file) && !self.skip.is_match(file)
    }
}

fn set(globs: &[String]) -> Result<GlobSet, String> {
    let mut b = GlobSetBuilder::new();
    for g in globs {
        b.add(Glob::new(g).map_err(|e| format!("{FILE}: bad glob `{g}`: {e}"))?);
    }
    b.build().map_err(|e| format!("{FILE}: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_unknown_key_is_an_error_not_a_silent_default() {
        let e = Config::parse("[size]\nmax_line = 10\nfiles = []\n").unwrap_err();
        assert!(e.contains("max_line"), "{e}");
    }

    #[test]
    fn a_missing_section_means_the_gate_is_off() {
        let c = Config::parse("[size]\nmax_lines = 10\nfiles = [\"**/*.rs\"]\n").unwrap();
        assert!(c.size.is_some() && c.paths.is_none() && c.chars.is_empty() && c.ratchet.is_none());
        assert_eq!(c.allow_dir, ".groundskeep");
    }

    #[test]
    fn a_double_star_glob_matches_at_the_root_too() {
        let m = Matcher::new(&["**/*.md".to_owned()], &["docs/old/**".to_owned()], &[]).unwrap();
        assert!(m.matches("README.md") && m.matches("docs/a.md"));
        assert!(!m.matches("docs/old/a.md"));
    }
}
