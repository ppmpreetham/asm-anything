use super::a64::{read_x, reg, write_x};
use super::program::Data;
use super::simd::{filled, lanes, split};
use super::state::{Bytes, Flags, State, Stop};
use super::term::{Bit, Cmp, T, Terms};

const ONLY: [&str; 14] = [
    "ptrue", "pfalse", "whilelo", "whilelt", "whilels", "whilele", "ptest", "cntp", "rdvl", "addvl", "punpklo",
    "punpkhi", "uaddv", "saddv",
];

pub fn esize(c: char) -> Option<usize> {
    match c {
        'b' => Some(1),
        'h' => Some(2),
        's' | 'w' => Some(4),
        'd' => Some(8),
        _ => None,
    }
}

pub fn zreg(op: &str) -> Option<(usize, Option<usize>)> {
    let op = op.trim().trim_start_matches('{').trim_end_matches('}').trim();
    let (head, tail) = op.split_once('.').map_or((op, None), |(h, t)| (h, Some(t)));
    let idx: usize = head.strip_prefix('z')?.parse().ok().filter(|i| *i < 32)?;
    match tail {
        None => Some((idx, None)),
        Some(t) => Some((idx, Some(esize(t.chars().next()?)?))),
    }
}

pub fn preg(op: &str) -> Option<(usize, Option<usize>)> {
    let op = op.trim();
    let head = op.split(['.', '/']).next()?;
    let idx: usize = head.strip_prefix('p')?.parse().ok().filter(|i| *i < 16)?;
    let size = op.split_once('.').and_then(|(_, t)| esize(t.chars().next()?));
    Some((idx, size))
}

pub fn scalable(m: &str, ops: &[&str]) -> bool {
    ONLY.contains(&m)
        || ["cnt", "inc", "dec"].iter().any(|p| m.strip_prefix(p).is_some_and(|r| matches!(r, "b" | "h" | "w" | "d")))
        || ops.iter().any(|o| zreg(o).is_some() || preg(o).is_some())
}

pub fn active(t: &mut Terms, p: T, i: usize, e: usize) -> T {
    t.extract(p, u8::try_from(i * e).unwrap_or(u8::MAX), 1)
}

pub fn whilelo(t: &mut Terms, a: T, b: T, count: usize, e: usize, op: Cmp, strict: bool) -> T {
    let w = t.width(a);
    let bits: Bytes = (0..count)
        .map(|i| {
            let k = t.c(u64::try_from(i).unwrap_or(0), w);
            let x = t.add(a, k);
            if strict {
                t.cmp(op, x, b)
            } else {
                let gt = t.cmp(op, b, x);
                t.not(gt)
            }
        })
        .collect();
    pack(t, &bits, e)
}

pub fn while_value(a: u64, b: u64, count: usize, e: usize) -> u64 {
    (0..count.min(64 / e.max(1)))
        .filter(|&i| a.wrapping_add(u64::try_from(i).unwrap_or(0)) < b)
        .fold(0, |p, i| p | 1 << (i * e))
}

fn pack(t: &mut Terms, bits: &[T], e: usize) -> T {
    let zero = t.c(0, 1);
    let mut all = filled(zero, 64);
    bits.iter().enumerate().filter(|(i, _)| i * e < 64).for_each(|(i, &b)| all[i * e] = b);
    all.into_iter().rev().reduce(|hi, lo| t.concat(hi, lo)).unwrap_or(zero)
}

pub fn elems(s: &State, t: &mut Terms, z: usize, e: usize) -> Bytes {
    lanes(t, &s.vreg[z][..s.vl], e)
}

pub fn put(s: &mut State, t: &mut Terms, z: usize, vals: &[T]) {
    let bytes = split(t, vals);
    let zero = t.c(0, 8);
    s.vreg[z].iter_mut().enumerate().for_each(|(i, b)| *b = bytes.get(i).copied().unwrap_or(zero));
}

