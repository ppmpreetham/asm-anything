use arrayvec::ArrayVec;

use super::relations::{equalities, gaps, signed};
use super::setup::MAX_PARAMS;
use super::sums::sums;
use super::sve::{while_value, whilelo};
use super::term::{Bit, Cmp, T, Terms};

const SCALES: [u64; 9] = [1, 2, 4, 8, 16, 32, 64, 128, 256];
const SMALL: u64 = 1 << 32;

pub const PREDS: usize = 16;
pub const WIDTH: usize = 64 + MAX_PARAMS + PREDS;
const NEGATIVE: u64 = 1 << 63;
const ESIZES: [usize; 4] = [1, 2, 4, 8];
pub const ALIGN: u32 = 6;
pub const LIN: usize = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pass {
    Quick,
    Rich,
    Wide,
}

#[derive(Debug, Clone, Copy)]
pub struct Cols {
    pub regs: usize,
    pub ints: usize,
    pub preds: usize,
    pub negs: usize,
    pub vl: usize,
    pub pass: Pass,
}

impl Cols {
    pub fn rich(self) -> bool {
        self.pass != Pass::Quick
    }

    pub const fn pred(self, p: usize) -> usize {
        self.regs + self.ints + p
    }

    pub const fn neg(self, r: usize) -> usize {
        self.pred(self.preds) + r
    }

    pub const fn width(self) -> usize {
        self.neg(self.negs)
    }

    pub const fn scalar(self, col: usize) -> bool {
        col < self.regs + self.ints || col >= self.neg(0)
    }
}

#[derive(Debug, Default)]
pub struct Samples {
    pub width: usize,
    pub cells: Vec<Option<u64>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Inv {
    Const { x: usize, c: u64 },
    Affine { x: usize, k: i64, y: usize, z: Option<usize>, w: Option<(usize, u64)>, c: u64 },
    Below { x: usize, k: u64, y: usize },
    Scaled { x: usize, k: u64, y: usize },
    Bounded { x: usize, c: u64 },
    Above { x: usize, c: u64 },
    While { p: usize, x: usize, y: usize, e: usize, lanes: usize },
    Lin { t: [(u8, i32); LIN], n: u8, c: i64 },
    Aligned { x: usize, bits: u32 },
    Gap { x: usize, y: usize, bits: u32 },
    Never,
}

fn signed_scales() -> impl Iterator<Item = i64> {
    SCALES.iter().filter_map(|&k| i64::try_from(k).ok()).flat_map(|k| [k, -k])
}

fn affine(r: &[u64], x: usize, k: i64, y: usize, z: Option<usize>, w: Option<(usize, u64)>) -> u64 {
    let base = z.map_or(0, |v| r[v]);
    let scaled = w.map_or(0, |(v, m)| r[v].wrapping_mul(m));
    r[x].wrapping_add(r[y].wrapping_mul(k.cast_unsigned())).wrapping_sub(base).wrapping_sub(scaled)
}

impl Inv {
    fn value(self, v: &[u64]) -> bool {
        match self {
            Self::Const { x, c } => v[x] == c,
            Self::Affine { x, k, y, z, w, c } => affine(v, x, k, y, z, w) == c,
            Self::Below { x, k, y } => v[x] <= v[y].wrapping_mul(k),
            Self::Scaled { x, k, y } => v[x].wrapping_mul(k) <= v[y],
            Self::Bounded { x, c } => v[x] <= c,
            Self::Above { x, c } => v[x] >= c,
            Self::While { p, x, y, e, lanes } => v[p] == while_value(v[x], v[y], lanes, e),
            Self::Lin { t, n, c } => {
                t[..usize::from(n)].iter().map(|&(x, k)| i128::from(k) * i128::from(v[usize::from(x)])).sum::<i128>()
                    <= i128::from(c)
            }
            Self::Aligned { x, bits } => v[x].trailing_zeros() >= bits,
            Self::Gap { x, y, bits } => v[x].wrapping_sub(v[y]).trailing_zeros() >= bits,
            Self::Never => false,
        }
    }

