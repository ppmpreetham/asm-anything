use aa_asm::{Dialect, Output, Plan9, expand, from_plan9};
use aa_core::{Arch, Contract, Lang, MemoryProof, Target, Variant, VerifyMode};
use aa_exec::{elf, kernel_source, seed_source};
use aa_gen::{go_shims, go_stub};
use aa_prove::{Unbounded, Verdict, prove, unbounded};
use miette::{IntoDiagnostic, Result, miette};
use serde::Serialize;

use super::certify::{Lean, certify};
use super::replay::{Native, replay};
use crate::unit::Unit;

#[derive(Debug, Serialize)]
pub struct Entry {
    pub variant: String,
    #[serde(skip)]
    pub arch: Arch,
    pub verdict: Verdict,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unbounded: Option<Unbounded>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lean: Option<Lean>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub native: Option<Native>,
}

fn go_texts(c: &Contract, u: &Unit, t: Target) -> Result<(String, String)> {
    let arch = t.arch();
    let shims = go_shims(c, arch);
    let seed = std::fs::read_to_string(u.paths().seed(t)).into_diagnostic()?;
    let kernel = std::fs::read_to_string(u.paths().dir.join("go").join(go_stub(c, t).name)).into_diagnostic()?;
    let seed_cx = Plan9 { fp: shims.fp, epilogue: &shims.seed.epilogue };
    let kernel_cx = Plan9 { fp: shims.fp, epilogue: &shims.kernel.epilogue };
    Ok((
        shims.seed.prologue + &from_plan9(&seed, arch, Dialect::Listing, seed_cx)?,
        shims.kernel.prologue + &from_plan9(&kernel, arch, Dialect::Source, kernel_cx)?,
    ))
}

fn texts(c: &Contract, u: &Unit, v: Variant) -> Result<(String, String)> {
    let t = v.target();
    if c.lang == Lang::Go {
        return go_texts(c, u, t);
    }
    let abi = elf(t.arch());
    let seed = expand(&seed_source(u.paths(), t)?, abi, &Variant::Asm(t).symbol(&c.name), Output::Asm)?;
    let kernel = expand(&kernel_source(c, u.paths(), v)?, abi, &v.symbol(&c.name), Output::Asm)?;
    Ok((seed, kernel))
}

fn one(c: &Contract, u: &Unit, v: Variant) -> Entry {
    let arch = v.target().arch();
    let (verdict, safety, lean) = match texts(c, u, v) {
        Ok((seed, kernel)) => {
            let verdict = prove(c, arch, &seed, &kernel, c.verify.bound);
            let proved = matches!(verdict, Verdict::Proved { .. });
            let safety = proved.then(|| unbounded(c, arch, &kernel));
            let file = u.paths().verify_dir().join(format!("{}.lean", v.symbol(&c.name)));
            let lean = (c.verify.lean > 0 && proved).then(|| certify(c, arch, (&seed, &kernel), &file));
            (verdict, safety, lean)
        }
        Err(e) => (Verdict::Unsupported { length: 0, align: 0, line: 0, what: format!("{e}") }, None, None),
    };
    Entry { variant: v.label(), arch, verdict, unbounded: safety, lean, native: None }
}

fn show(e: &Entry) {
    println!("  {:<24} {}", e.variant, e.verdict);
    e.unbounded.iter().for_each(|s| println!("  {:<24} {s}", ""));
    e.lean.iter().for_each(|l| println!("  {:<24} {l}", ""));
}

pub fn run(u: &Unit) -> Result<Vec<Entry>> {
    let c = u.contract();
    std::fs::create_dir_all(u.paths().verify_dir()).into_diagnostic()?;
    let variants: Vec<Variant> = c.variants().collect();
    let mut report = std::thread::scope(|scope| {
        let workers: Vec<_> = variants.iter().map(|&v| scope.spawn(move || one(c, u, v))).collect();
        workers
            .into_iter()
            .map(|w| w.join().map_err(|_| miette!("a verifier thread panicked")))
            .collect::<Result<Vec<_>>>()
    })?;
    report.iter().for_each(show);
    replay(u, &mut report);
    let json = serde_json::to_string_pretty(&report).into_diagnostic()?;
    std::fs::write(u.paths().verify_dir().join("report.json"), json).into_diagnostic()?;
    Ok(report)
}

pub fn policy(c: &Contract, report: &[Entry]) -> Vec<String> {
    match c.verify.mode {
        VerifyMode::Required => report
            .iter()
            .filter_map(|e| match (&e.verdict, &e.lean, &e.unbounded) {
                (Verdict::Proved { .. }, Some(lean @ Lean::Failed { .. }), _) => {
                    Some(format!("verify: {} {lean}", e.variant))
                }
                (Verdict::Proved { .. }, _, Some(safety @ Unbounded::NotEstablished { .. }))
                    if c.verify.memory == MemoryProof::Unbounded =>
                {
                    Some(format!("verify: {} {safety}", e.variant))
                }
                (Verdict::Proved { .. }, ..) => None,
                (verdict, ..) => Some(format!("verify: {} {verdict}", e.variant)),
            })
            .collect(),
        VerifyMode::On | VerifyMode::Off => Vec::new(),
    }
}
