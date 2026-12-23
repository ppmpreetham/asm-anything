use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use aa_core::{Arch, Contract};
use arrayvec::ArrayVec;
use serde::Serialize;

use super::heap::Mem;
use super::invariant::{Cols, Inv, Pass, WIDTH, infer};
use super::lin::{DEEP_FUEL, FUEL};
use super::linear::{Scratch, entails};
use super::opened::{Open, cols, inside, open_inputs, samples};
use super::program::{Program, number, parse};
use super::prove::on_big_stack;
use super::segment::segment;
use super::setup::{Layout, initial, layout};
use super::state::{Flags, Kind, SVE_LENGTHS, State, Stop};
use super::sve::{scalable, whilelo};
use super::term::{Access, Bit, T, Terms};

const CHECK_BUDGET: usize = 4000;
const ROUND_LIMIT: usize = 40;
const PASSES: [(Pass, usize); 5] =
    [(Pass::Quick, FUEL), (Pass::Rich, FUEL), (Pass::Rich, DEEP_FUEL), (Pass::Wide, FUEL), (Pass::Wide, DEEP_FUEL)];

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "result", rename_all = "kebab-case")]
pub enum Unbounded {
    Proved { invariants: usize, loops: usize },
    NotEstablished { line: usize, what: String },
}

impl fmt::Display for Unbounded {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Proved { invariants, loops } => {
                write!(f, "memory-safe for every length up to 2^40 ({loops} loops, {invariants} inductive invariants)")
            }
            Self::NotEstablished { line, what } => {
                write!(f, "unbounded memory safety not established: line {line}: {what}")
            }
        }
    }
}

fn loop_heads(p: &Program) -> BTreeSet<usize> {
    p.insns
        .iter()
        .enumerate()
        .flat_map(|(i, insn)| insn.ops.iter().filter_map(move |o| p.labels.get(o).copied().filter(|&l| l <= i)))
        .collect()
}

#[derive(Debug)]
struct Budget {
    checks: usize,
    scratch: Scratch,
}

impl Budget {
    fn valid(&mut self, t: &Terms, assume: T, goal: T) -> bool {
        if self.checks == 0 {
            return false;
        }
        self.checks -= 1;
        entails(t, &mut self.scratch, assume, goal)
    }
}

fn vars(t: &mut Terms, s: &State, cols: Cols, ints: &[T]) -> ArrayVec<T, WIDTH> {
    let mut out: ArrayVec<T, WIDTH> =
        s.gpr[..cols.regs].iter().chain(ints).chain(&s.pred[..cols.preds]).copied().collect();
    out.extend(s.gpr[..cols.negs].iter().map(|&g| t.neg(g)));
    out
}

fn fixed(invs: &[Inv], col: usize) -> Option<u64> {
    invs.iter().find_map(|i| match *i {
        Inv::Const { x, c } if x == col => Some(c),
        _ => None,
    })
}

fn header_state<'a>(t: &mut Terms, base: &State<'a>, (pc, cols): (usize, Cols), invs: &[Inv]) -> State<'a> {
    let mut s = State { mem: Mem::default(), ..*base };
    for r in 0..s.gpr.len() {
        s.gpr[r] = match fixed(invs, r) {
            Some(c) => t.c(c, 64),
            None => t.var(64),
        };
    }
    for p in 0..cols.preds {
        let col = cols.pred(p);
        let tied = invs.iter().find_map(|i| match *i {
            Inv::While { p, x, y, e, lanes } if p == col => Some((x, y, e, lanes)),
            _ => None,
        });
        s.pred[p] = match (fixed(invs, col), tied) {
            (Some(c), _) => t.c(c, 64),
            (None, Some((x, y, e, lanes))) => whilelo(t, s.gpr[x], s.gpr[y], lanes, e, super::term::Cmp::Ult, true),
            (None, None) => t.var(64),
        };
    }
    s.vreg.iter_mut().for_each(|v| v.iter_mut().for_each(|b| *b = t.var(8)));
    s.flags = Flags::Unset;
    s.pc = pc;
    s
}

