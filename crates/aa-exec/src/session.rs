use std::path::{Path, PathBuf};

use aa_core::{Contract, Lang, UnitPaths};
use miette::{IntoDiagnostic, Result, bail, miette};

use super::backend::{Backend, Mode};
use super::cases::{bench_inputs, inputs};
use super::context::{Context, Original};
use super::report::Report;
use super::{go, native};

#[derive(Debug)]
pub struct Fresh;

#[derive(Debug)]
pub struct Built {
    backend: Backend,
}

#[derive(Debug)]
pub struct Ready {
    backend: Backend,
    cases: PathBuf,
}

#[derive(Debug)]
pub struct Session<'a, S> {
    ctx: Context<'a>,
    state: S,
}

impl<'a> Session<'a, Fresh> {
    pub const fn new(root: &'a Path, paths: &'a UnitPaths, contract: &'a Contract, original: Original<'a>) -> Self {
        Self { ctx: Context { contract, paths, root, original }, state: Fresh }
    }

    pub fn build(self) -> Result<Session<'a, Built>> {
        self.compile(true)
    }

    pub fn build_reference(self) -> Result<Session<'a, Built>> {
        self.compile(false)
    }

    fn compile(self, with_variants: bool) -> Result<Session<'a, Built>> {
        std::fs::create_dir_all(self.ctx.paths.build()).into_diagnostic()?;
        let backend = match self.ctx.contract.lang {
            Lang::Go => go::build(&self.ctx)?,
            Lang::C | Lang::Cpp | Lang::Rust => Backend::Native(native::build(&self.ctx, with_variants)?),
        };
        Ok(self.map(|Fresh| Built { backend }))
    }
}

impl<'a, S> Session<'a, S> {
    fn map<T>(self, f: impl FnOnce(S) -> T) -> Session<'a, T> {
        Session { ctx: self.ctx, state: f(self.state) }
    }
}

impl<'a> Session<'a, Built> {
    pub fn record(self, count: usize, seed: u64) -> Result<Session<'a, Ready>> {
        let input = self.ctx.paths.build().join("inputs.aac");
        let lines = inputs(self.ctx.contract, count, seed);
        std::fs::write(&input, &lines).into_diagnostic()?;
        let report = self.state.backend.run(Mode::Record, &input)?;
        if let Some(crash) = report.crash {
            bail!("the original crashed while recording: {crash}");
        }
        if report.records.len() != count {
            bail!("recorded {} of {count} cases", report.records.len());
        }
        let header = format!("# fingerprint {}\n", self.ctx.original.fingerprint);
        let body = lines.lines().zip(&report.records).fold(header, |acc, (c, e)| acc + c + "\n" + e + "\n");
        let cases = self.ctx.paths.cases();
        std::fs::write(&cases, body).into_diagnostic()?;
        Ok(self.map(|b| Ready { backend: b.backend, cases }))
    }

    pub fn replay(&self, cases: &str) -> Result<Report> {
        let file = self.ctx.paths.build().join("replay.aac");
        std::fs::write(&file, cases).into_diagnostic()?;
        self.state.backend.run(Mode::Live, &file)
    }

    pub fn recorded(self) -> Result<Session<'a, Ready>> {
        let cases = self.ctx.paths.cases();
        let text = std::fs::read_to_string(&cases)
            .map_err(|_| miette!(help = "run `asm-anything record`", "no recording at {}", cases.display()))?;
        let stamp = text.lines().next().and_then(|l| l.strip_prefix("# fingerprint ")).unwrap_or("");
        if stamp != self.ctx.original.fingerprint {
            bail!(
                help = "run `asm-anything record` again",
                "the original `{}` changed since it was recorded",
                self.ctx.contract.function
            );
        }
        Ok(self.map(|b| Ready { backend: b.backend, cases }))
    }
}

impl Session<'_, Ready> {
    pub fn check(&self) -> Result<Report> {
        self.state.backend.run(Mode::Check, &self.state.cases)
    }

    pub fn fuzz(&self, count: usize, seed: u64) -> Result<Report> {
        let file = self.ctx.paths.build().join("fuzz.aac");
        std::fs::write(&file, inputs(self.ctx.contract, count, seed)).into_diagnostic()?;
        self.state.backend.run(Mode::Live, &file)
    }

    pub fn bench(&self, length: usize, count: usize, ms: f64) -> Result<Report> {
        let file = self.ctx.paths.build().join(format!("bench_{length}.aac"));
        std::fs::write(&file, bench_inputs(self.ctx.contract, length, count)).into_diagnostic()?;
        self.state.backend.run(Mode::Bench(ms), &file)
    }
}
