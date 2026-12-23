use arrayvec::ArrayVec;

use super::program::{Data, Insn, OPS, number};
use super::simd::own;
use super::state::{Bytes, Flags, State, Stop};
use super::term::{Cmp, Shift, T, Terms};
use super::x86k::{Masking, decorations};
use super::x86v;

pub const GPR_NAMES: [[&str; 4]; 16] = [
    ["rax", "eax", "ax", "al"],
    ["rcx", "ecx", "cx", "cl"],
    ["rdx", "edx", "dx", "dl"],
    ["rbx", "ebx", "bx", "bl"],
    ["rsp", "esp", "sp", "spl"],
    ["rbp", "ebp", "bp", "bpl"],
    ["rsi", "esi", "si", "sil"],
    ["rdi", "edi", "di", "dil"],
    ["r8", "r8d", "r8w", "r8b"],
    ["r9", "r9d", "r9w", "r9b"],
    ["r10", "r10d", "r10w", "r10b"],
    ["r11", "r11d", "r11w", "r11b"],
    ["r12", "r12d", "r12w", "r12b"],
    ["r13", "r13d", "r13w", "r13b"],
    ["r14", "r14d", "r14w", "r14b"],
    ["r15", "r15d", "r15w", "r15b"],
];
const WIDTHS: [u8; 4] = [64, 32, 16, 8];

#[derive(Debug, Clone, Copy)]
pub enum Op<'a> {
    Gpr { idx: usize, bits: u8, high: bool },
    Vec { idx: usize, bytes: usize },
    Mask(usize),
    Imm(i64),
    Mem { base: Option<usize>, index: Option<(usize, u64)>, disp: i64, label: Option<&'a str>, size: Option<usize> },
    Label(&'a str),
}

#[derive(Debug, Clone, Copy)]
pub enum Next<'a> {
    Fall,
    Jump(&'a str),
    Branch(T, &'a str),
    Ret,
}

pub fn gpr(name: &str) -> Option<(usize, u8, bool)> {
    let high = ["ah", "ch", "dh", "bh"].iter().position(|h| *h == name).map(|i| (i, 8, true));
    high.or_else(|| {
        GPR_NAMES
            .iter()
            .enumerate()
            .find_map(|(i, names)| names.iter().position(|n| *n == name).map(|w| (i, WIDTHS[w], false)))
    })
}

fn vreg(name: &str) -> Option<(usize, usize)> {
    [("xmm", 16), ("ymm", 32), ("zmm", 64)]
        .iter()
        .find_map(|(p, bytes)| name.strip_prefix(p).and_then(|n| n.parse().ok()).map(|i| (i, *bytes)))
}

pub fn parse(op: &str) -> Op<'_> {
    let op = op.trim();
    let size =
        [("byte", 1), ("word", 2), ("dword", 4), ("qword", 8), ("xmmword", 16), ("ymmword", 32), ("zmmword", 64)]
            .iter()
            .find(|(k, _)| op.strip_prefix(k).is_some_and(|r| r.starts_with(" ptr")))
            .map(|(_, s)| *s);
    if let Some(open) = op.find('[') {
        let inner = op[open + 1..].trim_end_matches(']');
        return mem(inner, size);
    }
    if let Some((idx, bits, high)) = gpr(op) {
        return Op::Gpr { idx, bits, high };
    }
    if let Some((idx, bytes)) = vreg(op) {
        return Op::Vec { idx, bytes };
    }
    if let Some(k) = op.strip_prefix('k').and_then(|n| n.parse().ok()).filter(|&k: &usize| k < 8) {
        return Op::Mask(k);
    }
    number(op).map_or_else(|| Op::Label(op), Op::Imm)
}

fn mem(inner: &str, size: Option<usize>) -> Op<'_> {
    let (mut base, mut index, mut disp, mut label, mut neg) = (None, None, 0i64, None, false);
    for chunk in inner.split_inclusive(['+', '-']) {
        let (body, minus) =
            chunk.strip_suffix('-').map_or((chunk.strip_suffix('+').unwrap_or(chunk), false), |b| (b, true));
        let (term, negative) = (body.trim(), neg);
        neg = minus;
        if term.is_empty() {
            continue;
        }
        match (term.split_once('*'), gpr(term), number(term)) {
            (Some((x, y)), _, _) => {
                let (x, y) = (x.trim(), y.trim());
                let scaled = gpr(x).zip(y.parse().ok()).or_else(|| gpr(y).zip(x.parse().ok()));
                match scaled {
                    Some(((i, ..), k)) => index = Some((i, k)),
                    None => label = Some(term),
                }
            }
            (None, Some((i, ..)), _) if base.is_none() => base = Some(i),
            (None, Some((i, ..)), _) => index = Some((i, 1)),
            (None, None, Some(n)) => disp += if negative { -n } else { n },
            (None, None, None) if term == "rip" => {}
            (None, None, None) => label = Some(term),
        }
    }
    Op::Mem { base, index, disp, label, size }
}