fn round(
    cx: &Cx<'_>,
    t: &mut Terms,
    budget: &mut Budget,
    invs: &mut BTreeMap<usize, Vec<Inv>>,
) -> Result<(bool, Vec<(T, Access)>), Stop> {
    let mut changed = false;
    let mut obligations = Vec::new();
    for start in std::iter::once(None).chain(cx.heads.iter().map(|&h| Some(h))) {
        let (state, assume) = match start {
            None => (*cx.entry, cx.open.assume),
            Some(h) => {
                let mine = invs.get(&h).map_or(&[][..], Vec::as_slice);
                let s = header_state(t, cx.entry, (h, cx.cols), mine);
                let vs = vars(t, &s, cx.cols, &cx.open.inputs.ints);
                let assume = mine.iter().fold(cx.open.assume, |acc, i| {
                    let fact = i.holds(t, &vs);
                    t.bits(Bit::And, acc, fact)
                });
                (s, assume)
            }
        };
        let seg = segment(cx.p, cx.arch, &state, t, cx.heads)?;
        for (path, a) in seg.accesses {
            let mut pre = t.bits(Bit::And, assume, path);
            if let Some(g) = a.guard {
                pre = t.bits(Bit::And, pre, g);
            }
            obligations.push((pre, a));
        }
        for (path, s) in seg.arrivals {
            let pre = t.bits(Bit::And, assume, path);
            let vs = vars(t, &s, cx.cols, &cx.open.inputs.ints);
            let list = invs.entry(s.pc).or_default();
            let one = t.c(1, 1);
            let together = list.iter().fold(one, |acc, i| {
                let g = i.holds(t, &vs);
                t.bits(Bit::And, acc, g)
            });
            if budget.valid(t, pre, together) {
                continue;
            }
            let before = list.len();
            list.retain(|i| {
                let g = i.holds(t, &vs);
                budget.valid(t, pre, g)
            });
            changed |= list.len() != before;
        }
    }
    Ok((changed, obligations))
}

struct Cx<'a> {
    p: &'a Program<'a>,
    arch: Arch,
    heads: &'a BTreeSet<usize>,
    cols: Cols,
    entry: &'a State<'a>,
    open: &'a Open<'a>,
}

fn check(c: &Contract, arch: Arch, kernel: &str) -> Unbounded {
    let p = parse(kernel, arch);
    let heads = loop_heads(&p);
    let sve = p.insns.iter().any(|i| scalable(&i.mnemonic, &i.ops));
    let mut limits: Vec<u64> = p
        .insns
        .iter()
        .flat_map(|i| i.ops.iter().filter_map(|o| number(o)))
        .filter_map(|n| u64::try_from(n).ok())
        .filter(|n| (2..1 << 20).contains(n))
        .collect();
    if sve {
        limits.extend(SVE_LENGTHS.iter().filter_map(|&v| u64::try_from(v).ok()));
    }
    limits.sort_unstable();
    limits.dedup();
    let mut first = None;
    for &vl in if sve { &SVE_LENGTHS[..] } else { &SVE_LENGTHS[..1] } {
        let mut verdict = Unbounded::NotEstablished { line: 0, what: String::new() };
        let mut settled = None;
        for (pass, fuel) in PASSES {
            if settled == Some(pass) {
                continue;
            }
            let (found, starved) = at_length(c, arch, (&p, &heads), &limits, (vl, pass, fuel));
            if std::env::var_os("AA_PROVE_TRACE").is_some() {
                eprintln!("unbounded {pass:?} pass at vl {vl} with fuel {fuel}: {found}");
            }
            let proved = matches!(found, Unbounded::Proved { .. });
            settled = (!starved).then_some(pass);
            verdict = found;
            if proved {
                break;
            }
        }
        match verdict {
            v @ Unbounded::Proved { .. } => first = first.or(Some(v)),
            v => return v,
        }
    }
    first.unwrap_or_else(exhausted)
}

