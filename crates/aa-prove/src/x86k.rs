use super::program::Data;
use super::simd::{lanes, own, split};
use super::state::{Bytes, Flags, State, Stop};
use super::term::{Bit, Cmp, T, Terms};
use super::x86::{Op, address, read_gpr, write_gpr};
use super::x86m::{masked_move, masked_op};

pub const KBASE: usize = 16;

#[derive(Debug, Clone, Copy, Default)]
pub struct Masking {
    pub k: Option<usize>,
    pub zero: bool,
    pub unknown: bool,
}

pub fn decorations(op: &str) -> (&str, Masking) {
    let Some(open) = op.find('{') else {
        return (op, Masking::default());
    };
    let marks = &op[open..];
    let parts = marks.split(['{', '}']).map(str::trim).filter(|m| !m.is_empty());
    let (k, unknown) = parts.fold((None, false), |(k, unknown), m| {
        let mask = m.strip_prefix('k').and_then(|n| n.parse().ok());
        (k.or(mask), unknown || (m != "z" && mask.is_none()))
    });
    (op[..open].trim_end(), Masking { k, zero: marks.contains("{z}"), unknown })
}

fn suffix_bytes(c: char) -> Option<usize> {
    match c {
        'b' => Some(1),
        'w' => Some(2),
        'd' => Some(4),
        'q' => Some(8),
        _ => None,
    }
}

fn stem(m: &str) -> &str {
    m.strip_suffix(['b', 'w', 'd', 'q']).unwrap_or(m)
}

fn width_of(m: &str) -> Option<(usize, u8)> {
    let size = m.chars().last().and_then(suffix_bytes)?;
    Some((size, u8::try_from(size * 8).ok()?))
}

fn kread(s: &State, t: &mut Terms, op: &Op, w: u8, line: usize) -> Result<T, Stop> {
    match op {
        Op::Mask(k) => Ok(t.extract(s.gpr[KBASE + k], 0, w)),
        Op::Gpr { idx, .. } => {
            let v = read_gpr(s, t, *idx, 64, false);
            Ok(t.extract(v, 0, w))
        }
        _ => Err(Stop::Unsupported { line, what: "mask operand".into() }),
    }
}

fn kwrite(s: &mut State, t: &mut Terms, op: &Op, v: T, line: usize) -> Result<(), Stop> {
    let wide = t.zext(v, 64);
    match op {
        Op::Mask(k) => s.gpr[KBASE + k] = wide,
        Op::Gpr { idx, bits: 64, .. } => s.gpr[*idx] = wide,
        Op::Gpr { idx, .. } => {
            let low = t.extract(wide, 0, 32);
            write_gpr(s, t, *idx, 32, false, low);
        }
        _ => return Err(Stop::Unsupported { line, what: "mask destination".into() }),
    }
    Ok(())
}

fn vbytes(s: &State, t: &mut Terms, op: &Op, n: usize, data: &Data, line: usize) -> Result<Bytes, Stop> {
    match op {
        Op::Vec { idx, .. } => Ok(own(&s.vreg[*idx][..n])),
        Op::Mem { .. } => {
            let a = address(s, t, op, data, line)?;
            s.load(t, a, u64::try_from(n).unwrap_or(0), line)
        }
        _ => Err(Stop::Unsupported { line, what: "vector operand".into() }),
    }
}

fn mask_bits(t: &mut Terms, bits: &[T], guard: Option<T>) -> T {
    let packed = bits.iter().rev().copied().reduce(|hi, lo| t.concat(hi, lo)).unwrap_or_else(|| t.c(0, 1));
    let wide = t.zext(packed, 64);
    guard.map_or(wide, |g| t.bits(Bit::And, wide, g))
}

fn predicate(t: &mut Terms, imm: i64, signed: bool, a: T, b: T) -> Option<T> {
    let lt = if signed { Cmp::Slt } else { Cmp::Ult };
    Some(match imm {
        0 => t.eq(a, b),
        1 => t.cmp(lt, a, b),
        2 => {
            let gt = t.cmp(lt, b, a);
            t.not(gt)
        }
        3 => t.c(0, 1),
        4 => {
            let e = t.eq(a, b);
            t.not(e)
        }
        5 => {
            let l = t.cmp(lt, a, b);
            t.not(l)
        }
        6 => t.cmp(lt, b, a),
        7 => t.c(1, 1),
        _ => return None,
    })
}

fn compare(
    s: &mut State,
    t: &mut Terms,
    m: &str,
    ops: &[Op],
    guard: Option<T>,
    data: &Data,
    line: usize,
) -> Result<bool, Stop> {
    let n = match ops.get(1) {
        Some(Op::Vec { bytes, .. }) => *bytes,
        _ => return Ok(false),
    };
    let body = stem(m);
    let (size, _) = width_of(m).ok_or_else(|| Stop::Unsupported { line, what: format!("`{m}`") })?;
    let (a, b) = (vbytes(s, t, &ops[1], n, data, line)?, vbytes(s, t, &ops[2], n, data, line)?);
    let (la, lb) = (lanes(t, &a, size), lanes(t, &b, size));
    let imm = match ops.get(3) {
        Some(Op::Imm(v)) => Some(*v),
        _ => None,
    };
    let bits: Option<Bytes> = la
        .iter()
        .zip(&lb)
        .map(|(&x, &y)| match (body, imm) {
            ("vpcmpeq", None) => Some(t.eq(x, y)),
            ("vpcmpgt", None) => Some(t.cmp(Cmp::Slt, y, x)),
            ("vpcmp", Some(p)) => predicate(t, p, true, x, y),
            ("vpcmpu", Some(p)) => predicate(t, p, false, x, y),
            ("vptestm" | "vptestnm", None) => {
                let both = t.bits(Bit::And, x, y);
                let zero = t.c(0, t.width(x));
                let z = t.eq(both, zero);
                Some(if body == "vptestnm" { z } else { t.not(z) })
            }
            _ => None,
        })
        .collect();
    let Some(bits) = bits else {
        return Ok(false);
    };
    let k = mask_bits(t, &bits, guard);
    kwrite(s, t, &ops[0], k, line)?;
    Ok(true)
}

