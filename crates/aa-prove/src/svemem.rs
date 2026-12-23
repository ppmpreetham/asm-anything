use arrayvec::ArrayVec;

use super::a64::{read_x, reg};
use super::program::{Data, number, split_ops};
use super::simd::{filled, own};
use super::state::{Bytes, State, Stop};
use super::sve::{active, esize, preg, put, zreg};
use super::term::{T, Terms};

struct Addr {
    base: T,
    index: Option<(T, u32)>,
    vl: i64,
}

fn address(s: &State, t: &mut Terms, op: &str, line: usize) -> Result<Addr, Stop> {
    let un = || Stop::Unsupported { line, what: format!("SVE address `{op}`") };
    let inner = op.trim().strip_prefix('[').and_then(|o| o.strip_suffix(']')).ok_or_else(un)?;
    let parts = split_ops(inner).ok_or_else(un)?;
    let base = reg(parts.first().ok_or_else(un)?).and_then(|r| read_x(s, t, &r)).ok_or_else(un)?;
    let mut addr = Addr { base, index: None, vl: 0 };
    match parts.get(1).copied() {
        None => {}
        Some(p) if parts.get(2).is_some_and(|q| q.trim() == "mul vl") => {
            addr.vl = number(p.trim_start_matches('#')).ok_or_else(un)?;
        }
        Some(p) => {
            let x = reg(p).and_then(|r| read_x(s, t, &r)).ok_or_else(un)?;
            let shift = match parts.get(2).map(|q| q.trim()) {
                None => 0,
                Some(q) => {
                    q.strip_prefix("lsl").and_then(|n| number(n.trim().trim_start_matches('#'))).ok_or_else(un)?
                }
            };
            addr.index = Some((x, u32::try_from(shift).map_err(|_| un())?));
        }
    }
    Ok(addr)
}

fn at(s: &State, t: &mut Terms, a: &Addr, unit: usize, offset: usize, line: usize) -> Result<u64, Stop> {
    let mut parts: ArrayVec<T, 3> = ArrayVec::new();
    parts.push(a.base);
    if let Some((x, k)) = a.index {
        parts.push(t.shl_c(x, k));
    }
    let scaled = a.vl.wrapping_mul(i64::try_from(unit).unwrap_or(0)).cast_unsigned();
    let off = scaled.wrapping_add(u64::try_from(offset).unwrap_or(0));
    parts.push(t.c(off, 64));
    let sum = t.add_n(&parts);
    s.locate(t, sum, line)
}

fn whole(s: &mut State, t: &mut Terms, m: &str, ops: &[&str], line: usize) -> Result<bool, Stop> {
    let a = address(s, t, ops[1], line)?;
    let load = m == "ldr";
    if let Some((z, _)) = zreg(ops[0]) {
        let vl = s.vl;
        let addr = at(s, t, &a, vl, 0, line)?;
        let size = u64::try_from(vl).unwrap_or(16);
        if load {
            let bytes = s.load(t, addr, size, line)?;
            let zero = t.c(0, 8);
            s.vreg[z].iter_mut().enumerate().for_each(|(i, b)| *b = bytes.get(i).copied().unwrap_or(zero));
        } else {
            let bytes = own(&s.vreg[z][..vl]);
            s.store(t, addr, &bytes, line)?;
        }
        return Ok(true);
    }
    let (p, _) = preg(ops[0]).ok_or(Stop::Unsupported { line, what: format!("SVE `{m}` register") })?;
    let n = s.vl / 8;
    let addr = at(s, t, &a, n, 0, line)?;
    if load {
        let bytes = s.load(t, addr, u64::try_from(n).unwrap_or(2), line)?;
        let value = bytes.iter().rev().copied().reduce(|h, l| t.concat(h, l)).unwrap_or_else(|| t.c(0, 8));
        s.pred[p] = t.zext(value, 64);
    } else {
        let bytes: Bytes = (0..n).map(|i| t.extract(s.pred[p], u8::try_from(i * 8).unwrap_or(0), 8)).collect();
        s.store(t, addr, &bytes, line)?;
    }
    Ok(true)
}

pub fn step(s: &mut State, t: &mut Terms, m: &str, ops: &[&str], _data: &Data, line: usize) -> Result<bool, Stop> {
    if m == "ldr" || m == "str" {
        return whole(s, t, m, ops, line);
    }
    let un = |what: &str| Stop::Unsupported { line, what: format!("SVE `{m}` {what}") };
    let unit = m.chars().nth(3).and_then(esize).ok_or_else(|| un("element size"))?;
    let (z, e) = zreg(ops[0]).ok_or_else(|| un("register list"))?;
    if e.is_some_and(|e| e != unit) {
        return Err(un("widening or narrowing access"));
    }
    let (g, _) = preg(ops[1]).ok_or_else(|| un("predicate"))?;
    let a = address(s, t, ops[2], line)?;
    let load = m.starts_with("ld");
    let count = s.vl / unit;
    let step = u64::try_from(unit).unwrap_or(1);
    let zero = t.c(0, 8);
    let mut bytes = if load { filled(zero, s.vl) } else { own(&s.vreg[z][..s.vl]) };
    let index_scale = if a.index.is_some() { 1 } else { s.vl };
    for i in 0..count {
        let on = active(t, s.pred[g], i, unit);
        let addr = at(s, t, &a, index_scale, i * unit, line)?;
        match (t.konst(on), s.open) {
            (Some(0), _) => {}
            (Some(_), _) => {
                if load {
                    let got = s.load(t, addr, step, line)?;
                    bytes[i * unit..(i + 1) * unit].copy_from_slice(&got);
                } else {
                    s.store(t, addr, &bytes[i * unit..(i + 1) * unit], line)?;
                }
            }
            (None, true) => {
                State::guarded(t, addr, step, !load, Some(on), line).ok_or_else(|| un("open access"))?;
                if load {
                    for b in &mut bytes[i * unit..(i + 1) * unit] {
                        let fresh = t.var(8);
                        *b = t.ite(on, fresh, zero);
                    }
                }
            }
            (None, false) => return Err(un("predicate depends on input data")),
        }
    }
    if load {
        let vals = super::simd::lanes(t, &bytes, unit);
        put(s, t, z, &vals);
    }
    Ok(true)
}
