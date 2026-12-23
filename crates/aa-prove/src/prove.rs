use std::fmt;

use aa_core::{Arch, Contract, Lang, ParamKind};
use serde::Serialize;

use super::canon::{Memo, canon};
use super::program::{Program, number};
use super::run::{Finished, merge, run};
use super::sat::{Decision, decide};
use super::setup::{Buffer, Inputs, callee_saved, initial, inputs, layout};
use super::state::{Region, SVE_LENGTHS, State, Stop};
use super::term::{T, Terms};
use super::witness::{adversarial, reported, witness};

pub const SMALL_ALIGNS: [u64; 6] = [0, 1, 3, 7, 15, 31];
const LARGE_ALIGNS: [u64; 1] = [13];
const MULTIPLES: [usize; 5] = [1, 16, 32, 64, 128];
const LARGE_CAP: usize = 16_384;
const LARGE_COUNT: usize = 32;
const PROVER_STACK: usize = 1 << 29;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ArgValue {
    Bytes(Vec<u8>),
    Value(u64),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Witness {
    pub length: usize,
    pub align: u64,
    pub args: Vec<ArgValue>,
    pub scalars: Vec<(String, u64)>,
    pub original: u64,
    pub kernel: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "result", rename_all = "kebab-case")]
pub enum Verdict {
    Proved { bound: usize, alignments: usize, boundary: Vec<usize>, vector_bits: Vec<usize> },
    Counterexample(Witness),
    Fault { length: usize, align: u64, line: usize, what: String },
    Abi { length: usize, align: u64, what: String },
    Unsupported { length: usize, align: u64, line: usize, what: String },
    Unknown { length: usize, align: u64, what: String },
}

impl fmt::Display for Verdict {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Proved { bound, alignments, boundary, vector_bits } => {
                write!(
                    f,
                    "proved for every length 0..={bound} at {alignments} alignments, plus boundary lengths {boundary:?}"
                )?;
                if vector_bits.is_empty() { Ok(()) } else { write!(f, ", at SVE vector lengths {vector_bits:?} bits") }
            }
            Self::Counterexample(w) => write!(
                f,
                "NOT equivalent at length {}, alignment {}: {}original gives {:#x}, kernel gives {:#x}",
                w.length,
                w.align,
                w.scalars.iter().fold(String::new(), |acc, (n, v)| acc + &format!("{n}={v:#x}, ")),
                w.original,
                w.kernel
            ),
            Self::Fault { length, align, line, what } => {
                write!(f, "memory fault at length {length}, alignment {align}, line {line}: {what}")
            }
            Self::Abi { length, align, what } => {
                write!(f, "ABI violation at length {length}, alignment {align}: {what}")
            }
            Self::Unsupported { length, align, line, what } => {
                write!(f, "cannot model line {line} (length {length}, alignment {align}): {what}")
            }
            Self::Unknown { length, align, what } => {
                write!(f, "undecided at length {length}, alignment {align}: {what}")
            }
        }
    }
}

pub fn plan(bound: usize, texts: &[&str]) -> Vec<(usize, u64)> {
    let mut imms: Vec<usize> = texts
        .iter()
        .flat_map(|t| t.split([',', ' ', '\t', '[', ']']))
        .filter_map(number)
        .filter_map(|n| usize::try_from(n).ok())
        .filter(|n| (16..=4096).contains(n))
        .collect();
    imms.sort_unstable();
    imms.dedup();
    let mut large: Vec<usize> = imms
        .iter()
        .flat_map(|&k| MULTIPLES.iter().map(move |&m| k * m))
        .flat_map(|n| [n - 1, n, n + 1])
        .filter(|&n| n > bound && n <= LARGE_CAP)
        .collect();
    large.sort_unstable();
    large.dedup();
    let step = if large.len() > LARGE_COUNT { large.len() / LARGE_COUNT + 1 } else { 1 };
    (0..=bound)
        .flat_map(|l| SMALL_ALIGNS.iter().map(move |&a| (l, a)))
        .chain(large.into_iter().step_by(step).flat_map(|l| LARGE_ALIGNS.iter().map(move |&a| (l, a))))
        .collect()
}

