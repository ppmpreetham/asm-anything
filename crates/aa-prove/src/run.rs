use aa_core::Arch;

use super::program::Program;
use super::state::{Flags, State, Stop};
use super::term::{Bit, Node, T, Terms};
use super::x86::Next;

pub const STEP_LIMIT: usize = 4_000_000;
pub const PATH_LIMIT: usize = 64;

#[derive(Debug)]
pub struct Finished<'a> {
    pub path: T,
    pub state: State<'a>,
}

pub fn step<'a>(arch: Arch, s: &mut State, t: &mut Terms, p: &Program<'a>) -> Result<Next<'a>, Stop> {
    let insn = p
        .insns
        .get(s.pc)
        .ok_or(Stop::Unsupported { line: 0, what: "execution ran past the end of the kernel".into() })?;
    match arch {
        Arch::X86_64 => super::x86::step(s, t, insn, &p.data_labels),
        Arch::Aarch64 => super::a64::step(s, t, insn, &p.data_labels),
    }
}

pub fn target(p: &Program, label: &str, line: usize) -> Result<usize, Stop> {
    p.labels
        .get(label)
        .copied()
        .ok_or_else(|| Stop::Unsupported { line, what: format!("jump to `{label}` outside the kernel") })
}

type Live<'a> = (T, State<'a>);

fn lone(xs: &[T], ys: &[T]) -> Option<T> {
    let mut only = xs.iter().copied().filter(|x| !ys.contains(x));
    match (only.next(), only.next()) {
        (Some(x), None) => Some(x),
        _ => None,
    }
}

fn sibling(t: &mut Terms, p: T, q: T) -> Option<(T, T)> {
    if t.node(q) == Node::Not(p) || t.node(p) == Node::Not(q) {
        return Some((t.c(1, 1), p));
    }
    let (Node::Bits(Bit::And, xs), Node::Bits(Bit::And, ys)) = (t.node(p), t.node(q)) else {
        return None;
    };
    let c = lone(t.kids(xs), t.kids(ys))?;
    let n = lone(t.kids(ys), t.kids(xs))?;
    if t.node(n) != Node::Not(c) {
        return None;
    }
    let one = t.c(1, 1);
    let path = (0..xs.len()).fold(one, |acc, i| match t.kid(xs, i) {
        x if x == c => acc,
        x => t.bits(Bit::And, acc, x),
    });
    Some((path, c))
}

fn join<'a>(t: &mut Terms, (p, a): &Live<'a>, (q, b): &Live<'a>) -> Option<Live<'a>> {
    let (path, guard) = sibling(t, *p, *q).unwrap_or_else(|| (t.bits(Bit::Or, *p, *q), *p));
    let mem = t.join_mem(a.mem, b.mem, move |t, x, y| t.ite(guard, x, y))?;
    let mut pick = |x: T, y: T| if x == y { x } else { t.ite(guard, x, y) };
    let mut s = State { mem, ..*a };
    s.gpr.iter_mut().zip(&b.gpr).for_each(|(x, &y)| *x = pick(*x, y));
    s.vreg.iter_mut().zip(&b.vreg).for_each(|(r, o)| r.iter_mut().zip(o).for_each(|(x, &y)| *x = pick(*x, y)));
    s.pred.iter_mut().zip(&b.pred).for_each(|(x, &y)| *x = pick(*x, y));
    s.flags = match (a.flags, b.flags) {
        (Flags::Sub { a: x, b: y }, Flags::Sub { a: u, b: v }) => Flags::Sub { a: pick(x, u), b: pick(y, v) },
        (Flags::Add { a: x, r: y }, Flags::Add { a: u, r: v }) => Flags::Add { a: pick(x, u), r: pick(y, v) },
        (Flags::Logic { r: x }, Flags::Logic { r: u }) => Flags::Logic { r: pick(x, u) },
        (Flags::Bits { z: x, c: y }, Flags::Bits { z: u, c: v }) => Flags::Bits { z: pick(x, u), c: pick(y, v) },
        (Flags::Pred { n: x, z: y, c: w }, Flags::Pred { n: u, z: v, c: q }) => {
            Flags::Pred { n: pick(x, u), z: pick(y, v), c: pick(w, q) }
        }
        _ => Flags::Unset,
    };
    Some((path, s))
}

fn gather<'a>(t: &mut Terms, live: &mut Vec<Live<'a>>) -> Live<'a> {
    let k = live.iter().enumerate().min_by_key(|(_, (_, s))| s.pc).map_or(0, |(k, _)| k);
    let mut cur = live.swap_remove(k);
    let mut kept = Vec::new();
    while let Some(j) = live.iter().position(|(_, o)| o.pc == cur.1.pc) {
        let other = live.swap_remove(j);
        match join(t, &cur, &other) {
            Some(joined) => cur = joined,
            None => kept.push(other),
        }
    }
    live.extend(kept);
    cur
}

pub fn run<'a>(p: &Program, arch: Arch, init: &State<'a>, t: &mut Terms) -> Result<Vec<Finished<'a>>, Stop> {
    run_observed(p, arch, init, t, |_, _| {})
}

pub fn run_observed<'a>(
    p: &Program,
    arch: Arch,
    init: &State<'a>,
    t: &mut Terms,
    mut observe: impl FnMut(&State, &Terms),
) -> Result<Vec<Finished<'a>>, Stop> {
    let truth = t.c(1, 1);
    let mut live = vec![(truth, *init)];
    let mut done = Vec::new();
    let mut total = 0usize;
    while !live.is_empty() {
        let (path, mut s) = gather(t, &mut live);
        total += 1;
        if total > STEP_LIMIT {
            return Err(Stop::Limit);
        }
        observe(&s, t);
        let at = p.insns.get(s.pc).map_or(0, |i| i.line);
        match step(arch, &mut s, t, p)? {
            Next::Fall => s.pc += 1,
            Next::Jump(l) => s.pc = target(p, l, at)?,
            Next::Ret => {
                done.push(Finished { path, state: s });
                continue;
            }
            Next::Branch(c, l) => match t.konst(c) {
                Some(1) => s.pc = target(p, l, at)?,
                Some(_) => s.pc += 1,
                None => {
                    if live.len() + done.len() + 2 > PATH_LIMIT {
                        return Err(Stop::Unsupported {
                            line: at,
                            what: format!("more than {PATH_LIMIT} data-dependent paths"),
                        });
                    }
                    let mut taken = s;
                    taken.pc = target(p, l, at)?;
                    live.push((t.bits(Bit::And, path, c), taken));
                    let nc = t.not(c);
                    s.pc += 1;
                    live.push((t.bits(Bit::And, path, nc), s));
                    continue;
                }
            },
        }
        live.push((path, s));
    }
    Ok(done)
}

pub fn merge(t: &mut Terms, finished: &[Finished<'_>], value: impl Fn(&mut Terms, &State<'_>) -> T) -> T {
    let mut iter = finished.iter().rev();
    let last = iter.next().map(|f| value(t, &f.state));
    iter.fold(last.unwrap_or_else(|| t.c(0, 1)), |acc, f| {
        let v = value(t, &f.state);
        t.ite(f.path, v, acc)
    })
}
