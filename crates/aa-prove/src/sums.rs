use arrayvec::ArrayVec;

use super::invariant::{Cols, Inv, LIN, Pass, WIDTH};

const SLACK: i128 = 64;
const KEEP: usize = 2;
const POWERS: [i128; 6] = [2, 4, 8, 16, 32, 64];
const MOVING: usize = 8;
pub const SPAN: usize = 32;
const STEPS: usize = 64;
const CANDIDATES: usize = 16;
const FREQUENT: usize = 4;

type Vector = ArrayVec<i128, SPAN>;

fn gcd(mut a: i128, mut b: i128) -> i128 {
    while b != 0 {
        (a, b) = (b, a % b);
    }
    a.abs()
}

fn normalize(v: &mut Vector) -> bool {
    let g = v.iter().fold(0, |g, &x| gcd(g, x));
    if g == 0 {
        return false;
    }
    let sign = if v.iter().find(|&&x| x != 0).is_some_and(|&x| x < 0) { -1 } else { 1 };
    v.iter_mut().for_each(|x| *x = *x / g * sign);
    true
}

fn reduce(row: &mut Vector, basis: &[(usize, Vector)]) -> Option<()> {
    for (p, b) in basis {
        let (f, g) = (row[*p], b[*p]);
        if f != 0 {
            for (x, &y) in row.iter_mut().zip(b) {
                *x = x.checked_mul(g)?.checked_sub(y.checked_mul(f)?)?;
            }
            normalize(row);
        }
    }
    Some(())
}

pub fn nullspace(steps: impl IntoIterator<Item = Vector>, m: usize) -> ArrayVec<Vector, SPAN> {
    let mut basis: ArrayVec<(usize, Vector), SPAN> = ArrayVec::new();
    for mut row in steps {
        if reduce(&mut row, &basis).is_none() || !normalize(&mut row) {
            continue;
        }
        let Some(p) = row.iter().position(|&x| x != 0) else { continue };
        if basis.try_push((p, row)).is_err() {
            break;
        }
    }
    for i in 0..basis.len() {
        let pivot: ArrayVec<(usize, Vector), 1> =
            std::iter::once((basis[i].0, basis[i].1.iter().copied().collect())).collect();
        for j in (0..basis.len()).filter(|&j| j != i) {
            if reduce(&mut basis[j].1, &pivot).is_none() {
                return ArrayVec::new();
            }
        }
    }
    let pivots: ArrayVec<usize, SPAN> = basis.iter().map(|(p, _)| *p).collect();
    let Some(lcm) = basis.iter().try_fold(1i128, |l, (p, b)| l.checked_mul(b[*p].abs() / gcd(l, b[*p]))) else {
        return ArrayVec::new();
    };
    let mut out = ArrayVec::new();
    for free in (0..m).filter(|c| !pivots.contains(c)) {
        let mut v: Vector = (0..m).map(|c| if c == free { lcm } else { 0 }).collect();
        for (p, b) in &basis {
            v[*p] = -b[free] * (lcm / b[*p]);
        }
        if normalize(&mut v) {
            out.push(v);
        }
    }
    out
}

fn subsets(s: &[usize], most: usize) -> impl Iterator<Item = [Option<usize>; 3]> + '_ {
    let n = s.len();
    let none = std::iter::once([None, None, None]);
    let some = (0..n)
        .flat_map(move |a| (a + 1..=n).flat_map(move |b| (b + 1..=n + 1).map(move |d| (a, b, d))))
        .filter(move |&(_, b, d)| d == n + 1 || (b < n && d < n))
        .map(move |(a, b, d)| [Some(s[a]), s.get(b).copied(), s.get(d).copied()]);
    none.chain(some).filter(move |m| m.iter().flatten().count() <= most)
}

type Step = ArrayVec<i128, CANDIDATES>;

fn steps(rows: &[u64], width: usize, (lo, hi): (usize, usize), cand: &[usize]) -> ArrayVec<(Step, usize), STEPS> {
    let mut out: ArrayVec<(Step, usize), STEPS> = ArrayVec::new();
    let next = rows.chunks(width).skip(1);
    for (a, b) in rows.chunks(width).zip(next).filter(|(a, b)| a[lo..hi] == b[lo..hi]) {
        let step: Step = cand.iter().map(|&c| i128::from(b[c]) - i128::from(a[c])).collect();
        match out.iter_mut().find(|(s, _)| *s == step) {
            Some((_, n)) => *n += 1,
            None if step.iter().any(|&x| x != 0) => {
                let _ = out.try_push((step, 1));
            }
            None => {}
        }
    }
    out
}

pub fn lin(terms: impl Iterator<Item = (usize, i128)>, c: i128) -> Option<Inv> {
    let mut t = [(0u8, 0i32); LIN];
    let mut n = 0u8;
    for (col, k) in terms.filter(|&(_, k)| k != 0) {
        *t.get_mut(usize::from(n))? = (u8::try_from(col).ok()?, i32::try_from(k).ok()?);
        n += 1;
    }
    Some(Inv::Lin { t, n, c: i64::try_from(c).ok()? })
}

