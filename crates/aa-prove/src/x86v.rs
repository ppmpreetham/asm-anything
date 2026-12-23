use super::program::Data;
use super::simd::{lane_bytes, lanes, map, own, pad, split, zip};
use super::state::{Bytes, State, Stop, VBYTES};
use super::term::{Bit, Cmp, Shift, T, Terms};
use super::x86::{Op, address, read_gpr, write_gpr};
use super::x86p::per128;

pub fn vread(s: &State, t: &mut Terms, op: &Op, n: usize, data: &Data, line: usize) -> Result<Bytes, Stop> {
    match op {
        Op::Vec { idx, .. } => Ok(own(&s.vreg[*idx][..n])),
        Op::Mem { .. } => {
            let a = address(s, t, op, data, line)?;
            s.load(t, a, u64::try_from(n).unwrap_or(u64::MAX), line)
        }
        Op::Gpr { idx, bits, high } => {
            let v = read_gpr(s, t, *idx, *bits, *high);
            Ok(lane_bytes(t, v).into_iter().take(n).collect())
        }
        _ => Err(Stop::Unsupported { line, what: "vector operand".into() }),
    }
}

pub fn vwrite(
    s: &mut State,
    t: &mut Terms,
    op: &Op,
    bytes: &[T],
    zero_upper: bool,
    data: &Data,
    line: usize,
) -> Result<(), Stop> {
    match op {
        Op::Vec { idx, .. } => {
            let zero = t.c(0, 8);
            let reg = &mut s.vreg[*idx];
            reg.iter_mut().enumerate().for_each(|(i, b)| {
                if let Some(&v) = bytes.get(i) {
                    *b = v;
                } else if zero_upper {
                    *b = zero;
                }
            });
            Ok(())
        }
        Op::Mem { .. } => {
            let a = address(s, t, op, data, line)?;
            s.store(t, a, bytes, line)
        }
        Op::Gpr { idx, bits, high } => {
            let v = lanes(t, bytes, bytes.len())[0];
            write_gpr(s, t, *idx, *bits, *high, v);
            Ok(())
        }
        _ => Err(Stop::Unsupported { line, what: "vector destination".into() }),
    }
}

pub(crate) fn bytes_of(op: &Op, fallback: usize) -> usize {
    match op {
        Op::Vec { bytes, .. } => *bytes,
        Op::Mem { size: Some(n), .. } => *n,
        _ => fallback,
    }
}

type LaneFn = fn(&mut Terms, T, T) -> T;

fn lane_op(name: &str) -> Option<(usize, LaneFn)> {
    let size = |c: char| match c {
        'b' => Some(1),
        'w' => Some(2),
        'd' => Some(4),
        'q' => Some(8),
        _ => None,
    };
    let last = name.chars().last().unwrap_or('q');
    let f: LaneFn = match name {
        "pxor" | "pxord" | "pxorq" | "xorps" | "xorpd" => |t, a, b| t.bits(Bit::Xor, a, b),
        "pand" | "pandd" | "pandq" | "andps" | "andpd" => |t, a, b| t.bits(Bit::And, a, b),
        "por" | "pord" | "porq" | "orps" | "orpd" => |t, a, b| t.bits(Bit::Or, a, b),
        "pandn" | "pandnd" | "pandnq" | "andnps" => |t, a, b| {
            let na = t.not(a);
            t.bits(Bit::And, na, b)
        },
        _ if name.starts_with("padd") && name.len() == 5 => |t, a, b| t.add(a, b),
        _ if name.starts_with("psub") && name.len() == 5 => |t, a, b| t.sub(a, b),
        _ if name.starts_with("pcmpeq") => |t, a, b| {
            let c = t.eq(a, b);
            let w = t.width(a);
            let (ones, zero) = (t.c(u64::MAX, w), t.c(0, w));
            t.ite(c, ones, zero)
        },
        _ if name.starts_with("pcmpgt") => |t, a, b| {
            let c = t.cmp(Cmp::Slt, b, a);
            let w = t.width(a);
            let (ones, zero) = (t.c(u64::MAX, w), t.c(0, w));
            t.ite(c, ones, zero)
        },
        _ if name.starts_with("pmaxu") => |t, a, b| {
            let lt = t.cmp(Cmp::Ult, a, b);
            t.ite(lt, b, a)
        },
        _ if name.starts_with("pminu") => |t, a, b| {
            let lt = t.cmp(Cmp::Ult, a, b);
            t.ite(lt, a, b)
        },
        _ if name.starts_with("pmull") => |t, a, b| t.mul(a, b),
        _ => return None,
    };
    let lane = if matches!(
        name,
        "pxor" | "pand" | "por" | "pandn" | "xorps" | "xorpd" | "andps" | "andpd" | "orps" | "orpd" | "andnps"
    ) {
        8
    } else {
        size(last)?
    };
    Some((lane, f))
}

pub(crate) fn widen(t: &mut Terms, m: &str) -> Option<(usize, usize, bool)> {
    let sign = m.contains("pmovsx");
    let kind = m.trim_start_matches('v').trim_start_matches("pmovzx").trim_start_matches("pmovsx");
    let sz = |c: u8| match c {
        b'b' => Some(1),
        b'w' => Some(2),
        b'd' => Some(4),
        b'q' => Some(8),
        _ => None,
    };
    let _ = &t;
    let k = kind.as_bytes();
    if k.len() != 2 || !(m.contains("pmovzx") || sign) {
        return None;
    }
    Some((sz(k[0])?, sz(k[1])?, sign))
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct Ctx<'a> {
    pub base: &'a str,
    pub vex: bool,
    pub ops: &'a [Op<'a>],
    pub dst_n: usize,
    pub src_ix: usize,
    pub data: &'a Data<'a>,
    pub line: usize,
}

