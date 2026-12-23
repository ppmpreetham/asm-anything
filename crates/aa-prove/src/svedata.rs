use super::a64::{read_x, reg};
use super::program::number;
use super::simd::filled;
use super::state::{Bytes, State, Stop};
use super::sve::{active, elems, preg, put, zreg};
use super::term::{Bit, T, Terms};

fn lane(m: &str) -> Option<fn(&mut Terms, T, T) -> T> {
    Some(match m {
        "add" => |t, a, b| t.add(a, b),
        "sub" => |t, a, b| t.sub(a, b),
        "and" => |t, a, b| t.bits(Bit::And, a, b),
        "orr" => |t, a, b| t.bits(Bit::Or, a, b),
        "eor" => |t, a, b| t.bits(Bit::Xor, a, b),
        "bic" => |t, a, b| {
            let nb = t.not(b);
            t.bits(Bit::And, a, nb)
        },
        "mul" => |t, a, b| t.mul(a, b),
        _ => return None,
    })
}

fn broadcast(s: &State, t: &mut Terms, src: &str, e: usize) -> Option<T> {
    let w = u8::try_from(e * 8).ok()?;
    if let Some(v) = number(src.trim().trim_start_matches('#')) {
        return Some(t.c(v.cast_unsigned(), w));
    }
    let x = read_x(s, t, &reg(src)?)?;
    Some(t.extract(x, 0, w.min(t.width(x))))
}

fn reduce(s: &mut State, t: &mut Terms, m: &str, ops: &[&str], line: usize) -> Result<bool, Stop> {
    let un = || Stop::Unsupported { line, what: format!("SVE `{m}` operands") };
    let d: usize = ops[0].trim().strip_prefix('d').and_then(|n| n.parse().ok()).ok_or_else(un)?;
    let (g, _) = preg(ops[1]).ok_or_else(un)?;
    let (z, e) = zreg(ops[2]).ok_or_else(un)?;
    let e = e.unwrap_or(1);
    let vals = elems(s, t, z, e);
    let parts: Bytes = vals
        .iter()
        .enumerate()
        .map(|(i, &v)| {
            let on = active(t, s.pred[g], i, e);
            let wide = if m == "saddv" { t.sext(v, 64) } else { t.zext(v, 64) };
            let zero = t.c(0, 64);
            t.ite(on, wide, zero)
        })
        .collect();
    let sum = t.add_n(&parts);
    put(s, t, d, &[sum]);
    Ok(true)
}

pub fn step(s: &mut State, t: &mut Terms, m: &str, ops: &[&str], line: usize) -> Result<bool, Stop> {
    if m == "uaddv" || m == "saddv" {
        return reduce(s, t, m, ops, line);
    }
    let un = |what: &str| Stop::Unsupported { line, what: format!("SVE `{m}` {what}") };
    let (zd, e) = zreg(ops[0]).ok_or_else(|| un("destination"))?;
    let e = e.unwrap_or(1);
    let count = s.vl / e;
    let result: Bytes = match (m, ops.len()) {
        ("mov" | "dup", 2) => match zreg(ops[1]) {
            Some((zn, _)) => elems(s, t, zn, e),
            None => filled(broadcast(s, t, ops[1], e).ok_or_else(|| un("source"))?, count),
        },
        ("sel", 4) => {
            let (g, _) = preg(ops[1]).ok_or_else(|| un("predicate"))?;
            let (a, b) = (zreg(ops[2]).ok_or_else(|| un("source"))?.0, zreg(ops[3]).ok_or_else(|| un("source"))?.0);
            let (x, y) = (elems(s, t, a, e), elems(s, t, b, e));
            (0..count)
                .map(|i| {
                    let on = active(t, s.pred[g], i, e);
                    t.ite(on, x[i], y[i])
                })
                .collect()
        }
        (_, 3) => {
            let f = lane(m).ok_or_else(|| un("is not modeled"))?;
            let a = elems(s, t, zreg(ops[1]).ok_or_else(|| un("source"))?.0, e);
            let b = match zreg(ops[2]) {
                Some((zm, _)) => elems(s, t, zm, e),
                None => filled(broadcast(s, t, ops[2], e).ok_or_else(|| un("source"))?, count),
            };
            a.iter().zip(&b).map(|(&x, &y)| f(t, x, y)).collect()
        }
        (_, 4) if ops[1].contains("/m") => {
            let f = lane(m).ok_or_else(|| un("is not modeled"))?;
            let (g, _) = preg(ops[1]).ok_or_else(|| un("predicate"))?;
            let a = elems(s, t, zreg(ops[2]).ok_or_else(|| un("source"))?.0, e);
            let b = match zreg(ops[3]) {
                Some((zm, _)) => elems(s, t, zm, e),
                None => filled(broadcast(s, t, ops[3], e).ok_or_else(|| un("source"))?, count),
            };
            let old = elems(s, t, zd, e);
            (0..count)
                .map(|i| {
                    let on = active(t, s.pred[g], i, e);
                    let v = f(t, a[i], b[i]);
                    t.ite(on, v, old[i])
                })
                .collect()
        }
        _ => return Err(un("form")),
    };
    put(s, t, zd, &result);
    Ok(true)
}
