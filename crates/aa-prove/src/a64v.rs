use arrayvec::ArrayVec;

use super::a64::{A, LIST, address, read_x, write_x};
use super::a64w::Vx;
use super::program::{Data, OPS};
use super::simd::{filled, lane_bytes, lanes, own, split, zip};
use super::state::{Bytes, State, Stop};
use super::term::{Bit, Cmp, T, Terms};

pub(crate) fn vbytes(s: &State, a: &A) -> Option<Bytes> {
    match a {
        A::V { idx, bytes, .. } => Some(own(&s.vreg[*idx][..*bytes])),
        _ => None,
    }
}

pub(crate) fn set(s: &mut State, t: &mut Terms, idx: usize, bytes: &[T]) {
    let zero = t.c(0, 8);
    s.vreg[idx].iter_mut().enumerate().for_each(|(i, b)| *b = bytes.get(i).copied().unwrap_or(zero));
}

pub(crate) fn dest(a: &A) -> Option<(usize, usize, usize)> {
    match a {
        A::V { idx, bytes, elem } => Some((*idx, *bytes, *elem)),
        _ => None,
    }
}

fn is_vector(m: &str, ops: &[A]) -> bool {
    ops.iter().any(|o| matches!(o, A::V { .. } | A::List { .. } | A::Elem { .. }))
        || matches!(m, "movi" | "fmov" | "umov" | "dup" | "ld1" | "st1")
}

pub(crate) fn widen(t: &mut Terms, src: &[T], from: usize, signed: bool) -> Bytes {
    let w = u8::try_from(from * 16).unwrap_or(64);
    let el = lanes(t, src, from);
    let out: Bytes = el.into_iter().map(|e| if signed { t.sext(e, w) } else { t.zext(e, w) }).collect();
    split(t, &out)
}

pub(crate) fn half(v: &[T], high: bool) -> Bytes {
    if high { own(&v[8..16]) } else { own(&v[..8.min(v.len())]) }
}

fn lane_cmp(m: &str) -> Option<fn(&mut Terms, T, T) -> T> {
    Some(match m {
        "cmeq" => |t, a, b| t.eq(a, b),
        "cmhi" => |t, a, b| t.cmp(Cmp::Ult, b, a),
        "cmhs" => |t, a, b| {
            let lt = t.cmp(Cmp::Ult, a, b);
            t.not(lt)
        },
        "cmgt" => |t, a, b| t.cmp(Cmp::Slt, b, a),
        "cmge" => |t, a, b| {
            let lt = t.cmp(Cmp::Slt, a, b);
            t.not(lt)
        },
        "cmtst" => |t, a, b| {
            let x = t.bits(Bit::And, a, b);
            let z = t.c(0, t.width(x));
            let e = t.eq(x, z);
            t.not(e)
        },
        _ => return None,
    })
}

fn lane_arith(m: &str) -> Option<fn(&mut Terms, T, T) -> T> {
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
        "umax" => |t, a, b| {
            let lt = t.cmp(Cmp::Ult, a, b);
            t.ite(lt, b, a)
        },
        "umin" => |t, a, b| {
            let lt = t.cmp(Cmp::Ult, a, b);
            t.ite(lt, a, b)
        },
        _ => return None,
    })
}

fn memory(s: &mut State, t: &mut Terms, m: &str, ops: &[A], data: &Data, line: usize) -> Result<(), Stop> {
    let regs: ArrayVec<(usize, usize), { OPS + LIST }> = match ops[0] {
        A::List { first, count, bytes, .. } => (0..count).map(|i| ((first + i) % 32, bytes)).collect(),
        _ => ops
            .iter()
            .take_while(|o| !matches!(o, A::Mem { .. }))
            .filter_map(|o| dest(o).map(|(i, b, _)| (i, b)))
            .collect(),
    };
    let mem_ix = ops
        .iter()
        .position(|o| matches!(o, A::Mem { .. }))
        .ok_or(Stop::Unsupported { line, what: "vector memory operand".into() })?;
    let post = match ops.get(mem_ix + 1) {
        Some(A::Imm(n)) => Some(*n),
        _ => None,
    };
    let mut at = address(s, t, &ops[mem_ix], post, data, line)?;
    for (idx, n) in regs {
        if m.starts_with("ld") {
            let bytes = s.load(t, at, u64::try_from(n).unwrap_or(u64::MAX), line)?;
            set(s, t, idx, &bytes);
        } else {
            let bytes = own(&s.vreg[idx][..n]);
            s.store(t, at, &bytes, line)?;
        }
        at += u64::try_from(n).unwrap_or(0);
    }
    Ok(())
}

