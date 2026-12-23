use super::float::Fop;
use super::program::Data;
use super::simd::{lanes, pad, split};
use super::state::{Bytes, State, Stop};
use super::term::{Bit, T, Terms};
use super::x86::Op;
use super::x86v::{vread, vwrite};

#[derive(Debug, Clone, Copy)]
pub(crate) struct Shape {
    pub size: usize,
    pub scalar: bool,
    pub vex: bool,
    pub n: usize,
}

fn shape<'m>(m: &'m str, ops: &[Op]) -> Option<(&'m str, Shape)> {
    let vex = m.starts_with('v');
    let base = if vex { &m[1..] } else { m };
    let (stem, size, scalar) = [("ps", 4, false), ("pd", 8, false), ("ss", 4, true), ("sd", 8, true)]
        .iter()
        .find_map(|&(sfx, size, scalar)| base.strip_suffix(sfx).map(|s| (s, size, scalar)))?;
    let n = match ops.first() {
        Some(Op::Vec { bytes, .. }) if !scalar => *bytes,
        _ => 16,
    };
    Some((stem, Shape { size, scalar, vex, n }))
}

pub(crate) fn sources<'o, 'a>(ops: &'o [Op<'a>], sh: Shape) -> (&'o Op<'a>, &'o Op<'a>) {
    if sh.vex && ops.len() >= 3 { (&ops[1], &ops[2]) } else { (&ops[0], &ops[1]) }
}

fn read_lanes(s: &State, t: &mut Terms, op: &Op, sh: Shape, data: &Data, line: usize) -> Result<Bytes, Stop> {
    let n = if sh.scalar && matches!(op, Op::Mem { .. }) { sh.size } else { sh.n };
    let bytes = vread(s, t, op, n, data, line)?;
    Ok(lanes(t, &bytes, sh.size))
}

fn store(s: &mut State, t: &mut Terms, ops: &[Op], sh: Shape, out: &[T], data: &Data, line: usize) -> Result<(), Stop> {
    let bytes = split(t, out);
    vwrite(s, t, &ops[0], &bytes, sh.vex, data, line)
}

fn negate(t: &mut Terms, x: T) -> T {
    let w = t.width(x);
    let sign = t.c(1u64 << (w - 1), w);
    t.bits(Bit::Xor, x, sign)
}

fn binary(stem: &str) -> Option<Fop> {
    Some(match stem {
        "add" => Fop::Add,
        "sub" => Fop::Sub,
        "mul" => Fop::Mul,
        "div" => Fop::Div,
        "min" => Fop::MinX86,
        "max" => Fop::MaxX86,
        _ => return None,
    })
}

fn predicate(t: &mut Terms, imm: u64, a: T, b: T) -> T {
    let (eq, lt, le, un) =
        (t.float(Fop::Eq, &[a, b]), t.float(Fop::Lt, &[a, b]), t.float(Fop::Le, &[a, b]), t.float(Fop::Unord, &[a, b]));
    let (gt, ge) = (t.float(Fop::Lt, &[b, a]), t.float(Fop::Le, &[b, a]));
    let base = match imm & 7 {
        0 => eq,
        1 => lt,
        2 => le,
        3 => un,
        4 => t.not(eq),
        5 => t.not(lt),
        6 => t.not(le),
        _ => t.not(un),
    };
    match imm & 15 {
        8 => t.bits(Bit::Or, eq, un),
        9 => t.not(ge),
        10 => t.not(gt),
        11 => t.c(0, 1),
        12 => {
            let either = t.bits(Bit::Or, eq, un);
            t.not(either)
        }
        13 => ge,
        14 => gt,
        15 => t.c(1, 1),
        _ => base,
    }
}

fn compare_imm(stem: &str, ops: &[Op]) -> Option<u64> {
    let named = ["eq", "lt", "le", "unord", "neq", "nlt", "nle", "ord"];
    match stem.strip_prefix("cmp")? {
        "" => match ops.last() {
            Some(Op::Imm(v)) => u64::try_from(*v).ok(),
            _ => None,
        },
        p => named.iter().position(|n| *n == p).and_then(|i| u64::try_from(i).ok()),
    }
}

fn fused(t: &mut Terms, stem: &str, order: &str, d: T, b: T, c: T) -> Option<T> {
    let (x, y, z) = match order {
        "132" => (d, c, b),
        "213" => (b, d, c),
        "231" => (b, c, d),
        _ => return None,
    };
    let (x, z) = match stem {
        "fmadd" => (x, z),
        "fmsub" => (x, negate(t, z)),
        "fnmadd" => (negate(t, x), z),
        "fnmsub" => (negate(t, x), negate(t, z)),
        _ => return None,
    };
    Some(t.float(Fop::Fma, &[x, y, z]))
}

#[derive(Debug, Clone, Copy)]
enum Kind<'a> {
    Sqrt,
    Binary(Fop),
    Fused(&'a str, &'a str),
    Compare(u64),
}