fn flags(s: &mut State, t: &mut Terms, governing: &[T], result: &[T]) {
    let both: Bytes = governing.iter().zip(result).map(|(&g, &r)| t.bits(Bit::And, g, r)).collect();
    let pick = |t: &mut Terms, order: &mut dyn Iterator<Item = usize>| {
        let zero = t.c(0, 1);
        order.fold((zero, t.c(1, 1)), |(acc, clear), i| {
            let hit = t.bits(Bit::And, clear, both[i]);
            let ng = t.not(governing[i]);
            (t.bits(Bit::Or, acc, hit), t.bits(Bit::And, clear, ng))
        })
    };
    let (n, _) = pick(t, &mut (0..both.len()));
    let (last, _) = pick(t, &mut (0..both.len()).rev());
    let any = both.iter().copied().reduce(|a, b| t.bits(Bit::Or, a, b)).unwrap_or_else(|| t.c(0, 1));
    let (z, c) = (t.not(any), t.not(last));
    s.flags = Flags::Pred { n, z, c };
}

fn gpr(s: &State, t: &mut Terms, op: &str) -> Option<T> {
    reg(op).and_then(|a| read_x(s, t, &a))
}

fn imm(op: &str) -> Option<i64> {
    super::program::number(op.trim().trim_start_matches('#'))
}

fn multiplier(ops: &[&str]) -> u64 {
    ops.iter().find_map(|o| o.trim().strip_prefix("mul").and_then(imm)).and_then(|k| u64::try_from(k).ok()).unwrap_or(1)
}

fn compare(t: &mut Terms, m: &str, a: T, b: T) -> Option<T> {
    let (lt, swap, negate) = match m {
        "cmpeq" => return Some(t.eq(a, b)),
        "cmpne" => {
            let e = t.eq(a, b);
            return Some(t.not(e));
        }
        "cmphi" => (Cmp::Ult, true, false),
        "cmphs" => (Cmp::Ult, false, true),
        "cmplo" => (Cmp::Ult, false, false),
        "cmpls" => (Cmp::Ult, true, true),
        "cmpgt" => (Cmp::Slt, true, false),
        "cmpge" => (Cmp::Slt, false, true),
        "cmplt" => (Cmp::Slt, false, false),
        "cmple" => (Cmp::Slt, true, true),
        _ => return None,
    };
    let (x, y) = if swap { (b, a) } else { (a, b) };
    let r = t.cmp(lt, x, y);
    Some(if negate { t.not(r) } else { r })
}

fn predicates(s: &mut State, t: &mut Terms, m: &str, ops: &[&str], line: usize) -> Result<bool, Stop> {
    let un = |what: &str| Stop::Unsupported { line, what: format!("SVE `{m}` {what}") };
    let (d, e) = preg(ops[0]).ok_or_else(|| un("destination"))?;
    let e = e.unwrap_or(1);
    let count = s.vl / e;
    let one = t.c(1, 1);
    let all = filled(one, count);
    let bits: Bytes = match m {
        "ptrue" => filled(one, count),
        "pfalse" => filled(t.c(0, 1), count),
        "whilelo" | "whilelt" | "whilels" | "whilele" => {
            let (a, b) = (gpr(s, t, ops[1]).ok_or_else(|| un("start"))?, gpr(s, t, ops[2]).ok_or_else(|| un("end"))?);
            let (op, strict) = match m {
                "whilelo" => (Cmp::Ult, true),
                "whilels" => (Cmp::Ult, false),
                "whilelt" => (Cmp::Slt, true),
                _ => (Cmp::Slt, false),
            };
            let p = whilelo(t, a, b, count, e, op, strict);
            let bits: Bytes = (0..count).map(|i| active(t, p, i, e)).collect();
            flags(s, t, &all, &bits);
            s.pred[d] = p;
            return Ok(true);
        }
        "punpklo" | "punpkhi" => {
            let (src, _) = preg(ops[1]).ok_or_else(|| un("source"))?;
            let from = if m == "punpkhi" { s.vl / 2 } else { 0 };
            (0..count).map(|i| active(t, s.pred[src], from + i, 1)).collect()
        }
        _ => {
            let (g, _) = preg(ops[1]).ok_or_else(|| un("governing predicate"))?;
            let (zn, _) = zreg(ops[2]).ok_or_else(|| un("first source"))?;
            let a = elems(s, t, zn, e);
            let b = if let Some((zm, _)) = zreg(ops[3]) {
                elems(s, t, zm, e)
            } else {
                let v = imm(ops[3]).ok_or_else(|| un("second source"))?;
                let w = u8::try_from(e * 8).unwrap_or(8);
                filled(t.c(v.cast_unsigned(), w), count)
            };
            let mut out = Bytes::new();
            for i in 0..count {
                let c = compare(t, m, a[i], b[i]).ok_or_else(|| un("condition"))?;
                let gi = active(t, s.pred[g], i, e);
                out.push(t.bits(Bit::And, gi, c));
            }
            let governing: Bytes = (0..count).map(|i| active(t, s.pred[g], i, e)).collect();
            flags(s, t, &governing, &out);
            s.pred[d] = pack(t, &out, e);
            return Ok(true);
        }
    };
    if !m.starts_with("punpk") {
        flags(s, t, &all, &bits);
    }
    s.pred[d] = pack(t, &bits, e);
    Ok(true)
}