fn logic(s: &mut State, t: &mut Terms, op: &str, w: u8, ops: &[Op], line: usize) -> Result<bool, Stop> {
    let a = kread(s, t, &ops[1], w, line)?;
    let r = match op {
        "knot" => t.not(a),
        "kshiftr" | "kshiftl" => {
            let Some(Op::Imm(n)) = ops.get(2) else {
                return Ok(false);
            };
            let n = u32::try_from(*n).unwrap_or(u32::MAX);
            if op == "kshiftr" { t.lshr_c(a, n) } else { t.shl_c(a, n) }
        }
        _ => {
            let b = kread(s, t, &ops[2], w, line)?;
            match op {
                "kand" => t.bits(Bit::And, a, b),
                "kandn" => {
                    let na = t.not(a);
                    t.bits(Bit::And, na, b)
                }
                "kor" => t.bits(Bit::Or, a, b),
                "kxor" => t.bits(Bit::Xor, a, b),
                "kxnor" => {
                    let x = t.bits(Bit::Xor, a, b);
                    t.not(x)
                }
                "kadd" => t.add(a, b),
                _ => return Ok(false),
            }
        }
    };
    kwrite(s, t, &ops[0], r, line)?;
    Ok(true)
}

pub fn step(
    s: &mut State,
    t: &mut Terms,
    m: &str,
    ops: &[Op],
    mk: Masking,
    data: &Data,
    line: usize,
) -> Result<bool, Stop> {
    let guard = mk.k.map(|k| s.gpr[KBASE + k]);
    let kdst = matches!(ops.first(), Some(Op::Mask(_)));
    let base = stem(m);
    match (base, width_of(m)) {
        _ if mk.unknown => return Err(Stop::Unsupported { line, what: format!("`{m}` with an EVEX decorator") }),
        _ if m.starts_with("vmovdq") && mk.k.is_some() => {
            let bits = m.trim_start_matches(|c: char| !c.is_ascii_digit()).parse::<usize>();
            masked_move(s, t, bits.map_or(1, |b| b / 8), ops, mk, data, line)?;
        }
        (_, _) if kdst && m.starts_with("vp") && !m.starts_with("vpmov") => {
            return compare(s, t, m, ops, guard, data, line);
        }
        ("kmov", Some((_, w))) => {
            let v = kread(s, t, &ops[1], w, line)?;
            kwrite(s, t, &ops[0], v, line)?;
        }
        ("kortest" | "ktest", Some((_, w))) => {
            let (a, b) = (kread(s, t, &ops[0], w, line)?, kread(s, t, &ops[1], w, line)?);
            let (zero, ones) = (t.c(0, w), t.c(u64::MAX, w));
            let (z, c) = if base == "kortest" {
                let or = t.bits(Bit::Or, a, b);
                (t.eq(or, zero), t.eq(or, ones))
            } else {
                let and = t.bits(Bit::And, a, b);
                let na = t.not(a);
                let andn = t.bits(Bit::And, na, b);
                (t.eq(and, zero), t.eq(andn, zero))
            };
            s.flags = Flags::Bits { z, c };
        }
        ("knot" | "kand" | "kandn" | "kor" | "kxor" | "kxnor" | "kadd" | "kshiftr" | "kshiftl", Some((_, w))) => {
            return logic(s, t, base, w, ops, line);
        }
        _ if m.starts_with("vpmovm2") => {
            let size = m.chars().last().and_then(suffix_bytes).unwrap_or(1);
            let Op::Vec { bytes: n, .. } = ops[0] else {
                return Ok(false);
            };
            let k = kread(s, t, &ops[1], 64, line)?;
            let w = u8::try_from(size * 8).unwrap_or(8);
            let lanes: Bytes = (0..n / size)
                .map(|i| {
                    let bit = t.extract(k, u8::try_from(i).unwrap_or(0), 1);
                    let (ones, zero) = (t.c(u64::MAX, w), t.c(0, w));
                    t.ite(bit, ones, zero)
                })
                .collect();
            let bytes = split(t, &lanes);
            if let Op::Vec { idx, .. } = ops[0] {
                let zero = t.c(0, 8);
                s.vreg[idx].iter_mut().enumerate().for_each(|(i, b)| *b = bytes.get(i).copied().unwrap_or(zero));
            }
        }
        _ if m.starts_with("vpmov") && m.ends_with("2m") && kdst => {
            let size = m.chars().nth(5).and_then(suffix_bytes).unwrap_or(1);
            let Op::Vec { bytes: n, .. } = ops[1] else {
                return Ok(false);
            };
            let src = vbytes(s, t, &ops[1], n, data, line)?;
            let bits: Bytes = lanes(t, &src, size).into_iter().map(|l| t.msb(l)).collect();
            let k = mask_bits(t, &bits, None);
            kwrite(s, t, &ops[0], k, line)?;
        }
        _ if mk.k.is_some() => masked_op(s, t, m, ops, mk, data, line)?,
        _ => return Ok(false),
    }
    Ok(true)
}
