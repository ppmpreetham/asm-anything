use std::collections::{BTreeMap, BTreeSet};

use arrayvec::ArrayVec;

use aa_core::{Access as Perm, Arch, Contract, LenExpr, ParamKind};

use super::invariant::{Cols, PREDS, Pass, Samples};
use super::program::Program;
use super::prove::SMALL_ALIGNS;
use super::run::run_observed;
use super::setup::{Arg, Buffer, Inputs, MAX_PARAMS, initial, inputs, layout};
use super::state::SVE_LENGTHS;
use super::term::{Access, Bit, Cmp, T, Terms};

const LENGTH_LIMIT: u64 = 1 << 40;
const BASE_LOW: u64 = 1 << 32;
const BASE_HIGH: u64 = 1 << 44;
const SAMPLE_BOUND: usize = 40;
const BLOCK_LIMIT: usize = 1024;
const RICH_BLOCK_LIMIT: usize = 4096;
const SAMPLE_LIMIT: usize = 1 << 14;
#[derive(Debug, Clone, Copy)]
pub struct Bound {
    base: T,
    len: T,
    writable: bool,
}

pub struct Open<'a> {
    pub inputs: Inputs<'a>,
    pub bounds: ArrayVec<Bound, MAX_PARAMS>,
    pub assume: T,
}

pub fn cols(arch: Arch, ints: usize, vl: usize, pass: Pass) -> Cols {
    let preds = if arch == Arch::Aarch64 { PREDS } else { 0 };
    let negs = if pass == Pass::Quick { 0 } else { regs(arch) };
    Cols { regs: regs(arch), ints, preds, negs, vl, pass }
}

pub fn regs(arch: Arch) -> usize {
    match arch {
        Arch::X86_64 => 16,
        Arch::Aarch64 => 32,
    }
}

pub fn ule(t: &mut Terms, a: T, b: T) -> T {
    let gt = t.cmp(Cmp::Ult, b, a);
    t.not(gt)
}

fn length_var(c: &Contract, t: &mut Terms, i: usize) -> Option<T> {
    c.params
        .iter()
        .any(|p| matches!(p.kind, ParamKind::Buffer { len: LenExpr::Param { index, .. }, .. } if index == i))
        .then(|| t.var(64))
}

fn bytes_of(t: &mut Terms, len: LenExpr, size: u64, lengths: &[Option<T>]) -> Option<T> {
    match len {
        LenExpr::Const(k) => Some(t.c(u64::try_from(k).ok()? * size, 64)),
        LenExpr::Param { index, mul, div: 1 } => {
            let k = t.c(u64::try_from(mul).ok()? * size, 64);
            Some(t.mul((*lengths.get(index)?)?, k))
        }
        LenExpr::Param { .. } => None,
    }
}

pub fn open_inputs<'a>(c: &'a Contract, t: &mut Terms) -> Option<Open<'a>> {
    let lengths: ArrayVec<Option<T>, MAX_PARAMS> = (0..c.params.len()).map(|i| length_var(c, t, i)).collect();
    let limit = t.c(LENGTH_LIMIT, 64);
    let (low, high) = (t.c(BASE_LOW, 64), t.c(BASE_HIGH, 64));
    let mut assume = t.c(1, 1);
    for &n in lengths.iter().flatten() {
        let fact = ule(t, n, limit);
        assume = t.bits(Bit::And, assume, fact);
    }
    let mut i = Inputs { vl: SVE_LENGTHS[0], ..Inputs::default() };
    let mut bounds = ArrayVec::new();
    for (k, p) in c.params.iter().enumerate() {
        match (p.kind, lengths[k]) {
            (ParamKind::Buffer { elem, access, len }, _) => {
                let base = t.var(64);
                let (above, below) = (ule(t, low, base), ule(t, base, high));
                let inside = t.bits(Bit::And, above, below);
                assume = t.bits(Bit::And, assume, inside);
                let len = bytes_of(t, len, u64::try_from(elem.size()).ok()?, &lengths)?;
                let writable = access != Perm::Ro;
                i.args.push(Arg::Buffer(i.buffers.len()));
                i.buffers.push(Buffer { param: k, base: 0, len: 0, writable, first: None });
                bounds.push(Bound { base, len, writable });
                i.ints.push(base);
            }
            (_, Some(n)) => {
                i.args.push(Arg::Value(n));
                i.ints.push(n);
            }
            _ => {
                let v = t.var(64);
                i.args.push(Arg::Value(v));
                if c.kernel_type(p).is_float() {
                    let mut lanes = [v; 16];
                    lanes.iter_mut().for_each(|b| *b = t.var(8));
                    i.floats.push(lanes);
                } else {
                    i.ints.push(v);
                }
            }
        }
    }
    Some(Open { inputs: i, bounds, assume })
}