pub fn step(s: &mut State, t: &mut Terms, m: &str, ops: &[Op], data: &Data, line: usize) -> Result<bool, Stop> {
    let vex = m.starts_with('v');
    dispatch(s, t, if vex { &m[1..] } else { m }, vex, ops, data, line)
}

pub fn dispatch(
    s: &mut State,
    t: &mut Terms,
    base: &str,
    vex: bool,
    ops: &[Op],
    data: &Data,
    line: usize,
) -> Result<bool, Stop> {
    let dst_n = ops.first().map_or(16, |o| bytes_of(o, 16)).min(VBYTES);
    let cx = Ctx { base, vex, ops, dst_n, src_ix: usize::from(vex && ops.len() >= 3), data, line };
    Ok(moves(s, t, cx)? || super::x86p::permute(s, t, cx)? || lanes_or_shifts(s, t, cx)?)
}

fn moves(s: &mut State, t: &mut Terms, cx: Ctx<'_>) -> Result<bool, Stop> {
    let Ctx { base, vex, ops, dst_n, data, line, .. } = cx;
    match base {
        "zeroupper" | "zeroall" => {
            let zero = t.c(0, 8);
            let from = if base == "zeroall" { 0 } else { 16 };
            s.vreg.iter_mut().take(16).for_each(|r| r[from..].iter_mut().for_each(|b| *b = zero));
        }
        "movdqu" | "movdqa" | "movups" | "movaps" | "movupd" | "movapd" | "movdqu8" | "movdqu16" | "movdqu32"
        | "movdqu64" | "movdqa32" | "movdqa64" => {
            let n = if matches!(ops[0], Op::Mem { .. }) { bytes_of(&ops[1], 16) } else { dst_n };
            let bytes = vread(s, t, &ops[1], n, data, line)?;
            vwrite(s, t, &ops[0], &bytes, vex, data, line)?;
        }
        "movd" | "movq" => {
            let k = if base == "movd" { 4 } else { 8 };
            let mut bytes = vread(s, t, &ops[1], k, data, line)?;
            if matches!(ops[0], Op::Vec { .. }) {
                let zero = t.c(0, 8);
                pad(&mut bytes, 16, zero);
            }
            vwrite(s, t, &ops[0], &bytes, vex, data, line)?;
        }
        _ => return Ok(false),
    }
    Ok(true)
}

fn lanes_or_shifts(s: &mut State, t: &mut Terms, cx: Ctx<'_>) -> Result<bool, Stop> {
    let Ctx { base, vex, ops, dst_n, src_ix, data, line } = cx;
    if let Some((from, to, sign)) = widen(t, base) {
        let count = dst_n / to;
        let src = vread(s, t, &ops[1], count * from, data, line)?;
        let el = lanes(t, &src, from);
        let w = u8::try_from(to * 8).unwrap_or(64);
        let out: Bytes = el.into_iter().map(|e| if sign { t.sext(e, w) } else { t.zext(e, w) }).collect();
        let r = split(t, &out);
        vwrite(s, t, &ops[0], &r, vex, data, line)?;
        return Ok(true);
    }
    if let Some((size, f)) = lane_op(base) {
        let a = vread(s, t, &ops[src_ix], dst_n, data, line)?;
        let b = vread(s, t, &ops[src_ix + 1], dst_n, data, line)?;
        let r = zip(t, &a, &b, size, f);
        vwrite(s, t, &ops[0], &r, vex, data, line)?;
        return Ok(true);
    }
    let shift = match base {
        "psrlw" | "psrld" | "psrlq" => Some(Shift::Lshr),
        "psllw" | "pslld" | "psllq" => Some(Shift::Shl),
        "psraw" | "psrad" => Some(Shift::Ashr),
        _ => None,
    };
    let Some(Op::Imm(n)) = ops.last() else { return Ok(false) };
    let n = n.cast_unsigned();
    if let Some(kind) = shift {
        let size = match base.as_bytes().last() {
            Some(b'w') => 2,
            Some(b'd') => 4,
            Some(b'q') => 8,
            _ => return Ok(false),
        };
        let a = vread(s, t, &ops[src_ix], dst_n, data, line)?;
        let r = map(t, &a, size, |t, x| {
            let k = t.c(n, t.width(x));
            t.shift(kind, x, k)
        });
        vwrite(s, t, &ops[0], &r, vex, data, line)?;
        return Ok(true);
    }
    if base == "psrldq" || base == "pslldq" {
        let a = vread(s, t, &ops[src_ix], dst_n, data, line)?;
        let zero = t.c(0, 8);
        let k = usize::try_from(n).unwrap_or(16).min(16);
        let r = per128(&a, &mut |c| {
            (0..16)
                .map(|i| {
                    let j = if base == "psrldq" { i + k } else { i.wrapping_sub(k) };
                    c.get(j).copied().filter(|_| base == "psrldq" || i >= k).unwrap_or(zero)
                })
                .collect()
        });
        vwrite(s, t, &ops[0], &r, vex, data, line)?;
        return Ok(true);
    }
    Ok(false)
}