fn counts(s: &mut State, t: &mut Terms, m: &str, ops: &[&str], line: usize) -> Result<bool, Stop> {
    let dst = reg(ops[0]).ok_or(Stop::Unsupported { line, what: format!("SVE `{m}` destination") })?;
    let vl = u64::try_from(s.vl).unwrap_or(16);
    let unit = |c: char| esize(c).and_then(|e| u64::try_from(e).ok()).unwrap_or(1);
    let value = match m {
        "rdvl" => t.c(vl.wrapping_mul(imm(ops[1]).unwrap_or(1).cast_unsigned()), 64),
        "addvl" => {
            let base = gpr(s, t, ops[1]).ok_or(Stop::Unsupported { line, what: "addvl base".into() })?;
            let k = t.c(vl.wrapping_mul(imm(ops[2]).unwrap_or(0).cast_unsigned()), 64);
            t.add(base, k)
        }
        "cntp" => {
            let (g, _) = preg(ops[1]).ok_or(Stop::Unsupported { line, what: "cntp predicate".into() })?;
            let (p, e) = preg(ops[2]).ok_or(Stop::Unsupported { line, what: "cntp source".into() })?;
            let e = e.unwrap_or(1);
            let ones: Bytes = (0..s.vl / e)
                .map(|i| {
                    let (a, b) = (active(t, s.pred[g], i, e), active(t, s.pred[p], i, e));
                    let both = t.bits(Bit::And, a, b);
                    t.zext(both, 64)
                })
                .collect();
            t.add_n(&ones)
        }
        _ => {
            let k = vl / unit(m.chars().last().unwrap_or('b')) * multiplier(ops);
            let step = t.c(k, 64);
            match &m[..3] {
                "cnt" => step,
                "inc" => {
                    let cur = gpr(s, t, ops[0]).unwrap_or(step);
                    t.add(cur, step)
                }
                _ => {
                    let cur = gpr(s, t, ops[0]).unwrap_or(step);
                    t.sub(cur, step)
                }
            }
        }
    };
    write_x(s, t, &dst, value);
    Ok(true)
}

pub fn step(s: &mut State, t: &mut Terms, m: &str, ops: &[&str], data: &Data, line: usize) -> Result<bool, Stop> {
    if !scalable(m, ops) {
        return Ok(false);
    }
    if m.starts_with("ld1") || m.starts_with("st1") || ((m == "ldr" || m == "str") && ops.len() == 2) {
        return super::svemem::step(s, t, m, ops, data, line);
    }
    if m == "ptest" {
        let (g, _) = preg(ops[0]).ok_or(Stop::Unsupported { line, what: "ptest".into() })?;
        let (p, e) = preg(ops[1]).ok_or(Stop::Unsupported { line, what: "ptest".into() })?;
        let e = e.unwrap_or(1);
        let (gov, res): (Bytes, Bytes) =
            (0..s.vl / e).map(|i| (active(t, s.pred[g], i, e), active(t, s.pred[p], i, e))).unzip();
        flags(s, t, &gov, &res);
        return Ok(true);
    }
    if preg(ops[0]).is_some() {
        return predicates(s, t, m, ops, line);
    }
    if matches!(m, "rdvl" | "addvl") || ["cnt", "inc", "dec"].iter().any(|p| m.starts_with(p)) {
        return counts(s, t, m, ops, line);
    }
    super::svedata::step(s, t, m, ops, line)
}