pub fn address(s: &State, t: &mut Terms, op: &Op<'_>, data: &Data<'_>, line: usize) -> Result<u64, Stop> {
    let sum = effective(s, t, op, data, line)?;
    s.locate(t, sum, line)
}

pub fn effective(s: &State, t: &mut Terms, op: &Op<'_>, data: &Data<'_>, line: usize) -> Result<T, Stop> {
    let Op::Mem { base, index, disp, label, .. } = op else {
        return Err(Stop::Unsupported { line, what: "expected a memory operand".into() });
    };
    let mut parts: ArrayVec<T, 4> = ArrayVec::new();
    parts.push(t.c(disp.cast_unsigned(), 64));
    parts.extend(base.map(|b| s.gpr[b]));
    if let Some((i, k)) = index {
        let scale = t.c(*k, 64);
        parts.push(t.mul(s.gpr[*i], scale));
    }
    if let Some(l) = label {
        let off = data.get(l).ok_or_else(|| Stop::Unsupported { line, what: format!("unknown symbol `{l}`") })?;
        parts.push(t.c(super::state::RODATA_BASE + off, 64));
    }
    Ok(t.add_n(&parts))
}

pub fn read_gpr(s: &State, t: &mut Terms, idx: usize, bits: u8, high: bool) -> T {
    t.extract(s.gpr[idx], if high { 8 } else { 0 }, bits)
}

pub fn write_gpr(s: &mut State, t: &mut Terms, idx: usize, bits: u8, high: bool, v: T) {
    let old = s.gpr[idx];
    s.gpr[idx] = match (bits, high) {
        (64, _) => v,
        (32, _) => t.zext(v, 64),
        (8, true) => {
            let (hi, lo) = (t.extract(old, 16, 48), t.extract(old, 0, 8));
            let mid = t.concat(v, lo);
            t.concat(hi, mid)
        }
        (w, _) => {
            let hi = t.extract(old, w, 64 - w);
            t.concat(hi, v)
        }
    };
}

pub fn op_bits(op: &Op<'_>) -> Option<u8> {
    match op {
        Op::Gpr { bits, .. } => Some(*bits),
        Op::Mem { size: Some(n), .. } => u8::try_from(n * 8).ok(),
        _ => None,
    }
}

pub fn read(s: &State, t: &mut Terms, op: &Op<'_>, w: u8, data: &Data<'_>, line: usize) -> Result<T, Stop> {
    match op {
        Op::Gpr { idx, bits, high } => Ok(read_gpr(s, t, *idx, *bits, *high)),
        Op::Imm(v) => Ok(t.c(v.cast_unsigned(), w)),
        Op::Mem { .. } => {
            let a = address(s, t, op, data, line)?;
            let bytes = s.load(t, a, u64::from(w / 8), line)?;
            Ok(super::simd::lanes(t, &bytes, bytes.len())[0])
        }
        Op::Vec { idx, .. } => {
            let bytes: Bytes = own(&s.vreg[*idx][..usize::from(w / 8)]);
            Ok(super::simd::lanes(t, &bytes, bytes.len())[0])
        }
        Op::Mask(k) => Ok(t.extract(s.gpr[super::x86k::KBASE + k], 0, w)),
        Op::Label(l) => Err(Stop::Unsupported { line, what: format!("`{l}` used as a value") }),
    }
}

