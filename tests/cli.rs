//! End to end: real git repos in a temp folder, the real binary.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

static N: AtomicUsize = AtomicUsize::new(0);

struct Sandbox {
    dir: PathBuf,
}

impl Sandbox {
    fn new(config: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("groundskeep-test-{}-{}", std::process::id(), N.fetch_add(1, Ordering::SeqCst)));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let s = Self { dir };
        s.git(&["init", "-q", "-b", "main"]);
        s.git(&["config", "user.name", "Test"]);
        s.git(&["config", "user.email", "test@example.invalid"]);
        s.git(&["config", "commit.gpgsign", "false"]);
        s.write("groundskeep.toml", config);
        s
    }

    fn write(&self, path: &str, text: &str) {
        let p = self.dir.join(path);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    }

    fn git(&self, args: &[&str]) -> String {
        let out = Command::new("git").arg("-C").arg(&self.dir).args(args).output().unwrap();
        assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
        String::from_utf8_lossy(&out.stdout).trim().to_owned()
    }

    fn commit(&self, message: &str) -> String {
        self.git(&["add", "-A"]);
        self.git(&["commit", "-q", "-m", message]);
        self.git(&["rev-parse", "HEAD"])
    }

    fn run(&self, args: &[&str]) -> (i32, String) {
        let out = Command::new(env!("CARGO_BIN_EXE_groundskeep")).arg("-C").arg(&self.dir).args(args).output().unwrap();
        let text = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
        (out.status.code().unwrap(), text)
    }
}

impl Drop for Sandbox {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn exists(p: &Path) -> bool {
    p.exists()
}

const PATHS: &str = "[paths]\nfiles = [\"**/*.md\", \"**/*.rs\"]\n";

#[test]
fn a_missing_path_fails_and_its_fix_passes() {
    let s = Sandbox::new(PATHS);
    s.write("src/main.rs", "// the config lives in src/config.rs\nfn main() {}\n");
    s.write("docs/guide.md", "Start at `src/main.rs`, then read [setup](setup.md).\n");
    let (code, out) = s.run(&[]);
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("src/main.rs:1: paths: `src/config.rs` does not exist"), "{out}");
    assert!(out.contains("docs/guide.md:1: paths: `./setup.md` does not exist"), "{out}");
    assert!(out.contains("  fix: "), "{out}");

    s.write("src/config.rs", "");
    s.write("docs/setup.md", "");
    let (code, out) = s.run(&[]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("no findings"), "{out}");
}

#[test]
fn an_ignored_path_is_local_by_design() {
    let s = Sandbox::new(PATHS);
    s.write(".gitignore", "dist/\n");
    s.write("src/a.rs", "");
    s.write("README.md", "The build writes to `dist/app.js` and reads src/a.rs.\n");
    let (code, out) = s.run(&[]);
    assert_eq!(code, 0, "{out}");
}

#[test]
fn baseline_then_ratchet_lets_the_list_only_shrink() {
    let s = Sandbox::new("[size]\nmax_lines = 3\nfiles = [\"**/*.rs\"]\n\n[ratchet]\n");
    s.write("big.rs", "a\nb\nc\nd\ne\n");
    let (code, out) = s.run(&[]);
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("big.rs: size: 5 non-blank lines, over the limit of 3"), "{out}");
    assert!(out.contains("ratchet (skipped: no base"), "{out}");

    let (code, out) = s.run(&["baseline"]);
    assert_eq!(code, 0, "{out}");
    assert!(std::fs::read_to_string(s.dir.join(".groundskeep/size.txt")).unwrap().contains("\n5 big.rs\n"));
    let (code, out) = s.run(&[]);
    assert_eq!(code, 0, "{out}");
    let base = s.commit("adopt groundskeep");

    // Growth fails the size gate.
    s.write("big.rs", "a\nb\nc\nd\ne\nf\n");
    let (code, out) = s.run(&["--base", &base]);
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("`big.rs` is allowed 5 and is now 6"), "{out}");

    // Raising the allowance in the list fails the ratchet, unless a commit says why.
    s.write(".groundskeep/size.txt", "6 big.rs\n");
    s.commit("grow big.rs");
    let (code, out) = s.run(&["--base", &base]);
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("ratchet: `big.rs` went from 5 to 6"), "{out}");
    s.git(&["commit", "-q", "--allow-empty", "-m", "explain\n\nRatchet-Raise: big.rs; the parser lands in the next change"]);
    let (code, out) = s.run(&["--base", &base]);
    assert_eq!(code, 0, "{out}");

    // A shrink asks for the lower number, and a fixed file asks for its line to go.
    s.write("big.rs", "a\nb\nc\nd\n");
    let (_, out) = s.run(&["--base", &base]);
    assert!(out.contains("lower the number on this line to 4"), "{out}");
    s.write("big.rs", "a\n");
    let (_, out) = s.run(&["--base", &base]);
    assert!(out.contains("delete this line"), "{out}");
}

#[test]
fn a_new_allowlist_is_compared_with_the_commit_that_added_it() {
    let s = Sandbox::new("[size]\nmax_lines = 1\nfiles = [\"**/*.rs\"]\n\n[ratchet]\n");
    let base = s.commit("start");
    s.write("big.rs", "a\nb\n");
    s.run(&["baseline"]);
    s.commit("adopt");
    let (code, out) = s.run(&["--base", &base]);
    assert_eq!(code, 0, "{out}");
    s.write("other.rs", "a\nb\nc\n");
    s.write(".groundskeep/size.txt", "2 big.rs\n3 other.rs\n");
    let (code, out) = s.run(&["--base", &base]);
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("`other.rs` is new since"), "{out}");
}

#[test]
fn chars_reports_each_line_with_the_rule_fix() {
    let s = Sandbox::new("[[chars]]\nid = \"em-dash\"\nfind = [\"\\u2014\"]\nfiles = [\"**/*.md\"]\nfix = \"use a colon\"\n");
    s.write("a.md", "fine\nnot \u{2014} fine\n");
    let (code, out) = s.run(&[]);
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("a.md:2: chars: em-dash:"), "{out}");
    assert!(out.contains("fix: use a colon"), "{out}");
}

#[test]
fn json_output_is_machine_readable() {
    let s = Sandbox::new(PATHS);
    s.write("src/main.rs", "");
    s.write("a.md", "see src/gone.rs\n");
    let (code, out) = s.run(&["--format", "json"]);
    assert_eq!(code, 1, "{out}");
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!(v["findings"][0]["gate"], "paths");
    assert_eq!(v["findings"][0]["line"], 1);
}

#[test]
fn init_writes_a_config_once_and_config_errors_exit_2() {
    let s = Sandbox::new("");
    std::fs::remove_file(s.dir.join("groundskeep.toml")).unwrap();
    s.write("src/lib.rs", "");
    let (code, out) = s.run(&["init"]);
    assert_eq!(code, 0, "{out}");
    assert!(exists(&s.dir.join("groundskeep.toml")));
    let (code, _) = s.run(&["init"]);
    assert_eq!(code, 2);
    let (code, _) = s.run(&[]);
    assert_ne!(code, 2, "the starter config must parse");

    s.write("groundskeep.toml", "[size]\nmax_line = 3\nfiles = []\n");
    let (code, out) = s.run(&[]);
    assert_eq!(code, 2, "{out}");
    assert!(out.contains("max_line"), "{out}");
}
