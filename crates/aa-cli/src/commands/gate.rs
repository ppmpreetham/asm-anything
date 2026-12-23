use aa_core::{Contract, FUZZ_CASES, FUZZ_CASES_VERIFIED, Variant, VerifyMode, host_abi};
use aa_exec::{Ready, Report, Session, assemble_all, compile_intrinsics, expand_all};
use miette::{IntoDiagnostic, Result, bail};
use serde::{Deserialize, Serialize};

use super::pipeline::{BENCH_LENGTHS, show, speedups};
use crate::unit::Unit;

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct GateRecord {
    pub passed: bool,
    pub fingerprint: String,
    pub order: Vec<String>,
    pub speedups: Vec<(String, f64)>,
    pub problems: Vec<String>,
    pub notes: Vec<String>,
}

pub fn run(name: &str, bench: bool) -> Result<GateRecord> {
    let u = Unit::open(name)?;
    let c = u.contract();
    let mut g = GateRecord { fingerprint: u.fingerprint().to_owned(), ..GateRecord::default() };
    step("lint + assemble every ABI");
    let (texts, problems) = expand_all(c, u.paths())?;
    g.problems.extend(problems);
    g.problems.extend(assemble_all(&texts)?);
    g.problems.extend(compile_intrinsics(c, u.paths())?);
    if g.problems.is_empty() {
        match u.session().build().and_then(Session::recorded) {
            Ok(s) => behavior(c, &s, bench, &mut g)?,
            Err(e) => g.problems.push(format!("{e:?}")),
        }
    }
    if c.verify.mode != VerifyMode::Off {
        step("formal verification");
        let report = super::verify::run(&u)?;
        g.problems.extend(super::verify::policy(c, &report));
    }
    g.passed = g.problems.is_empty();
    std::fs::write(u.paths().gate(), serde_json::to_string_pretty(&g).into_diagnostic()?).into_diagnostic()?;
    g.notes.iter().for_each(|n| println!("note: {n}"));
    g.problems.iter().for_each(|p| println!("problem: {p}"));
    if !g.passed {
        bail!("gate failed for `{name}` ({} problem(s))", g.problems.len());
    }
    println!("gate passed for `{name}`; enable it with: asm-anything enable {name}");
    Ok(g)
}

fn step(what: &str) {
    println!("== {what}");
}

fn behavior(c: &Contract, s: &Session<'_, Ready>, bench: bool, g: &mut GateRecord) -> Result<()> {
    step("replay recorded cases (guard pages, canaries, callee-saved and vzeroupper checks)");
    let checked = s.check()?;
    show(&checked);
    collect(&checked, "check", g);
    step("fuzz against the live original");
    let count = if c.verify.mode == VerifyMode::Off { FUZZ_CASES } else { FUZZ_CASES_VERIFIED };
    let fuzzed = s.fuzz(count, 0x5eed)?;
    show(&fuzzed);
    collect(&fuzzed, "fuzz", g);
    if bench && g.problems.is_empty() {
        speed(c, s, g)?;
    }
    g.order = order(c, &g.speedups);
    let host = host_abi().map(aa_core::Abi::arch);
    g.notes.extend(c.variants().filter(|v| Some(v.target().arch()) != host).map(|v| {
        format!(
            "{} was assembled, linted{} but not executed on this host: run the gate on {} too",
            v.label(),
            if c.verify.mode == VerifyMode::Off { "" } else { " and verified" },
            v.target().arch()
        )
    }));
    g.notes.extend(
        checked
            .skipped
            .iter()
            .map(|v| format!("{v} not executed: this CPU lacks its features (use Intel SDE or other hardware)")),
    );
    Ok(())
}

fn collect(r: &Report, phase: &str, g: &mut GateRecord) {
    g.problems.extend(r.crash.iter().map(|c| format!("{phase}: {c}")));
    g.problems.extend(
        r.passes
            .iter()
            .filter(|p| p.ok != p.total)
            .map(|p| format!("{phase}: {} matched {}/{}", p.variant, p.ok, p.total)),
    );
}

fn speed(c: &Contract, s: &Session<'_, Ready>, g: &mut GateRecord) -> Result<()> {
    step("benchmark against the original");
    let mut runs =
        BENCH_LENGTHS.iter().map(|&len| s.bench(len, 32, 300.0).map(speedups)).collect::<Result<Vec<_>>>()?;
    let mut geomean = if runs.is_empty() { Vec::new() } else { runs.remove(0) };
    for (v, x) in &mut geomean {
        let others = runs.iter().filter_map(|r| r.iter().find(|(w, _)| w == v).map(|(_, y)| y.ln()));
        let (sum, n) = others.fold((x.ln(), 1u32), |(sum, n), y| (sum + y, n + 1));
        *x = (sum / f64::from(n)).exp();
    }
    geomean.iter().for_each(|(v, x)| println!("  {v:<24} {x:.2}x (geomean over lengths {BENCH_LENGTHS:?})"));
    g.problems.extend(geomean.iter().filter(|(_, x)| *x < c.min_speedup).map(|(v, x)| {
        format!(
            "bench: {v} is {x:.2}x the original, below min_speedup {:.2}: speed it up or drop it from the unit",
            c.min_speedup
        )
    }));
    g.speedups = geomean;
    Ok(())
}

fn order(c: &Contract, measured: &[(String, f64)]) -> Vec<String> {
    let speed = |label: &str| measured.iter().find(|(m, _)| m == label).map(|&(_, x)| x);
    let rank = |v: &Variant| (std::cmp::Reverse(v.target()), matches!(v, Variant::Intrinsics(_)));
    let mut ranked: Vec<(Variant, String)> = c.variants().map(|v| (v, v.label())).collect();
    ranked.sort_by(|(va, la), (vb, lb)| match (speed(la), speed(lb)) {
        (Some(x), Some(y)) => y.total_cmp(&x),
        (x, y) => y.is_some().cmp(&x.is_some()).then_with(|| rank(va).cmp(&rank(vb))),
    });
    ranked.into_iter().map(|(_, label)| label).collect()
}
