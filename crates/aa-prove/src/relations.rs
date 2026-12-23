use arrayvec::ArrayVec;

use super::invariant::{ALIGN, Cols, Inv};
use super::sums::{SPAN, lin, nullspace};

pub fn equalities(rows: &[u64], width: usize, columns: impl Iterator<Item = usize>, out: &mut Vec<Inv>) {
    let cols: ArrayVec<usize, SPAN> = columns.take(SPAN).collect();
    let Some(first) = rows.chunks(width).next() else {
        return;
    };
    let shifted =
        rows.chunks(width).skip(1).map(|r| cols.iter().map(|&c| i128::from(r[c]) - i128::from(first[c])).collect());
    for v in nullspace(shifted, cols.len()) {
        if v.iter().filter(|&&k| k != 0).count() < 2 {
            continue;
        }
        let terms = || cols.iter().copied().zip(v.iter().copied());
        let Some(c) = terms().try_fold(0i128, |acc, (col, k)| acc.checked_add(k.checked_mul(i128::from(first[col]))?))
        else {
            continue;
        };
        out.extend(lin(terms(), c));
        out.extend(lin(terms().map(|(col, k)| (col, -k)), -c));
    }
}

pub fn gaps(varying: &[usize], regs: usize, keeps: &impl Fn(Inv) -> bool, out: &mut Vec<Inv>) {
    let registers = || varying.iter().copied().filter(|&x| x < regs);
    let aligned = |x: usize, bits: u32| keeps(Inv::Aligned { x, bits });
    for x in registers() {
        for y in registers().filter(|&y| y > x) {
            let fresh = (1..=ALIGN)
                .rev()
                .find(|&bits| keeps(Inv::Gap { x, y, bits }) && !(aligned(x, bits) && aligned(y, bits)));
            out.extend(fresh.map(|bits| Inv::Gap { x, y, bits }));
        }
    }
}

pub fn signed<'a>(cols: Cols, varying: &'a [usize], rows: &'a [u64]) -> impl Iterator<Item = usize> + 'a {
    let high = |c: usize| rows.get(c).is_some_and(|&v| v >= 1 << 63);
    let paired = move |c: usize| cols.negs > 0 && varying.contains(&cols.neg(c));
    varying.iter().copied().filter(move |&c| {
        if c < cols.regs {
            !(paired(c) && high(c))
        } else if c >= cols.neg(0) {
            high(c - cols.neg(0))
        } else {
            cols.scalar(c)
        }
    })
}