fn products(limits: &[u64], block: usize, cap: usize) -> impl Iterator<Item = usize> + '_ {
    let small =
        move || limits.iter().filter_map(|&k| usize::try_from(k).ok()).filter(move |&k| (2..=block).contains(&k));
    let pairs = small().flat_map(move |a| small().filter(move |&b| b >= a && a * b >= 64).map(move |b| a * b));
    pairs.filter(move |&n| block > BLOCK_LIMIT && 2 * n < cap).flat_map(|n| [n - 1, n + 1, 2 * n + 1])
}

fn lengths(limits: &[u64], (block, cap): (usize, usize)) -> Vec<(usize, u64)> {
    let small = (0..=SAMPLE_BOUND).flat_map(|l| SMALL_ALIGNS.iter().map(move |&a| (l, a)));
    let blocks = limits
        .iter()
        .filter_map(|&k| usize::try_from(k).ok())
        .filter(|&k| (16..=block).contains(&k))
        .flat_map(|k| [k - 1, k, k + 1, 2 * k + 1])
        .chain(products(limits, block, cap))
        .collect::<BTreeSet<usize>>()
        .into_iter()
        .flat_map(|l| [(l, 0), (l, 1)]);
    small.chain(blocks).filter(|&(l, _)| l <= cap).collect()
}

pub fn samples(
    c: &Contract,
    arch: Arch,
    p: &Program,
    heads: &BTreeSet<usize>,
    (limits, vl, pass): (&[u64], usize, Pass),
) -> BTreeMap<usize, Samples> {
    let reach =
        if pass == Pass::Quick { (BLOCK_LIMIT, c.max_len.max(SAMPLE_BOUND)) } else { (RICH_BLOCK_LIMIT, SAMPLE_LIMIT) };
    let mut out: BTreeMap<usize, Samples> = BTreeMap::new();
    let (mut pcs, mut seen): (Vec<usize>, Vec<Option<u64>>) = (Vec::new(), Vec::new());
    for (length, align) in lengths(limits, reach) {
        let mut t = Terms::default();
        let i = Inputs { vl, ..inputs(c, length, align, &mut t) };
        let ints: ArrayVec<Option<u64>, MAX_PARAMS> = i.ints.iter().map(|&v| t.konst(v)).collect();
        let regions = layout(&i, &p.rodata);
        let init = initial(arch, &i, &regions, &p.rodata, &mut t);
        let cols = cols(arch, ints.len(), vl, pass);
        let width = cols.width();
        pcs.clear();
        seen.clear();
        let finished = run_observed(p, arch, &init, &mut t, |s, t| {
            if heads.contains(&s.pc) {
                pcs.push(s.pc);
                let regs = s.gpr[..cols.regs].iter().map(|&g| t.konst(g));
                let preds = s.pred[..cols.preds].iter().map(|&q| t.konst(q));
                let negs = s.gpr[..cols.negs].iter().map(|&g| t.konst(g).map(u64::wrapping_neg));
                seen.extend(regs.chain(ints.iter().copied()).chain(preds).chain(negs));
            }
        });
        if finished.is_ok() {
            for (&pc, row) in pcs.iter().zip(seen.chunks(width)) {
                let at = out.entry(pc).or_insert_with(|| Samples { width, cells: Vec::new() });
                at.cells.extend_from_slice(row);
            }
        }
    }
    out
}

pub fn inside(t: &mut Terms, a: Access, b: &Bound) -> Option<T> {
    if a.write && !b.writable {
        return None;
    }
    let size = t.c(a.size, 64);
    let end = t.add(a.addr, size);
    let hi = t.add(b.base, b.len);
    let (x, y, z) = (ule(t, b.base, a.addr), ule(t, a.addr, hi), ule(t, end, hi));
    let low = t.bits(Bit::And, x, y);
    Some(t.bits(Bit::And, low, z))
}