pub struct Run<'a> {
    finished: Vec<Finished<'a>>,
    initial: State<'a>,
}

pub fn execute<'a>(
    arch: Arch,
    p: &'a Program,
    i: &Inputs<'_>,
    regions: &'a [Region],
    t: &mut Terms,
) -> Result<Run<'a>, Stop> {
    let init = initial(arch, i, regions, &p.rodata, t);
    let finished = run(p, arch, &init, t)?;
    Ok(Run { finished, initial: init })
}

fn final_byte(t: &mut Terms, r: &Run<'_>, b: Buffer, k: u64) -> T {
    merge(t, &r.finished, |t, st| st.written(t, b.base + k).or_else(|| b.byte(k)).unwrap_or_else(|| t.c(0, 8)))
}

pub fn outputs(c: &Contract, i: &Inputs<'_>, r: &Run<'_>, t: &mut Terms, out: &mut Vec<T>) {
    let ret = c.ret.map(|s| {
        let bits = u8::try_from(s.size() * 8).unwrap_or(64);
        if s.is_float() {
            let v = merge(t, &r.finished, |t, st| super::simd::lanes(t, &st.vreg[0][..s.size()], s.size())[0]);
            t.canonical_nan(v)
        } else {
            merge(t, &r.finished, |t, st| t.extract(st.gpr[0], 0, bits))
        }
    });
    out.clear();
    out.extend(ret);
    for &b in i.buffers.iter().filter(|b| b.writable) {
        let size = match c.params[b.param].kind {
            ParamKind::Buffer { elem, .. } if elem.is_float() => u64::try_from(elem.size()).unwrap_or(1),
            _ => 1,
        };
        for start in (0..b.len).step_by(usize::try_from(size).unwrap_or(1)) {
            let mut lane = None;
            for k in (start..(start + size).min(b.len)).rev() {
                let low = final_byte(t, r, b, k);
                lane = Some(lane.map_or(low, |high| t.concat(high, low)));
            }
            out.extend(lane.map(|l| if size > 1 { t.canonical_nan(l) } else { l }));
        }
    }
}

fn abi(arch: Arch, lang: Lang, r: &Run<'_>) -> Option<String> {
    r.finished.iter().find_map(|f| {
        callee_saved(arch, lang)
            .iter()
            .find(|&&g| f.state.gpr[g] != r.initial.gpr[g])
            .map(|g| format!("register {} is not preserved", super::setup_names(arch, *g)))
            .or_else(|| {
                (arch == Arch::Aarch64 && lang != Lang::Go)
                    .then(|| (8..16).find(|&v| f.state.vreg[v][..8] != r.initial.vreg[v][..8]))
                    .flatten()
                    .map(|v| format!("d{v} is not preserved"))
            })
    })
}

pub fn on_big_stack<R: Send>(f: impl FnOnce() -> R + Send) -> Result<R, String> {
    std::thread::scope(|scope| {
        std::thread::Builder::new()
            .stack_size(PROVER_STACK)
            .spawn_scoped(scope, f)
            .map_err(|e| format!("cannot start the prover: {e}"))
            .and_then(|h| h.join().map_err(|_| "the prover panicked".to_owned()))
    })
}

pub fn prove(c: &Contract, arch: Arch, seed: &str, candidate: &str, bound: usize) -> Verdict {
    on_big_stack(|| prove_cases(c, arch, seed, candidate, bound)).unwrap_or_else(|what| Verdict::Unknown {
        length: 0,
        align: 0,
        what,
    })
}