fn at_length(
    c: &Contract,
    arch: Arch,
    (p, heads): (&Program, &BTreeSet<usize>),
    limits: &[u64],
    (vl, pass, fuel): (usize, Pass, usize),
) -> (Unbounded, bool) {
    let mut t = Terms::default();
    let Some(mut open) = open_inputs(c, &mut t) else {
        return (Unbounded::NotEstablished { line: 0, what: "a buffer length divides its parameter".into() }, false);
    };
    open.inputs.vl = vl;
    let cols = cols(arch, open.inputs.ints.len(), vl, pass);
    let sampled = samples(c, arch, p, heads, (limits, vl, pass));
    let mut invs: BTreeMap<usize, Vec<Inv>> =
        sampled.into_iter().map(|(pc, s)| (pc, infer(&s, cols, limits))).collect();
    let frame = super::frame::offsets(p, arch);
    if let Some(sp) = super::frame::register(arch) {
        for &h in heads {
            let list = invs.entry(h).or_default();
            let known = list.iter().any(|i| matches!(i, Inv::Const { x, .. } if *x == sp));
            if let (false, Some(&c)) = (known, frame.get(&h)) {
                list.push(Inv::Const { x: sp, c });
            }
        }
    }
    for &h in heads.iter().filter(|_| cols.rich()) {
        invs.entry(h).or_default().push(Inv::Never);
    }
    let regions: Layout =
        layout(&open.inputs, &p.rodata).into_iter().filter(|r| !matches!(r.kind, Kind::Buffer(_))).collect();
    let entry = State { open: true, ..initial(arch, &open.inputs, &regions, &p.rodata, &mut t) };
    let cx = Cx { p, arch, heads, cols, entry: &entry, open: &open };
    let stopped = |s: Stop| match s {
        Stop::Fault { line, what } | Stop::Unsupported { line, what } => Unbounded::NotEstablished { line, what },
        Stop::Limit => Unbounded::NotEstablished { line: 0, what: "a loop segment exceeded the step limit".into() },
    };
    let mut budget = Budget { checks: CHECK_BUDGET, scratch: Scratch::wrapping(cols.rich()).fueled(fuel) };
    for _ in 0..ROUND_LIMIT {
        match round(&cx, &mut t, &mut budget, &mut invs) {
            Err(_) if budget.checks == 0 => return (exhausted(), true),
            Err(s) => return (stopped(s), budget.scratch.starved()),
            Ok((true, _)) => {}
            Ok((false, obligations)) => {
                let failed = obligations.into_iter().find(|&(pre, a)| {
                    !open.bounds.iter().any(|b| inside(&mut t, a, b).is_some_and(|g| budget.valid(&t, pre, g)))
                });
                let verdict = match failed {
                    _ if budget.checks == 0 => exhausted(),
                    Some((_, a)) => Unbounded::NotEstablished {
                        line: a.line,
                        what: format!(
                            "this {} of {} bytes is not provably inside a buffer for every length",
                            if a.write { "write" } else { "read" },
                            a.size
                        ),
                    },
                    None => Unbounded::Proved { invariants: invs.values().map(Vec::len).sum(), loops: heads.len() },
                };
                return (verdict, budget.checks == 0 || budget.scratch.starved());
            }
        }
    }
    (exhausted(), true)
}

fn exhausted() -> Unbounded {
    Unbounded::NotEstablished { line: 0, what: "the invariant search exceeded its budget".into() }
}

pub fn unbounded(c: &Contract, arch: Arch, kernel: &str) -> Unbounded {
    on_big_stack(|| check(c, arch, kernel)).unwrap_or_else(|what| Unbounded::NotEstablished { line: 0, what })
}
