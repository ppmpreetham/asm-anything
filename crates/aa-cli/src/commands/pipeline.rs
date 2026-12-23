use std::path::Path;

use aa_asm::Output;
use aa_core::Abi;
use aa_exec::{Report, assemble_all, compile_intrinsics, expand_all};
use miette::{IntoDiagnostic, Result, bail, miette};

use crate::unit::Unit;

pub const BENCH_LENGTHS: [usize; 3] = [64, 4096, 65536];

pub fn show(r: &Report) {
    r.passes.iter().for_each(|p| println!("  {:<24} {}/{}", p.variant, p.ok, p.total));
    r.skipped.iter().for_each(|v| println!("  {v:<24} skipped: this CPU lacks the features"));
    r.fails.iter().take(20).for_each(|f| println!("  FAIL case {} {}: {}", f.case, f.variant, f.what));
    if let Some(crash) = &r.crash {
        println!("  CRASH {crash}");
    }
}

pub fn record(name: &str, count: usize, seed: u64) -> Result<()> {
    let u = Unit::open(name)?;
    u.session().build_reference()?.record(count, seed)?;
    println!("recorded {count} cases of `{}` into {}", u.contract().function, u.paths().cases().display());
    Ok(())
}

pub fn lint(name: &str) -> Result<()> {
    let u = Unit::open(name)?;
    let (texts, mut problems) = expand_all(u.contract(), u.paths())?;
    problems.extend(assemble_all(&texts)?);
    problems.extend(compile_intrinsics(u.contract(), u.paths())?);
    problems.iter().for_each(|p| println!("{p}"));
    if !problems.is_empty() {
        bail!("{} problem(s)", problems.len());
    }
    println!("{} variant/ABI pairs expand, lint and assemble cleanly", texts.len());
    Ok(())
}

pub fn expand(file: &Path, abi: &str, symbol: &str, typed: bool) -> Result<()> {
    let abi: Abi = abi.parse().map_err(|_| {
        miette!("unknown ABI `{abi}`; one of sysv-elf, sysv-macho, sysv-coff, a64-elf, a64-macho, a64-coff")
    })?;
    let src = std::fs::read_to_string(file).into_diagnostic()?;
    print!("{}", aa_asm::expand(&src, abi, symbol, if typed { Output::Typed } else { Output::Asm })?);
    Ok(())
}

pub fn check(name: &str) -> Result<()> {
    let u = Unit::open(name)?;
    let report = u.session().build()?.recorded()?.check()?;
    show(&report);
    if !report.clean() {
        bail!("variants disagree with the recording");
    }
    Ok(())
}

pub fn fuzz(name: &str, count: usize, seed: u64) -> Result<()> {
    let u = Unit::open(name)?;
    let report = u.session().build()?.recorded()?.fuzz(count, seed)?;
    show(&report);
    if !report.clean() {
        bail!("variants disagree with the original on fresh inputs");
    }
    Ok(())
}

pub fn speedups(r: Report) -> Vec<(String, f64)> {
    let base = r.ns("ref").unwrap_or(f64::NAN);
    r.bench.into_iter().filter(|b| b.variant != "ref").map(|b| (b.variant, base / b.ns)).collect()
}

pub fn bench(name: &str, ms: f64) -> Result<()> {
    let u = Unit::open(name)?;
    let s = u.session().build()?.recorded()?;
    for len in BENCH_LENGTHS {
        let r = s.bench(len, 32, ms)?;
        println!("length {len}: ref {:.0} ns/sweep", r.ns("ref").unwrap_or(f64::NAN));
        speedups(r).iter().for_each(|(v, x)| println!("  {v:<24} {x:.2}x"));
    }
    Ok(())
}

pub fn verify(name: &str) -> Result<()> {
    let u = Unit::open(name)?;
    let report = super::verify::run(&u)?;
    let problems = super::verify::policy(u.contract(), &report);
    if !problems.is_empty() {
        bail!("verification policy `{:?}` not met", u.contract().verify.mode);
    }
    Ok(())
}
