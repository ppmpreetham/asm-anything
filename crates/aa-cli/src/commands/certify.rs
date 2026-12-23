use std::fmt;
use std::path::Path;

use aa_core::{Arch, Contract};
use aa_exec::{Tool, run};
use aa_prove::certificate;
use serde::Serialize;

#[derive(Debug, Serialize)]
#[serde(tag = "lean", rename_all = "kebab-case")]
pub enum Lean {
    Checked { lengths: usize, cases: usize, theorems: usize },
    Failed { why: String },
}

impl fmt::Display for Lean {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Checked { lengths, cases, theorems } => write!(
                f,
                "Lean checked lengths 0..={lengths}: {theorems} bv_decide theorems, {} cases identical term for term",
                cases - theorems
            ),
            Self::Failed { why } => write!(f, "Lean certificate failed: {why}"),
        }
    }
}

pub fn certify(c: &Contract, arch: Arch, texts: (&str, &str), file: &Path) -> Lean {
    let lengths = c.verify.lean;
    let checked = certificate(c, arch, texts.0, texts.1, lengths).and_then(|cert| {
        std::fs::write(file, &cert.text).map_err(|e| format!("cannot write {}: {e}", file.display()))?;
        let out = run(Tool::Lean, Tool::Lean.command().arg(file)).map_err(|e| format!("{e}"))?;
        if out.status.success() {
            return Ok(Lean::Checked { lengths, cases: cert.cases, theorems: cert.theorems });
        }
        let (stdout, stderr) = (String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
        let lines = stdout.lines().chain(stderr.lines()).filter(|l| !l.trim().is_empty()).take(6);
        let why = lines.fold(String::new(), |acc, l| if acc.is_empty() { l.to_owned() } else { acc + " | " + l });
        Err(if why.is_empty() { format!("lean exited with {}", out.status) } else { why })
    });
    checked.unwrap_or_else(|why| Lean::Failed { why })
}
