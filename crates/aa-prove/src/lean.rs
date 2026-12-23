use std::collections::BTreeSet;
use std::fmt::{self, Write};

use aa_core::{Arch, Contract};

use super::program::parse;
use super::prove::{SMALL_ALIGNS, execute, on_big_stack, outputs};
use super::setup::{inputs, layout};
use super::state::Stop;
use super::term::{Bit, Cmp, Node, Shift, T, Terms};

const HEADER: &str = "import Std.Tactic.BVDecide\n\nset_option maxRecDepth 1000000\nset_option maxHeartbeats 0\n";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Certificate {
    pub text: String,
    pub theorems: usize,
    pub cases: usize,
}

#[derive(Clone, Copy)]
struct Atom<'a>(&'a Terms, T);

impl fmt::Display for Atom<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self(t, x) = *self;
        match t.node(x) {
            Node::Const(v) => write!(f, "({v}#{})", t.width(x)),
            Node::Var(id) => write!(f, "x{id}"),
            Node::Float(..) => write!(f, "f{}", x.id()),
            _ => write!(f, "t{}", x.id()),
        }
    }
}

fn joined(out: &mut String, t: &Terms, xs: &[T], op: &str) -> fmt::Result {
    xs.iter().enumerate().try_for_each(|(i, &x)| write!(out, "{}{}", if i == 0 { "" } else { op }, Atom(t, x)))
}

fn definition(out: &mut String, t: &Terms, x: T) -> fmt::Result {
    let a = |y: T| Atom(t, y);
    let w = t.width(x);
    match t.node(x) {
        Node::Const(_) | Node::Var(_) | Node::Float(..) => write!(out, "{}", a(x)),
        Node::Add(s) => joined(out, t, t.kids(s), " + "),
        Node::Bits(Bit::And, s) => joined(out, t, t.kids(s), " &&& "),
        Node::Bits(Bit::Or, s) => joined(out, t, t.kids(s), " ||| "),
        Node::Bits(Bit::Xor, s) => joined(out, t, t.kids(s), " ^^^ "),
        Node::Mul(p, q) => write!(out, "{} * {}", a(p), a(q)),
        Node::Not(p) => write!(out, "~~~{}", a(p)),
        Node::Shift(Shift::Shl, p, s) => write!(out, "{} <<< {}", a(p), a(s)),
        Node::Shift(Shift::Lshr, p, s) => write!(out, "{} >>> {}", a(p), a(s)),
        Node::Shift(Shift::Ashr, p, s) => write!(out, "{}.sshiftRight' {}", a(p), a(s)),
        Node::Extract(p, lo) => write!(out, "{}.extractLsb' {lo} {w}", a(p)),
        Node::Concat(h, l) => write!(out, "{} ++ {}", a(h), a(l)),
        Node::Zext(p) => write!(out, "{}.setWidth {w}", a(p)),
        Node::Sext(p) => write!(out, "{}.signExtend {w}", a(p)),
        Node::Ite(c, p, q) => write!(out, "bif {}.getLsbD 0 then {} else {}", a(c), a(p), a(q)),
        Node::Cmp(Cmp::Eq, p, q) => write!(out, "BitVec.ofBool ({} == {})", a(p), a(q)),
        Node::Cmp(Cmp::Ult, p, q) => write!(out, "BitVec.ofBool ({}.ult {})", a(p), a(q)),
        Node::Cmp(Cmp::Slt, p, q) => write!(out, "BitVec.ofBool ({}.slt {})", a(p), a(q)),
    }
}

fn reachable(t: &Terms, roots: impl Iterator<Item = T>) -> BTreeSet<T> {
    let mut seen = BTreeSet::new();
    let mut stack: Vec<T> = roots.collect();
    while let Some(x) = stack.pop() {
        if seen.insert(x) {
            stack.extend(t.children(x));
        }
    }
    seen
}

fn equal(out: &mut String, t: &Terms, pairs: impl Iterator<Item = (T, T)>) -> fmt::Result {
    pairs
        .enumerate()
        .try_for_each(|(i, (x, y))| write!(out, "{}{} = {}", if i == 0 { "" } else { " ∧ " }, Atom(t, x), Atom(t, y)))
}