fn prove_cases(c: &Contract, arch: Arch, seed: &str, candidate: &str, bound: usize) -> Verdict {
    let (sp, cp) = (super::program::parse(seed, arch), super::program::parse(candidate, arch));
    let cases = plan(bound, &[seed, candidate]);
    let scalable = [&sp, &cp].iter().any(|p| p.insns.iter().any(|i| super::sve::scalable(&i.mnemonic, &i.ops)));
    let lengths: &[usize] = if scalable { &SVE_LENGTHS } else { &SVE_LENGTHS[..1] };
    let (mut a, mut b, mut pairs, mut memo) = (Vec::new(), Vec::new(), Vec::new(), Memo::default());
    for (&(length, align), &vl) in cases.iter().flat_map(|c| lengths.iter().map(move |v| (c, v))) {
        let clock = std::time::Instant::now();
        let mut t = Terms::default();
        let mut i = inputs(c, length, align, &mut t);
        i.vl = vl;
        let stop = |s: Stop, who: &str| match s {
            Stop::Fault { line, what } => Verdict::Fault { length, align, line, what: format!("{who}: {what}") },
            Stop::Unsupported { line, what } => {
                Verdict::Unsupported { length, align, line, what: format!("{who}: {what}") }
            }
            Stop::Limit => Verdict::Unknown { length, align, what: format!("{who} exceeded the step limit") },
        };
        let (kl, sl) = (layout(&i, &cp.rodata), layout(&i, &sp.rodata));
        let cand = match execute(arch, &cp, &i, &kl, &mut t) {
            Ok(r) => r,
            Err(e) => return stop(e, "kernel"),
        };
        if let Some(what) = abi(arch, c.lang, &cand) {
            return Verdict::Abi { length, align, what };
        }
        let base = match execute(arch, &sp, &i, &sl, &mut t) {
            Ok(r) => r,
            Err(e) => return stop(e, "seed"),
        };
        outputs(c, &i, &base, &mut t, &mut a);
        outputs(c, &i, &cand, &mut t, &mut b);
        memo.clear();
        pairs.clear();
        pairs.extend(a.iter().zip(&b).map(|(&x, &y)| (canon(&mut t, x, &mut memo), canon(&mut t, y, &mut memo))));
        if std::env::var_os("AA_PROVE_TRACE").is_some() {
            let open = pairs.iter().filter(|(x, y)| x != y).count();
            eprintln!(
                "case length {length} align {align}: {} terms, {open} of {} outputs need SAT, {:?}",
                t.len(),
                pairs.len(),
                clock.elapsed()
            );
            if open > 0
                && align == 0
                && std::env::var("AA_PROVE_DUMP").ok().and_then(|v| v.parse().ok()) == Some(length)
            {
                pairs.iter().filter(|(x, y)| x != y).for_each(|(x, y)| {
                    eprintln!("  seed:   {}\n  kernel: {}", t.show(*x, 6), t.show(*y, 6));
                });
            }
        }
        let undecided = match decide(&t, &pairs) {
            Decision::Equal => continue,
            Decision::Differ(env) if pairs.iter().any(|(x, y)| t.eval(*x, &env) != t.eval(*y, &env)) => {
                return reported(c, witness(&t, &i, &env, &pairs, length, align));
            }
            Decision::Differ(_) => {
                "the SAT model does not replay; floating-point operations are opaque to SAT".to_owned()
            }
            Decision::Unknown(what) => what,
        };
        return adversarial(&t, &i, &pairs, length, align)
            .map_or(Verdict::Unknown { length, align, what: undecided }, |w| reported(c, w));
    }
    let mut boundary: Vec<usize> = cases.iter().map(|c| c.0).filter(|&l| l > bound).collect();
    boundary.dedup();
    let vector_bits = if scalable { lengths.iter().map(|v| v * 8).collect() } else { Vec::new() };
    Verdict::Proved { bound, alignments: SMALL_ALIGNS.len(), boundary, vector_bits }
}