fn classify<'a>(stem: &'a str, ops: &[Op]) -> Option<Kind<'a>> {
    if stem == "sqrt" {
        return Some(Kind::Sqrt);
    }
    if let Some(op) = binary(stem) {
        return Some(Kind::Binary(op));
    }
    if let Some(imm) = compare_imm(stem, ops) {
        return Some(Kind::Compare(imm));
    }
    let split = stem.len().checked_sub(3)?;
    let (kind, order) = (stem.get(..split)?, stem.get(split..)?);
    matches!(kind, "fmadd" | "fmsub" | "fnmadd" | "fnmsub").then_some(Kind::Fused(kind, order))
}

fn arithmetic(
    s: &mut State,
    t: &mut Terms,
    kind: Kind<'_>,
    ops: &[Op],
    sh: Shape,
    data: &Data,
    line: usize,
) -> Result<bool, Stop> {
    let (src1, src2) = sources(ops, sh);
    let (upper, a, b, c) = match kind {
        Kind::Sqrt if !sh.scalar => (None, None, ops.last().unwrap_or(src2), None),
        Kind::Sqrt => (Some(src1), None, src2, None),
        Kind::Binary(_) | Kind::Compare(_) => (Some(src1), Some(src1), src2, None),
        Kind::Fused(..) => (Some(&ops[0]), Some(&ops[0]), &ops[1], Some(&ops[2])),
    };
    let mut read = |op: Option<&Op>| -> Result<Bytes, Stop> {
        op.map_or_else(|| Ok(Bytes::new()), |o| read_lanes(s, t, o, sh, data, line))
    };
    let (base, a, b, c) = (read(upper)?, read(a)?, read(Some(b))?, read(c)?);
    let count = if sh.scalar { 1 } else { b.len() };
    let mut out = Vec::with_capacity(count);
    for i in 0..count {
        let r = match kind {
            Kind::Sqrt => Some(t.float(Fop::Sqrt, &[b[i]])),
            Kind::Binary(op) => Some(t.float(op, &[a[i], b[i]])),
            Kind::Fused(f, order) => fused(t, f, order, a[i], b[i], c[i]),
            Kind::Compare(imm) => {
                let p = predicate(t, imm, a[i], b[i]);
                let w = t.width(a[i]);
                let (ones, zero) = (t.c(u64::MAX, w), t.c(0, w));
                Some(t.ite(p, ones, zero))
            }
        };
        let Some(r) = r else {
            return Ok(false);
        };
        out.push(r);
    }
    if sh.scalar {
        out.extend(base.into_iter().skip(1));
    }
    store(s, t, ops, sh, &out, data, line)?;
    Ok(true)
}

fn moves(s: &mut State, t: &mut Terms, m: &str, ops: &[Op], data: &Data, line: usize) -> Result<bool, Stop> {
    let vex = m.starts_with('v');
    let base = if vex { &m[1..] } else { m };
    let size = match base {
        "movss" | "broadcastss" => 4,
        "movsd" | "broadcastsd" => 8,
        _ => return Ok(false),
    };
    if ops.len() < 2 {
        return Ok(false);
    }
    let zero = t.c(0, 8);
    if base.starts_with("broadcast") {
        let Op::Vec { bytes: n, .. } = ops[0] else {
            return Ok(false);
        };
        let one = vread(s, t, &ops[1], size, data, line)?;
        let bytes: Bytes = one.iter().copied().cycle().take(n).collect();
        vwrite(s, t, &ops[0], &bytes, true, data, line)?;
        return Ok(true);
    }
    match (&ops[0], ops.len()) {
        (Op::Mem { .. }, _) => {
            let low = vread(s, t, &ops[1], size, data, line)?;
            vwrite(s, t, &ops[0], &low, false, data, line)?;
        }
        (Op::Vec { .. }, 2) if matches!(ops[1], Op::Mem { .. }) => {
            let mut bytes = vread(s, t, &ops[1], size, data, line)?;
            pad(&mut bytes, 16, zero);
            vwrite(s, t, &ops[0], &bytes, vex, data, line)?;
        }
        (Op::Vec { .. }, k) => {
            let upper = if k == 3 { &ops[1] } else { &ops[0] };
            let mut bytes = vread(s, t, ops.last().unwrap_or(upper), size, data, line)?;
            bytes.extend(vread(s, t, upper, 16, data, line)?.into_iter().skip(size));
            vwrite(s, t, &ops[0], &bytes, vex, data, line)?;
        }
        _ => return Ok(false),
    }
    Ok(true)
}

pub fn step(s: &mut State, t: &mut Terms, m: &str, ops: &[Op], data: &Data, line: usize) -> Result<bool, Stop> {
    if moves(s, t, m, ops, data, line)? || super::x86p::shuffles(s, t, m, ops, data, line)? {
        return Ok(true);
    }
    let Some((stem, sh)) = shape(m, ops) else {
        return Ok(false);
    };
    match classify(stem, ops) {
        Some(kind) => arithmetic(s, t, kind, ops, sh, data, line),
        None => Ok(false),
    }
}