pub fn write(s: &mut State, t: &mut Terms, op: &Op<'_>, v: T, data: &Data<'_>, line: usize) -> Result<(), Stop> {
    match op {
        Op::Gpr { idx, bits, high } => {
            write_gpr(s, t, *idx, *bits, *high, v);
            Ok(())
        }
        Op::Mem { .. } => {
            let a = address(s, t, op, data, line)?;
            let bytes = super::simd::lane_bytes(t, v);
            s.store(t, a, &bytes, line)
        }
        _ => Err(Stop::Unsupported { line, what: "cannot write this operand".into() }),
    }
}

pub fn cond(s: &State, t: &mut Terms, cc: &str, line: usize) -> Result<T, Stop> {
    let zero = |t: &mut Terms, r: T| {
        let z = t.c(0, t.width(r));
        t.eq(r, z)
    };
    let (z, c, sgn, lt) = match s.flags {
        Flags::Sub { a, b } => {
            let r = t.sub(a, b);
            (t.eq(a, b), t.cmp(Cmp::Ult, a, b), t.msb(r), t.cmp(Cmp::Slt, a, b))
        }
        Flags::Add { a, r } => {
            let s = t.msb(r);
            (zero(t, r), t.cmp(Cmp::Ult, r, a), s, s)
        }
        Flags::Logic { r } => {
            let s = t.msb(r);
            (zero(t, r), t.c(0, 1), s, s)
        }
        Flags::Bits { z, c } => (z, c, t.c(0, 1), t.c(0, 1)),
        Flags::Pred { .. } => return Err(Stop::Unsupported { line, what: "SVE flags on x86".into() }),
        Flags::Unset => return Err(Stop::Unsupported { line, what: "branch on unset flags".into() }),
    };
    let not = |t: &mut Terms, x: T| t.not(x);
    Ok(match cc {
        "e" | "z" => z,
        "ne" | "nz" => not(t, z),
        "b" | "c" | "nae" => c,
        "ae" | "nb" | "nc" => not(t, c),
        "be" | "na" => t.bits(super::term::Bit::Or, c, z),
        "a" | "nbe" => {
            let be = t.bits(super::term::Bit::Or, c, z);
            not(t, be)
        }
        "s" => sgn,
        "ns" => not(t, sgn),
        "l" | "nge" => lt,
        "ge" | "nl" => not(t, lt),
        "le" | "ng" => t.bits(super::term::Bit::Or, lt, z),
        "g" | "nle" => {
            let le = t.bits(super::term::Bit::Or, lt, z);
            not(t, le)
        }
        other => return Err(Stop::Unsupported { line, what: format!("condition `{other}`") }),
    })
}

pub fn step<'a>(s: &mut State, t: &mut Terms, insn: &Insn<'a>, data: &Data<'_>) -> Result<Next<'a>, Stop> {
    let mut masking = Masking::default();
    let ops: ArrayVec<Op<'a>, OPS> = insn
        .ops
        .iter()
        .map(|&o| {
            let (bare, mk) = decorations(o);
            if mk.k.is_some() || mk.zero || mk.unknown {
                masking = mk;
            }
            parse(bare)
        })
        .collect();
    let m = &*insn.mnemonic;
    let line = insn.line;
    if super::x86k::step(s, t, m, &ops, masking, data, line)?
        || super::x86f::step(s, t, m, &ops, data, line)?
        || x86v::step(s, t, m, &ops, data, line)?
    {
        return Ok(Next::Fall);
    }
    super::x86s::step(s, t, m, &ops, data, line)
}

pub fn shift_kind(m: &str) -> Option<Shift> {
    match m {
        "shl" | "sal" => Some(Shift::Shl),
        "shr" => Some(Shift::Lshr),
        "sar" => Some(Shift::Ashr),
        _ => None,
    }
}
