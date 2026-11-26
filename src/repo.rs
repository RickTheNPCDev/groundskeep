//! The one place that asks git. Every gate sees the repo through this.

use std::collections::BTreeSet;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

pub struct Repo {
    pub root: PathBuf,
    /// Every file in the working tree that git tracks or would track (untracked but not
    /// ignored), relative to the root, with `/` separators. Deleted files are left out.
    pub files: Vec<String>,
    /// `files` plus every folder that holds one of them.
    pub existing: BTreeSet<String>,
}

fn git(root: &Path, args: &[&str]) -> Result<std::process::Output, String> {
    Command::new("git")
        .arg("-C")
        .arg(root)
        .args(args)
        .output()
        .map_err(|e| format!("could not run git: {e}"))
}

fn git_ok(root: &Path, args: &[&str]) -> Result<Vec<u8>, String> {
    let out = git(root, args)?;
    if !out.status.success() {
        return Err(format!("git {} failed: {}", args.join(" "), String::from_utf8_lossy(&out.stderr).trim()));
    }
    Ok(out.stdout)
}

impl Repo {
    pub fn open(dir: &Path) -> Result<Self, String> {
        let top = git_ok(dir, &["rev-parse", "--show-toplevel"]).map_err(|_| format!("{} is not inside a git repository", dir.display()))?;
        let root = PathBuf::from(String::from_utf8_lossy(&top).trim());
        let listed = git_ok(&root, &["ls-files", "-z", "--cached", "--others", "--exclude-standard"])?;
        let mut seen = BTreeSet::new();
        let mut files = Vec::new();
        for raw in listed.split(|b| *b == 0).filter(|s| !s.is_empty()) {
            let f = String::from_utf8_lossy(raw).into_owned();
            if root.join(&f).is_file() && seen.insert(f.clone()) {
                files.push(f);
            }
        }
        files.sort();
        let existing = with_folders(&files);
        Ok(Self { root, files, existing })
    }

    /// The text of a file, or `None` when it is not UTF-8 text (a binary, an image).
    pub fn read(&self, file: &str) -> Option<String> {
        let bytes = std::fs::read(self.root.join(file)).ok()?;
        if bytes.iter().take(8192).any(|b| *b == 0) {
            return None;
        }
        String::from_utf8(bytes).ok()
    }

    /// The subset of `paths` that the repo's ignore rules ignore. A path need not exist.
    ///
    /// Each path is also asked with a trailing `/`: a folder-only rule (`dist/`) matches a
    /// missing path only in that form, so without it a build output counts as "not ignored" on
    /// a fresh checkout and as ignored on a machine that has built it.
    pub fn ignored(&self, paths: &BTreeSet<String>) -> Result<BTreeSet<String>, String> {
        if paths.is_empty() {
            return Ok(BTreeSet::new());
        }
        let mut child = Command::new("git")
            .arg("-C")
            .arg(&self.root)
            .args(["check-ignore", "--no-index", "--stdin", "-z"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| format!("could not run git: {e}"))?;
        let mut input = Vec::new();
        for p in paths {
            input.extend_from_slice(p.as_bytes());
            input.push(0);
            if !p.ends_with('/') {
                input.extend_from_slice(p.as_bytes());
                input.extend_from_slice(b"/\0");
            }
        }
        child.stdin.take().expect("stdin is piped").write_all(&input).map_err(|e| format!("could not write to git: {e}"))?;
        let out = child.wait_with_output().map_err(|e| format!("git check-ignore: {e}"))?;
        // Exit 1 means "none of them is ignored".
        if !matches!(out.status.code(), Some(0 | 1)) {
            return Err("git check-ignore failed".to_owned());
        }
        Ok(out
            .stdout
            .split(|b| *b == 0)
            .filter(|s| !s.is_empty())
            .map(|s| {
                let s = String::from_utf8_lossy(s).into_owned();
                match s.strip_suffix('/') {
                    Some(dir) if !paths.contains(&s) => dir.to_owned(),
                    _ => s,
                }
            })
            .collect())
    }

    /// Does `rev` name a commit here?
    pub fn has_rev(&self, rev: &str) -> bool {
        git(&self.root, &["rev-parse", "--verify", "--quiet", &format!("{rev}^{{commit}}")]).is_ok_and(|o| o.status.success())
    }

    /// The text of `path` at `rev`, or `None` when the file is not there at that commit.
    pub fn show(&self, rev: &str, path: &str) -> Option<String> {
        let out = git(&self.root, &["show", &format!("{rev}:{path}")]).ok()?;
        out.status.success().then(|| String::from_utf8_lossy(&out.stdout).into_owned())
    }

    /// The oldest commit of `base..HEAD` that added `path`, if one did.
    pub fn first_adder(&self, base: &str, path: &str) -> Option<String> {
        let out = git_ok(&self.root, &["log", "--diff-filter=A", "--format=%H", &format!("{base}..HEAD"), "--", path]).ok()?;
        String::from_utf8_lossy(&out).lines().last().map(str::to_owned)
    }

    /// The values of every `<key>:` trailer in the commits of `base..HEAD`.
    pub fn trailers(&self, base: &str, key: &str) -> Result<Vec<String>, String> {
        let fmt = format!("--format=%(trailers:key={key},valueonly,separator=%x00)%x00");
        let out = git_ok(&self.root, &["log", &fmt, &format!("{base}..HEAD")])?;
        Ok(out
            .split(|b| *b == 0)
            .map(|s| String::from_utf8_lossy(s).trim().to_owned())
            .filter(|s| !s.is_empty())
            .collect())
    }
}

/// Every file, and every folder that holds one.
pub fn with_folders(files: &[String]) -> BTreeSet<String> {
    let mut set = BTreeSet::new();
    for f in files {
        let mut p = f.as_str();
        set.insert(p.to_owned());
        while let Some(i) = p.rfind('/') {
            p = &p[..i];
            if !set.insert(p.to_owned()) {
                break;
            }
        }
    }
    set
}

/// `a/b/../c/./d` as `a/c/d`. `None` when the path climbs above the root.
pub fn normalize(path: &str) -> Option<String> {
    let mut parts: Vec<&str> = Vec::new();
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            p => parts.push(p),
        }
    }
    Some(parts.join("/"))
}

/// The folder of a repo file (`""` for a file at the root).
pub fn folder_of(file: &str) -> &str {
    file.rfind('/').map_or("", |i| &file[..i])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalize_resolves_dots_and_refuses_to_climb_out() {
        assert_eq!(normalize("a/b/../c/./d").as_deref(), Some("a/c/d"));
        assert_eq!(normalize("./x/").as_deref(), Some("x"));
        assert_eq!(normalize("../x"), None);
    }

    #[test]
    fn folders_of_every_file_exist() {
        let set = with_folders(&["a/b/c.md".to_owned(), "a/d.md".to_owned()]);
        assert!(set.contains("a") && set.contains("a/b") && set.contains("a/b/c.md"));
        assert!(!set.contains("b"));
    }
}