fn bound(rows: &[u64], width: usize, combo: &[(usize, i128)], minus: &[(usize, i128)]) -> Option<(i128, i128)> {
    let mut range = (i128::MAX, i128::MIN);
    for r in rows.chunks(width) {
        let e = combo.iter().chain(minus).map(|&(c, k)| k * i128::from(r[c])).sum::<i128>();
        range = (range.0.min(e), range.1.max(e));
        if range.1 >= SLACK {
            return None;
        }
    }
    (range.1 > -SLACK).then_some(range)
}

fn best(rows: &[u64], width: usize, combo: &[(usize, i128)], (stay, most): (&[usize], usize), out: &mut Vec<Inv>) {
    let mut scales: ArrayVec<i128, { 2 * (MOVING + POWERS.len()) }> = ArrayVec::new();
    scales.extend([1, -1]);
    let extra = if most < 3 { &POWERS[..] } else { &[][..] };
    combo.iter().map(|&(_, k)| k.abs()).chain(extra.iter().copied()).filter(|&k| k > 1).for_each(|k| {
        if !scales.contains(&k) && scales.try_push(k).is_ok() {
            let _ = scales.try_push(-k);
        }
    });
    let mut kept: ArrayVec<((i128, usize), Inv), KEEP> = ArrayVec::new();
    for set in subsets(stay, most) {
        let cols: ArrayVec<usize, 3> = set.iter().flatten().copied().collect();
        let choices = scales.len().pow(u32::try_from(cols.len()).unwrap_or(0));
        for pick in 0..choices {
            let minus: ArrayVec<(usize, i128), 3> = cols
                .iter()
                .enumerate()
                .map(|(i, &c)| (c, -scales[pick / scales.len().pow(u32::try_from(i).unwrap_or(0)) % scales.len()]))
                .collect();
            let Some((lo, hi)) = bound(rows, width, combo, &minus) else { continue };
            let Some(inv) = lin(combo.iter().chain(&minus).copied(), hi) else { continue };
            let spread = (hi - lo, cols.len());
            match kept.iter().position(|&(s, _)| spread < s) {
                Some(i) => {
                    kept.truncate(KEEP - 1);
                    kept.insert(i, (spread, inv));
                }
                None if !kept.is_full() => kept.push((spread, inv)),
                None => {}
            }
        }
    }
    out.extend(kept.into_iter().map(|(_, inv)| inv));
}

pub fn sums(rows: &[u64], width: usize, cols: Cols, varying: &[usize], out: &mut Vec<Inv>) {
    let inputs = (cols.regs, cols.regs + cols.ints);
    let negated = |c: usize| c < cols.regs && cols.negs > 0 && varying.contains(&cols.neg(c));
    let register = |c: usize| (c < cols.regs || c >= cols.neg(0)) && !negated(c);
    let cand: ArrayVec<usize, CANDIDATES> = varying.iter().copied().filter(|&c| register(c)).take(CANDIDATES).collect();
    let all = steps(rows, width, inputs, &cand);
    let top = all.iter().map(|&(_, n)| n).max().unwrap_or(0);
    let mov: ArrayVec<usize, MOVING> = cand
        .iter()
        .enumerate()
        .filter(|&(i, _)| all.iter().any(|(s, n)| n * FREQUENT >= top && s[i] != 0))
        .map(|(_, &c)| c)
        .take(MOVING)
        .collect();
    let mut stay: ArrayVec<usize, WIDTH> = ArrayVec::new();
    for c in varying.iter().copied().filter(|&c| cols.scalar(c) && !negated(c) && !mov.contains(&c)) {
        if !stay.iter().any(|&d| rows.chunks(width).all(|r| r[c] == r[d])) {
            stay.push(c);
        }
    }
    let index: ArrayVec<usize, MOVING> = mov.iter().filter_map(|c| cand.iter().position(|d| d == c)).collect();
    let flows: ArrayVec<Vector, STEPS> =
        all.iter().filter(|&&(_, n)| n * FREQUENT >= top).map(|(s, _)| index.iter().map(|&i| s[i]).collect()).collect();
    let singles = (0..mov.len()).map(|i| (0..mov.len()).map(|j| i128::from(i == j)).collect::<Vector>());
    for v in nullspace(flows, mov.len()).into_iter().chain(singles) {
        for sign in [1, -1] {
            let combo: ArrayVec<(usize, i128), MOVING> =
                mov.iter().copied().zip(v.iter().map(|&k| k * sign)).filter(|&(_, k)| k != 0).collect();
            if combo.iter().any(|&(_, k)| k > 0) || (cols.pass == Pass::Wide && !combo.is_empty()) {
                best(rows, width, &combo, (&stay, 3), out);
            }
        }
    }
    for (i, &x) in stay.iter().enumerate().filter(|&(_, &x)| x < cols.regs) {
        let others: ArrayVec<usize, WIDTH> =
            stay.iter().enumerate().filter(|&(j, _)| j != i).map(|(_, &c)| c).collect();
        best(rows, width, &[(x, 1)], (&others, 2), out);
    }
}