    pub fn holds(self, t: &mut Terms, vars: &[T]) -> T {
        let ule = |t: &mut Terms, a: T, b: T| {
            let gt = t.cmp(Cmp::Ult, b, a);
            t.not(gt)
        };
        let widen = |t: &mut Terms, i: usize, k: u64| t.shl_c(vars[i], k.trailing_zeros());
        match self {
            Self::Const { x, c } => {
                let k = t.c(c, 64);
                t.eq(vars[x], k)
            }
            Self::Affine { x, k, y, z, w, c } => {
                let shifted = t.shl_c(vars[y], k.unsigned_abs().trailing_zeros());
                let mut parts: ArrayVec<T, 4> = ArrayVec::new();
                parts.push(vars[x]);
                parts.push(if k < 0 { t.neg(shifted) } else { shifted });
                if let Some(z) = z {
                    parts.push(t.neg(vars[z]));
                }
                if let Some((w, m)) = w {
                    let scaled = t.shl_c(vars[w], m.trailing_zeros());
                    parts.push(t.neg(scaled));
                }
                let sum = t.add_n(&parts);
                let k = t.c(c, 64);
                t.eq(sum, k)
            }
            Self::Below { x, k, y } => {
                let (a, b) = (widen(t, x, 1), widen(t, y, k));
                ule(t, a, b)
            }
            Self::Scaled { x, k, y } => {
                let (a, b) = (widen(t, x, k), widen(t, y, 1));
                ule(t, a, b)
            }
            Self::Bounded { x, c } => {
                let k = t.c(c, 64);
                ule(t, vars[x], k)
            }
            Self::Above { x, c } => {
                let k = t.c(c, 64);
                ule(t, k, vars[x])
            }
            Self::While { p, x, y, e, lanes } => {
                let want = whilelo(t, vars[x], vars[y], lanes, e, Cmp::Ult, true);
                t.eq(vars[p], want)
            }
            Self::Never => t.c(0, 1),
            Self::Gap { x, y, bits } => {
                let d = t.sub(vars[x], vars[y]);
                let q = t.lshr_c(d, bits);
                let back = t.shl_c(q, bits);
                t.eq(back, d)
            }
            Self::Aligned { x, bits } => {
                let q = t.lshr_c(vars[x], bits);
                let back = t.shl_c(q, bits);
                t.eq(back, vars[x])
            }
            Self::Lin { t: terms, n, c } => linear(t, vars, &terms[..usize::from(n)], c),
        }
    }
}

fn scaled(t: &mut Terms, x: T, k: u32) -> T {
    if k.is_power_of_two() {
        t.shl_c(x, k.trailing_zeros())
    } else {
        let k = t.c(u64::from(k), 64);
        t.mul(x, k)
    }
}

fn linear(t: &mut Terms, vars: &[T], terms: &[(u8, i32)], c: i64) -> T {
    let zero = t.c(0, 64);
    let side = |t: &mut Terms, positive: bool| {
        terms.iter().filter(|&&(_, k)| (k > 0) == positive).fold(zero, |acc, &(x, k)| {
            let term = scaled(t, vars[usize::from(x)], k.unsigned_abs());
            t.add(acc, term)
        })
    };
    let (lhs, rhs) = (side(t, true), side(t, false));
    let slack = t.c(c.unsigned_abs(), 64);
    let (lhs, rhs) = if c < 0 { (t.add(lhs, slack), rhs) } else { (lhs, t.add(rhs, slack)) };
    let ule = |t: &mut Terms, a: T, b: T| {
        let gt = t.cmp(Cmp::Ult, b, a);
        t.not(gt)
    };
    let total = ule(t, lhs, rhs);
    terms.iter().filter(|&&(_, k)| k > 0).fold(total, |acc, &(x, k)| {
        let term = scaled(t, vars[usize::from(x)], k.unsigned_abs());
        let lead = ule(t, term, rhs);
        t.bits(Bit::And, acc, lead)
    })
}

fn subtrahends(inputs: &[usize]) -> impl Iterator<Item = (Option<usize>, Option<(usize, u64)>)> + '_ {
    let one = inputs.iter().map(|&z| (Some(z), None));
    let pairs = inputs.iter().flat_map(move |&z| inputs.iter().filter(move |&&w| w != z).map(move |&w| (z, w)));
    let two = pairs.flat_map(|(z, w)| SCALES.iter().map(move |&m| (Some(z), Some((w, m)))));
    std::iter::once((None, None)).chain(one).chain(two)
}