pub fn step(s: &mut State, t: &mut Terms, m: &str, ops: &[A], data: &Data, line: usize) -> Result<bool, Stop> {
    if !is_vector(m, ops) {
        return Ok(false);
    }
    let un = |what: &str| Stop::Unsupported { line, what: format!("AArch64 SIMD `{m}` {what}") };
    if m.starts_with("ld") || m.starts_with("st") {
        memory(s, t, m, ops, data, line)?;
        return Ok(true);
    }
    match (m, ops.first().and_then(dest)) {
        ("mov" | "ins", _) if matches!(ops[0], A::Elem { .. }) => {
            let A::Elem { idx, size, lane } = ops[0] else { return Err(un("element")) };
            let v = read_x(s, t, &ops[1]).ok_or_else(|| un("source"))?;
            let v = t.extract(v, 0, u8::try_from(size * 8).unwrap_or(64));
            let bytes = lane_bytes(t, v);
            s.vreg[idx][lane * size..(lane + 1) * size].copy_from_slice(&bytes);
        }
        ("umov" | "mov" | "fmov", None) => {
            let v = match &ops[1] {
                A::Elem { idx, size, lane } => {
                    let bytes = own(&s.vreg[*idx][lane * size..(lane + 1) * size]);
                    lanes(t, &bytes, *size)[0]
                }
                A::V { idx, bytes, .. } => lanes(t, &s.vreg[*idx][..*bytes], *bytes)[0],
                _ => return Err(un("source")),
            };
            write_x(s, t, &ops[0], v);
        }
        ("fmov", Some((idx, n, _))) => {
            let v = read_x(s, t, &ops[1])
                .map_or_else(|| vbytes(s, &ops[1]).ok_or_else(|| un("source")), |v| Ok(lane_bytes(t, v)))?;
            set(s, t, idx, &v[..n.min(v.len())]);
        }
        ("movi", Some((idx, n, elem))) => {
            let imm = match (&ops[1], ops.get(2)) {
                (A::Imm(v), Some(A::Mod(_, sh))) => v.cast_unsigned() << sh,
                (A::Imm(v), _) => v.cast_unsigned(),
                _ => return Err(un("immediate")),
            };
            let pattern = t.c(imm, u8::try_from(elem * 8).unwrap_or(64));
            let el = lane_bytes(t, pattern);
            let bytes: Bytes = el.iter().copied().cycle().take(n).collect();
            set(s, t, idx, &bytes);
        }
        ("dup", Some((idx, n, elem))) => {
            let el = match &ops[1] {
                A::Elem { idx: src, size, lane } => own(&s.vreg[*src][lane * size..(lane + 1) * size]),
                other => {
                    let v = read_x(s, t, other).ok_or_else(|| un("source"))?;
                    let v = t.extract(v, 0, u8::try_from(elem * 8).unwrap_or(64));
                    lane_bytes(t, v)
                }
            };
            let bytes: Bytes = el.iter().copied().cycle().take(n).collect();
            set(s, t, idx, &bytes);
        }
        ("mov" | "orr", Some((idx, n, _)))
            if !matches!(ops.get(1), Some(A::Imm(_))) && (ops.len() == 2 || ops.get(1) == ops.get(2)) =>
        {
            let v = vbytes(s, &ops[1]).ok_or_else(|| un("source"))?;
            set(s, t, idx, &v[..n]);
        }
        _ => return arithmetic(s, t, m, ops, line).map(|()| true),
    }
    Ok(true)
}

fn arithmetic(s: &mut State, t: &mut Terms, m: &str, ops: &[A], line: usize) -> Result<(), Stop> {
    let un = |what: &str| Stop::Unsupported { line, what: format!("AArch64 SIMD `{m}` {what}") };
    let (idx, n, elem) = ops.first().and_then(dest).ok_or_else(|| un("destination"))?;
    if let (Some(&A::Imm(v)), Some(f)) = (ops.get(1), lane_arith(m).filter(|_| matches!(m, "bic" | "orr"))) {
        let shift = match ops.get(2) {
            Some(&A::Mod("lsl", k)) => k,
            _ => 0,
        };
        let k = v.cast_unsigned() << shift;
        let a = vbytes(s, &ops[0]).ok_or_else(|| un("destination"))?;
        let b: Bytes = (0..a.len()).map(|i| t.c((k >> (8 * (i % elem))) & 0xff, 8)).collect();
        let result = zip(t, &a, &b, elem, f);
        set(s, t, idx, &result);
        return Ok(());
    }
    let a = vbytes(s, &ops[1]).ok_or_else(|| un("source"))?;
    let b = ops.get(2).and_then(|o| vbytes(s, o));
    let imm = ops.iter().find_map(|o| if let A::Imm(v) = o { Some(v.cast_unsigned()) } else { None });
    let result: Bytes = if let Some(f) = lane_cmp(m) {
        let other = b.unwrap_or_else(|| filled(t.c(0, 8), a.len()));
        zip(t, &a, &other, elem, |t, x, y| {
            let c = f(t, x, y);
            let w = t.width(x);
            let (ones, zero) = (t.c(u64::MAX, w), t.c(0, w));
            t.ite(c, ones, zero)
        })
    } else if let (Some(f), Some(b)) = (lane_arith(m), b.as_ref()) {
        zip(t, &a, b, elem, f)
    } else {
        super::a64w::special(s, t, Vx { m, ops, a: &a, b: b.as_deref(), imm, idx, n, elem, line })?
    };
    set(s, t, idx, &result);
    Ok(())
}
