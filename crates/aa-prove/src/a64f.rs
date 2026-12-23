use super::a64::A;
use super::float::Fop;
use super::simd::{filled, lanes, split};
use super::state::{Bytes, State, Stop};
use super::term::{Bit, T, Terms};

fn binary(m: &str) -> Option<Fop> {
    Some(match m {
        "fadd" => Fop::Add,
        "fsub" => Fop::Sub,
        "fmul" => Fop::Mul,
        "fdiv" => Fop::Div,
        "fmax" => Fop::Max,
        "fmin" => Fop::Min,
        "fmaxnm" => Fop::MaxNum,
        "fminnm" => Fop::MinNum,
        _ => return None,
    })
}

fn reduction(m: &str) -> Option<Fop> {
    Some(match m {
        "fmaxv" => Fop::Max,
        "fminv" => Fop::Min,
        "fmaxnmv" => Fop::MaxNum,
        "fminnmv" => Fop::MinNum,
        _ => return None,
    })
}

fn negate(t: &mut Terms, x: T) -> T {
    let w = t.width(x);
    let sign = t.c(1u64 << (w - 1), w);
    t.bits(Bit::Xor, x, sign)
}

fn absolute(t: &mut Terms, x: T) -> T {
    let w = t.width(x);
    let rest = t.c((1u64 << (w - 1)) - 1, w);
    t.bits(Bit::And, x, rest)
}

fn operand(s: &State, t: &mut Terms, a: &A, count: usize) -> Option<Bytes> {
    match a {
        A::V { idx, bytes, elem } => Some(lanes(t, &s.vreg[*idx][..*bytes], *elem)),
        A::Elem { idx, size, lane } => {
            let one = lanes(t, &s.vreg[*idx][lane * size..(lane + 1) * size], *size);
            Some(filled(one[0], count))
        }
        _ => None,
    }
}

fn tree(t: &mut Terms, op: Fop, xs: &[T]) -> T {
    if xs.len() == 1 {
        return xs[0];
    }
    let (lo, hi) = xs.split_at(xs.len() / 2);
    let (a, b) = (tree(t, op, lo), tree(t, op, hi));
    t.float(op, &[a, b])
}

fn compare(t: &mut Terms, m: &str, a: T, b: T) -> Option<T> {
    let c = match m {
        "fcmeq" => t.float(Fop::Eq, &[a, b]),
        "fcmgt" => t.float(Fop::Lt, &[b, a]),
        "fcmge" => t.float(Fop::Le, &[b, a]),
        "fcmlt" => t.float(Fop::Lt, &[a, b]),
        "fcmle" => t.float(Fop::Le, &[a, b]),
        _ => return None,
    };
    let w = t.width(a);
    let (ones, zero) = (t.c(u64::MAX, w), t.c(0, w));
    Some(t.ite(c, ones, zero))
}

fn lanewise(s: &State, t: &mut Terms, m: &str, ops: &[A], count: usize, elem: usize) -> Option<Bytes> {
    let a = operand(s, t, ops.get(1)?, count)?;
    let zero = t.c(0, u8::try_from(elem * 8).ok()?);
    let b = match ops.get(2) {
        Some(o @ (A::V { .. } | A::Elem { .. })) => operand(s, t, o, count)?,
        _ if m.starts_with("fcm") || ops.len() == 2 => filled(zero, count),
        _ => return None,
    };
    let dst = operand(s, t, &ops[0], count)?;
    let c = ops.get(3).and_then(|o| operand(s, t, o, count));
    (0..count)
        .map(|i| match m {
            "fsqrt" => Some(t.float(Fop::Sqrt, &[a[i]])),
            "fneg" => Some(negate(t, a[i])),
            "fabs" => Some(absolute(t, a[i])),
            "fmla" => Some(t.float(Fop::Fma, &[a[i], b[i], dst[i]])),
            "fmls" => {
                let na = negate(t, a[i]);
                Some(t.float(Fop::Fma, &[na, b[i], dst[i]]))
            }
            "fmadd" | "fmsub" | "fnmadd" | "fnmsub" => {
                let c = c.as_ref()?[i];
                let (x, z) = match m {
                    "fmadd" => (a[i], c),
                    "fmsub" => (negate(t, a[i]), c),
                    "fnmadd" => (negate(t, a[i]), negate(t, c)),
                    _ => (a[i], negate(t, c)),
                };
                Some(t.float(Fop::Fma, &[x, b[i], z]))
            }
            _ => binary(m).map(|op| t.float(op, &[a[i], b[i]])).or_else(|| compare(t, m, a[i], b[i])),
        })
        .collect()
}

pub fn step(s: &mut State, t: &mut Terms, m: &str, ops: &[A], line: usize) -> Result<bool, Stop> {
    let Some(&A::V { idx, bytes, elem }) = ops.first() else {
        return Ok(false);
    };
    if !m.starts_with('f') || matches!(m, "fmov") {
        return Ok(false);
    }
    let un = |what: &str| Stop::Unsupported { line, what: format!("AArch64 float `{m}` {what}") };
    let result: Bytes = match (m, ops.get(1)) {
        ("faddp", Some(src @ A::V { bytes: sb, elem: se, .. })) if ops.len() == 2 => {
            let a = operand(s, t, src, sb / se).ok_or_else(|| un("source"))?;
            filled(t.float(Fop::Add, &[a[0], a[1]]), 1)
        }
        ("faddp", Some(src)) => {
            let count = bytes / elem;
            let a = operand(s, t, src, count).ok_or_else(|| un("source"))?;
            let b = ops.get(2).and_then(|o| operand(s, t, o, count)).ok_or_else(|| un("source"))?;
            let all: Bytes = a.into_iter().chain(b).collect();
            all.chunks(2).map(|p| t.float(Fop::Add, &[p[0], p[1]])).collect()
        }
        (_, Some(src @ A::V { bytes: sb, elem: se, .. })) if reduction(m).is_some() => {
            let a = operand(s, t, src, sb / se).ok_or_else(|| un("source"))?;
            filled(tree(t, reduction(m).unwrap_or(Fop::Max), &a), 1)
        }
        ("fcvtl" | "fcvtl2", Some(A::V { idx: from, .. })) => {
            let start = if m == "fcvtl2" { 8 } else { 0 };
            let half = lanes(t, &s.vreg[*from][start..start + 8], 4);
            half.into_iter().map(|x| t.float(Fop::Widen, &[x])).collect()
        }
        ("fcvt", Some(A::V { idx: from, bytes: 4, .. })) if elem == 8 => {
            let one = lanes(t, &s.vreg[*from][..4], 4);
            filled(t.float(Fop::Widen, &[one[0]]), 1)
        }
        _ => match lanewise(s, t, m, ops, bytes / elem, elem) {
            Some(out) => out,
            None => return Ok(false),
        },
    };
    let out = split(t, &result);
    let zero = t.c(0, 8);
    s.vreg[idx].iter_mut().enumerate().for_each(|(i, b)| *b = out.get(i).copied().unwrap_or(zero));
    Ok(true)
}
