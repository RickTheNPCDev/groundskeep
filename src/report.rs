//! What a gate reports, and how it is printed.
//!
//! The text form is written for the reader that acts on it, often an agent: one line with the
//! place and the problem, one line that starts with `fix:` and says what to do.

use serde::Serialize;

/// One problem a gate found.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct Finding {
    pub gate: &'static str,
    pub file: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub line: Option<usize>,
    pub message: String,
    pub fix: String,
}

impl Finding {
    pub fn new(gate: &'static str, file: impl Into<String>, line: Option<usize>, message: impl Into<String>, fix: impl Into<String>) -> Self {
        Self { gate, file: file.into(), line, message: message.into(), fix: fix.into() }
    }
}

/// Whether a gate ran, and why not when it did not.
#[derive(Debug, Clone, Serialize)]
pub struct GateRun {
    pub gate: &'static str,
    pub ran: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    pub findings: usize,
}

#[derive(Debug, Serialize)]
pub struct Report {
    pub gates: Vec<GateRun>,
    pub findings: Vec<Finding>,
}

impl Report {
    pub fn text(&self) -> String {
        let mut out = String::new();
        for f in &self.findings {
            match f.line {
                Some(l) => out.push_str(&format!("{}:{}: {}: {}\n", f.file, l, f.gate, f.message)),
                None => out.push_str(&format!("{}: {}: {}\n", f.file, f.gate, f.message)),
            }
            out.push_str(&format!("  fix: {}\n", f.fix));
        }
        let ran: Vec<String> = self
            .gates
            .iter()
            .map(|g| match (&g.note, g.ran) {
                (Some(n), false) => format!("{} (skipped: {n})", g.gate),
                (_, false) => format!("{} (skipped)", g.gate),
                (_, true) if g.findings > 0 => format!("{} ({})", g.gate, g.findings),
                _ => format!("{} (ok)", g.gate),
            })
            .collect();
        let verdict = match self.findings.len() {
            0 => "no findings".to_owned(),
            1 => "1 finding".to_owned(),
            n => format!("{n} findings"),
        };
        out.push_str(&format!("groundskeep: {verdict}. Gates: {}.\n", ran.join(", ")));
        if self.gates.iter().all(|g| !g.ran) {
            out.push_str("groundskeep: no gate ran. Add a gate section to groundskeep.toml (`groundskeep init` writes one).\n");
        }
        out
    }

    pub fn json(&self) -> String {
        serde_json::to_string_pretty(self).expect("a report serializes")
    }
}