pub fn infer(samples: &Samples, cols: Cols, limits: &[u64]) -> Vec<Inv> {
    let (regs, scalar) = (cols.regs, cols.regs + cols.ints);
    let width = samples.width;
    if width == 0 || width > WIDTH || samples.cells.len() < width {
        return Vec::new();
    }
    let fits = |i: usize, v: Option<u64>| v.is_some_and(|v| i < cols.neg(0) || v < NEGATIVE);
    let ok: ArrayVec<bool, WIDTH> = (0..width).map(|i| samples.cells.chunks(width).all(|s| fits(i, s[i]))).collect();
    let flat: Vec<u64> =
        samples.cells.iter().zip(ok.iter().cycle()).map(|(v, &k)| if k { v.unwrap_or(0) } else { 0 }).collect();
    let (first, rows) = (&flat[..width], || flat.chunks(width));
    let varying: ArrayVec<usize, WIDTH> = (0..width).filter(|&i| ok[i] && rows().any(|r| r[i] != first[i])).collect();
    let inputs: ArrayVec<usize, WIDTH> = varying.iter().copied().filter(|&i| (regs..scalar).contains(&i)).collect();
    let preds = || (cols.pred(0)..cols.pred(cols.preds)).filter(move |&p| p < width);
    let mut out: Vec<Inv> = (0..regs)
        .chain(preds())
        .filter(|&i| ok[i] && !varying.contains(&i))
        .map(|x| Inv::Const { x, c: first[x] })
        .collect();
    let keeps = |inv: Inv| rows().all(|r| inv.value(r));
    for &x in varying.iter().filter(|&&x| x < regs) {
        for &y in varying.iter().filter(|&&y| y != x && y < scalar) {
            for k in signed_scales() {
                for (z, w) in subtrahends(&inputs)
                    .filter(|&(z, w)| [z, w.map(|p| p.0)].iter().flatten().all(|&v| v != x && v != y))
                {
                    let inv = Inv::Affine { x, k, y, z, w, c: affine(first, x, k, y, z, w) };
                    if keeps(inv) {
                        out.push(inv);
                    }
                }
            }
            out.extend(SCALES.iter().map(|&k| Inv::Below { x, k, y }).find(|&i| keeps(i)));
            out.extend(SCALES.iter().rev().map(|&k| Inv::Scaled { x, k, y }).find(|&i| keeps(i)));
        }
        for &z in inputs.iter().filter(|&&z| z != x) {
            let inv = Inv::Affine { x, k: 0, y: z, z: Some(z), w: None, c: affine(first, x, 0, z, Some(z), None) };
            if keeps(inv) {
                out.push(inv);
            }
        }
        let max = rows().map(|r| r[x]).max().unwrap_or(0);
        if max < SMALL {
            out.push(Inv::Bounded { x, c: max });
        }
        out.extend(limits.iter().copied().filter(|&c| c > max).map(|c| Inv::Bounded { x, c }));
        if cols.rich() {
            out.extend((1..=ALIGN).rev().map(|bits| Inv::Aligned { x, bits }).find(|&i| keeps(i)));
        }
        let min = rows().map(|r| r[x]).min().unwrap_or(0);
        if (1..SMALL).contains(&min) {
            out.push(Inv::Above { x, c: min });
        }
        if cols.rich() && min >= NEGATIVE {
            out.push(Inv::Above { x, c: NEGATIVE });
        }
    }
    for &x in varying.iter().filter(|&&x| x >= cols.neg(0)) {
        let (lo, hi) = rows().fold((u64::MAX, 0), |(lo, hi), r| (lo.min(r[x]), hi.max(r[x])));
        out.extend(
            [(hi < SMALL).then_some(Inv::Bounded { x, c: hi }), (lo >= 1).then_some(Inv::Above { x, c: lo })]
                .into_iter()
                .flatten(),
        );
        out.extend((1..=ALIGN).rev().map(|bits| Inv::Aligned { x, bits }).find(|&i| keeps(i)));
    }
    if cols.pass == Pass::Wide {
        gaps(&varying, regs, &keeps, &mut out);
    }
    for p in preds().filter(|p| varying.contains(p)) {
        for e in ESIZES {
            let lanes = cols.vl / e;
            let pairs = (0..regs).flat_map(|x| (0..scalar).map(move |y| (x, y)));
            out.extend(pairs.map(|(x, y)| Inv::While { p, x, y, e, lanes }).filter(|&i| keeps(i)));
        }
    }
    if cols.rich() {
        sums(&flat, width, cols, &varying, &mut out);
        equalities(&flat, width, signed(cols, &varying, &flat), &mut out);
    }
    out.sort_unstable();
    out.dedup();
    out
}