fn congruence(out: &mut String, t: &Terms, p: T, q: T) -> fmt::Result {
    let (Node::Float(o, xs), Node::Float(r, ys)) = (t.node(p), t.node(q)) else {
        return Ok(());
    };
    let (xs, ys) = (t.kids(xs), t.kids(ys));
    if o != r || xs.len() != ys.len() || xs.iter().zip(ys).any(|(&x, &y)| t.width(x) != t.width(y)) {
        return Ok(());
    }
    out.push('(');
    if o.commutes() && xs.len() >= 2 {
        out.push_str("((");
        equal(out, t, xs.iter().copied().zip(ys.iter().copied()))?;
        out.push_str(") ∨ (");
        let swapped =
            [(xs[0], ys[1]), (xs[1], ys[0])].into_iter().chain(xs.iter().copied().zip(ys.iter().copied()).skip(2));
        equal(out, t, swapped)?;
        out.push_str("))");
    } else {
        equal(out, t, xs.iter().copied().zip(ys.iter().copied()))?;
    }
    write!(out, " → {} = {}) → ", Atom(t, p), Atom(t, q))
}

fn theorem(out: &mut String, t: &Terms, (length, align): (usize, u64), pairs: &[(T, T)]) -> fmt::Result {
    let nodes = reachable(t, pairs.iter().flat_map(|&(x, y)| [x, y]));
    write!(out, "\ntheorem length_{length}_align_{align}")?;
    nodes.iter().try_for_each(|&x| match t.node(x) {
        Node::Var(id) => write!(out, " (x{id} : BitVec {})", t.width(x)),
        Node::Float(..) => write!(out, " (f{} : BitVec {})", x.id(), t.width(x)),
        _ => Ok(()),
    })?;
    out.push_str(" :\n");
    for &x in nodes.iter().filter(|&&x| !matches!(t.node(x), Node::Const(_) | Node::Var(_) | Node::Float(..))) {
        write!(out, "    let t{} := ", x.id())?;
        definition(out, t, x)?;
        out.push('\n');
    }
    out.push_str("    ");
    let floats = || nodes.iter().copied().filter(|&x| matches!(t.node(x), Node::Float(..)));
    for (i, p) in floats().enumerate() {
        for q in floats().skip(i + 1) {
            congruence(out, t, p, q)?;
        }
    }
    equal(out, t, pairs.iter().copied())?;
    out.push_str(" := by\n  intros\n  bv_decide\n");
    Ok(())
}

fn stopped(who: &str, s: Stop) -> String {
    match s {
        Stop::Fault { line, what } | Stop::Unsupported { line, what } => format!("{who} line {line}: {what}"),
        Stop::Limit => format!("{who} exceeded the step limit"),
    }
}

pub fn certificate(c: &Contract, arch: Arch, seed: &str, kernel: &str, bound: usize) -> Result<Certificate, String> {
    on_big_stack(|| build(c, arch, seed, kernel, bound)).and_then(|r| r)
}

fn build(c: &Contract, arch: Arch, seed: &str, kernel: &str, bound: usize) -> Result<Certificate, String> {
    let (sp, kp) = (parse(seed, arch), parse(kernel, arch));
    let mut cases = (0..=bound).flat_map(|l| SMALL_ALIGNS.iter().map(move |&a| (l, a)));
    cases.try_fold(Certificate { text: HEADER.to_owned(), theorems: 0, cases: 0 }, |mut cert, (length, align)| {
        let mut t = Terms::literal();
        let i = inputs(c, length, align, &mut t);
        let (kl, sl) = (layout(&i, &kp.rodata), layout(&i, &sp.rodata));
        let k = execute(arch, &kp, &i, &kl, &mut t).map_err(|e| stopped("kernel", e))?;
        let s = execute(arch, &sp, &i, &sl, &mut t).map_err(|e| stopped("seed", e))?;
        let (mut a, mut b) = (Vec::new(), Vec::new());
        outputs(c, &i, &s, &mut t, &mut a);
        outputs(c, &i, &k, &mut t, &mut b);
        let open: Vec<(T, T)> = a.into_iter().zip(b).filter(|(x, y)| x != y).collect();
        if open.iter().any(|&(x, y)| t.konst(x).is_some() && t.konst(y).is_some()) {
            return Err(format!("outputs differ at length {length}, alignment {align}"));
        }
        if !open.is_empty() {
            theorem(&mut cert.text, &t, (length, align), &open).map_err(|e| e.to_string())?;
            cert.theorems += 1;
        }
        cert.cases += 1;
        Ok(cert)
    })
}
