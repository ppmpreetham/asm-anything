use std::path::{Path, PathBuf};
use std::process::Command;

use aa_core::RUNNER_ENV;
use miette::Result;

use super::report::Report;
use super::tool::{Tool, run};

#[derive(Debug)]
pub enum Backend {
    Native(PathBuf),
    Go { dir: PathBuf, test: String },
}

#[derive(Debug, Clone, Copy)]
pub enum Mode {
    Record,
    Check,
    Live,
    Bench(f64),
}

impl Backend {
    pub fn run(&self, mode: Mode, file: &Path) -> Result<Report> {
        let (name, ms) = match mode {
            Mode::Record => ("record", 0.0),
            Mode::Check => ("check", 0.0),
            Mode::Live => ("live", 0.0),
            Mode::Bench(ms) => ("bench", ms),
        };
        let (tool, mut cmd) = match self {
            Self::Native(exe) => {
                let runner = std::env::var(RUNNER_ENV).unwrap_or_default();
                let mut words = runner.split_whitespace();
                let mut cmd = match words.next() {
                    Some(program) => {
                        let mut wrapped = Command::new(program);
                        wrapped.args(words).arg(exe);
                        wrapped
                    }
                    None => Command::new(exe),
                };
                cmd.arg(name).arg(file).arg(ms.to_string());
                (Tool::Clang, cmd)
            }
            Self::Go { dir, test } => {
                let mut cmd = Tool::Go.command();
                cmd.current_dir(dir).args(["test", "-count=1", "-v", "-run", &format!("^{test}$"), "."]);
                cmd.env("AA_MODE", name).env("AA_CASES", file).env("AA_MS", ms.to_string());
                (Tool::Go, cmd)
            }
        };
        let out = run(tool, &mut cmd)?;
        Ok(Report::parse(
            &String::from_utf8_lossy(&out.stdout),
            &String::from_utf8_lossy(&out.stderr),
            out.status.success(),
        ))
    }
}
