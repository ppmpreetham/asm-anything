use std::iter::repeat_n;

use super::state::Bytes;
use super::term::{Cmp, T, Terms};

pub fn own(s: &[T]) -> Bytes {
    s.iter().copied().collect()
}

pub fn filled(x: T, n: usize) -> Bytes {
    repeat_n(x, n).collect()
}

pub fn pad(bytes: &mut Bytes, n: usize, x: T) {
    bytes.extend(repeat_n(x, n.saturating_sub(bytes.len())));
}

pub fn lanes(t: &mut Terms, bytes: &[T], size: usize) -> Bytes {
    bytes
        .chunks(size)
        .map(|chunk| chunk.iter().copied().reduce(|low, high| t.concat(high, low)).unwrap_or_else(|| t.c(0, 8)))
        .collect()
}

pub fn lane_bytes(t: &mut Terms, lane: T) -> Bytes {
    let n = t.width(lane) / 8;
    (0..n).map(|i| t.extract(lane, i * 8, 8)).collect()
}

pub fn split(t: &mut Terms, lanes: &[T]) -> Bytes {
    let mut out = Bytes::new();
    for &l in lanes {
        let n = t.width(l) / 8;
        (0..n).for_each(|i| out.push(t.extract(l, i * 8, 8)));
    }
    out
}

pub fn zip(t: &mut Terms, a: &[T], b: &[T], size: usize, f: impl Fn(&mut Terms, T, T) -> T) -> Bytes {
    let (la, lb) = (lanes(t, a, size), lanes(t, b, size));
    let out: Bytes = la.into_iter().zip(lb).map(|(x, y)| f(t, x, y)).collect();
    split(t, &out)
}

pub fn map(t: &mut Terms, a: &[T], size: usize, f: impl Fn(&mut Terms, T) -> T) -> Bytes {
    let out: Bytes = lanes(t, a, size).into_iter().map(|x| f(t, x)).collect();
    split(t, &out)
}

pub fn absdiff(t: &mut Terms, a: T, b: T) -> T {
    if t.konst(b) == Some(0) {
        return a;
    }
    if t.konst(a) == Some(0) {
        return b;
    }
    let lt = t.cmp(Cmp::Ult, a, b);
    let (ba, ab) = (t.sub(b, a), t.sub(a, b));
    t.ite(lt, ba, ab)
}

pub fn sad(t: &mut Terms, a: &[T], b: &[T]) -> Bytes {
    let groups: Bytes = a
        .chunks(8)
        .zip(b.chunks(8))
        .map(|(x, y)| {
            let diffs: Bytes = x
                .iter()
                .zip(y)
                .map(|(&p, &q)| {
                    let d = absdiff(t, p, q);
                    t.zext(d, 16)
                })
                .collect();
            let sum = t.add_n(&diffs);
            t.zext(sum, 64)
        })
        .collect();
    split(t, &groups)
}

pub fn popcount(t: &mut Terms, x: T, w: u8) -> T {
    let bits: Bytes = (0..t.width(x))
        .map(|i| {
            let b = t.extract(x, i, 1);
            t.zext(b, w)
        })
        .collect();
    t.add_n(&bits)
}

pub fn concat_all(t: &mut Terms, parts_high_first: &[T]) -> Option<T> {
    parts_high_first.iter().copied().reduce(|hi, lo| t.concat(hi, lo))
}
