use arrayvec::{ArrayString, ArrayVec};

use super::program::{Data, Insn, OPS, number, split_ops};
use super::state::{Flags, RODATA_BASE, State, Stop};
use super::term::{Bit, Cmp, Shift, T, Terms};
use super::x86::Next;

pub const LIST: usize = 4;
const MODIFIERS: [&str; 12] =
    ["lsl", "lsr", "asr", "ror", "uxtb", "uxth", "uxtw", "uxtx", "sxtb", "sxth", "sxtw", "sxtx"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum A<'a> {
    X { idx: usize, bits: u8, zero: bool },
    V { idx: usize, bytes: usize, elem: usize },
    Elem { idx: usize, size: usize, lane: usize },
    List { first: usize, count: usize, bytes: usize, elem: usize },
    Imm(i64),
    Mem { base: usize, offset: Offset<'a>, pre: bool },
    Mod(&'static str, u32),
    Lo12(&'a str),
    Word(&'a str),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Offset<'a> {
    Imm(i64),
    Reg { idx: usize, bits: u8, zero: bool, modifier: Option<(&'static str, u32)> },
    Lo12(&'a str),
    Invalid(&'a str),
}

fn arrangement(s: &str) -> Option<(usize, usize)> {
    Some(match s {
        "16b" => (16, 1),
        "8b" => (8, 1),
        "8h" => (16, 2),
        "4h" => (8, 2),
        "4s" => (16, 4),
        "2s" => (8, 4),
        "2d" => (16, 8),
        "b" => (1, 1),
        "h" => (2, 2),
        "s" => (4, 4),
        "1d" | "d" => (8, 8),
        _ => return None,
    })
}

pub fn reg(s: &str) -> Option<A<'static>> {
    let mut s = ArrayString::<16>::from(s.trim()).ok()?;
    s.make_ascii_lowercase();
    match s.as_str() {
        "sp" => return Some(A::X { idx: 31, bits: 64, zero: false }),
        "wsp" => return Some(A::X { idx: 31, bits: 32, zero: false }),
        "xzr" => return Some(A::X { idx: 31, bits: 64, zero: true }),
        "wzr" => return Some(A::X { idx: 31, bits: 32, zero: true }),
        "lr" => return Some(A::X { idx: 30, bits: 64, zero: false }),
        "fp" => return Some(A::X { idx: 29, bits: 64, zero: false }),
        _ => {}
    }
    if let Some((head, rest)) = s.split_once('.') {
        let idx: usize = head.strip_prefix('v')?.parse().ok()?;
        if let Some((arr, lane)) = rest.split_once('[') {
            let (_, size) = arrangement(arr)?;
            return Some(A::Elem { idx, size, lane: lane.trim_end_matches(']').parse().ok()? });
        }
        let (bytes, elem) = arrangement(rest)?;
        return Some(A::V { idx, bytes, elem });
    }
    let (kind, num) = s.split_at(1);
    let idx: usize = num.parse().ok().filter(|n| *n < 32)?;
    Some(match kind {
        "x" => A::X { idx, bits: 64, zero: false },
        "w" => A::X { idx, bits: 32, zero: false },
        "q" => A::V { idx, bytes: 16, elem: 16 },
        "d" => A::V { idx, bytes: 8, elem: 8 },
        "s" => A::V { idx, bytes: 4, elem: 4 },
        "h" => A::V { idx, bytes: 2, elem: 2 },
        "b" => A::V { idx, bytes: 1, elem: 1 },
        _ => return None,
    })
}

fn list(op: &str) -> A<'_> {
    let inner = op.trim_start_matches('{').trim_end_matches('}');
    let mut regs = split_ops(inner).into_iter().flatten().filter_map(reg).filter_map(|r| match r {
        A::V { idx, bytes, elem } => Some((idx, bytes, elem)),
        _ => None,
    });
    let Some((first, bytes, elem)) = regs.next() else {
        return A::List { first: 0, count: 0, bytes: 16, elem: 1 };
    };
    let (count, gap) = regs.fold((1, false), |(n, gap), (idx, ..)| (n + 1, gap || idx != (first + n) % 32));
    if gap || count > LIST { A::Word(op) } else { A::List { first, count, bytes, elem } }
}

pub fn parse(op: &str) -> A<'_> {
    let op = op.trim();
    if let Some(inner) = op.strip_prefix('[') {
        let pre = inner.ends_with('!');
        let inner = inner.trim_end_matches('!').trim_end_matches(']');
        let Some(parts) = split_ops(inner) else {
            return A::Word(op);
        };
        let base = match parts.first().and_then(|b| reg(b)) {
            Some(A::X { idx, .. }) => idx,
            _ => 31,
        };
        let offset = match parts.get(1).copied() {
            None => Offset::Imm(0),
            Some(p) if p.starts_with(":lo12:") => Offset::Lo12(p.trim_start_matches(":lo12:")),
            Some(p) => match (number(p), reg(p), parts.get(2).map(|m| modifier(m))) {
                (Some(n), ..) => Offset::Imm(n),
                (_, Some(A::X { idx, bits, zero }), None) => Offset::Reg { idx, bits, zero, modifier: None },
                (_, Some(A::X { idx, bits, zero }), Some(Some(m))) => {
                    Offset::Reg { idx, bits, zero, modifier: Some(m) }
                }
                _ => Offset::Invalid(p),
            },
        };
        return A::Mem { base, offset, pre };
    }
    if op.starts_with('{') {
        return list(op);
    }
    if let Some(l) = op.strip_prefix(":lo12:") {
        return A::Lo12(l);
    }
    if let Some(r) = reg(op) {
        return r;
    }
    if let Some(n) = number(op) {
        return A::Imm(n);
    }
    modifier(op).map_or(A::Word(op), |(m, amount)| A::Mod(m, amount))
}

fn modifier(s: &str) -> Option<(&'static str, u32)> {
    let mut it = s.split_whitespace();
    let name = it.next()?;
    let kind = MODIFIERS.iter().find(|k| k.eq_ignore_ascii_case(name))?;
    let amount = it.next().and_then(number).and_then(|n| u32::try_from(n).ok()).unwrap_or(0);
    Some((kind, amount))
}

pub fn read_x(s: &State, t: &mut Terms, a: &A) -> Option<T> {
    match a {
        A::X { zero: true, bits, .. } => Some(t.c(0, *bits)),
        A::X { idx, bits, .. } => Some(t.extract(s.gpr[*idx], 0, *bits)),
        A::Imm(v) => Some(t.c(v.cast_unsigned(), 64)),
        _ => None,
    }
}

pub fn write_x(s: &mut State, t: &mut Terms, a: &A, v: T) {
    if let A::X { idx, bits, zero: false } = a {
        let v = t.extract(v, 0, (*bits).min(t.width(v)));
        s.gpr[*idx] = t.zext(v, 64);
    }
}

pub fn address(s: &mut State, t: &mut Terms, a: &A, post: Option<i64>, data: &Data, line: usize) -> Result<u64, Stop> {
    let A::Mem { base, offset, pre } = a else {
        return Err(Stop::Unsupported { line, what: "expected memory operand".into() });
    };
    let b = s.gpr[*base];
    let off = match offset {
        Offset::Imm(n) => t.c(n.cast_unsigned(), 64),
        Offset::Lo12(l) => {
            let low = symbol(data, l, line)? & 0xfff;
            t.c(low, 64)
        }
        Offset::Invalid(what) => {
            return Err(Stop::Unsupported { line, what: format!("memory offset `{what}`") });
        }
        Offset::Reg { idx, bits, zero, modifier: m } => {
            let r = A::X { idx: *idx, bits: *bits, zero: *zero };
            let v = read_x(s, t, &r).ok_or(Stop::Unsupported { line, what: "index register".into() })?;
            let v = match m {
                Some(("sxtw", _)) => t.sext(v, 64),
                _ => t.zext(v, 64),
            };
            let sh = m.map_or(0, |(_, n)| n);
            t.shl_c(v, sh)
        }
    };
    let addr = t.add(b, off);
    if *pre {
        s.gpr[*base] = addr;
    }
    if let Some(n) = post {
        let step = t.c(n.cast_unsigned(), 64);
        s.gpr[*base] = t.add(b, step);
    }
    s.locate(t, if post.is_some() { b } else { addr }, line)
}

pub fn symbol(data: &Data, label: &str, line: usize) -> Result<u64, Stop> {
    data.get(label)
        .map(|o| RODATA_BASE + o)
        .ok_or_else(|| Stop::Unsupported { line, what: format!("unknown symbol `{label}`") })
}

pub fn cond(s: &State, t: &mut Terms, cc: &str, line: usize) -> Result<T, Stop> {
    let (z, c, n, lt) = match s.flags {
        Flags::Sub { a, b } => {
            let r = t.sub(a, b);
            let lo = t.cmp(Cmp::Ult, a, b);
            (t.eq(a, b), t.not(lo), t.msb(r), t.cmp(Cmp::Slt, a, b))
        }
        Flags::Add { a, r } => {
            let zero = t.c(0, t.width(r));
            let m = t.msb(r);
            (t.eq(r, zero), t.cmp(Cmp::Ult, r, a), m, m)
        }
        Flags::Logic { r } => {
            let zero = t.c(0, t.width(r));
            let m = t.msb(r);
            (t.eq(r, zero), t.c(0, 1), m, m)
        }
        Flags::Pred { n, z, c } => (z, c, n, n),
        Flags::Bits { .. } => return Err(Stop::Unsupported { line, what: "x86 mask flags on AArch64".into() }),
        Flags::Unset => return Err(Stop::Unsupported { line, what: "branch on unset flags".into() }),
    };
    let nz = t.not(z);
    let hi = t.bits(Bit::And, c, nz);
    let le = t.bits(Bit::Or, lt, z);
    Ok(match cc {
        "eq" | "none" => z,
        "ne" | "any" => nz,
        "hs" | "cs" | "nlast" => c,
        "lo" | "cc" | "last" => t.not(c),
        "hi" => hi,
        "ls" => t.not(hi),
        "mi" | "first" => n,
        "pl" => t.not(n),
        "lt" => lt,
        "ge" => t.not(lt),
        "le" => le,
        "gt" => t.not(le),
        "al" => t.c(1, 1),
        other => return Err(Stop::Unsupported { line, what: format!("condition `{other}`") }),
    })
}

pub fn shifted(t: &mut Terms, v: T, m: Option<&A>) -> T {
    match m {
        Some(A::Mod(k, n)) => {
            let w = t.width(v);
            match *k {
                "lsl" => t.shl_c(v, *n),
                "lsr" => t.lshr_c(v, *n),
                "asr" => {
                    let s = t.c(u64::from(*n), w);
                    t.shift(Shift::Ashr, v, s)
                }
                kind => {
                    let from = match &kind[kind.len() - 1..] {
                        "b" => 8,
                        "h" => 16,
                        "w" => 32,
                        _ => 64,
                    };
                    let low = t.extract(v, 0, from.min(w));
                    let ext = if kind.starts_with('s') { t.sext(low, w) } else { t.zext(low, w) };
                    t.shl_c(ext, *n)
                }
            }
        }
        _ => v,
    }
}

pub fn step<'a>(s: &mut State, t: &mut Terms, insn: &Insn<'a>, data: &Data) -> Result<Next<'a>, Stop> {
    let ops: ArrayVec<A<'a>, OPS> = insn.ops.iter().map(|&o| parse(o)).collect();
    let (m, line) = (&*insn.mnemonic, insn.line);
    if super::sve::step(s, t, m, &insn.ops, data, line)?
        || super::a64f::step(s, t, m, &ops, line)?
        || super::a64v::step(s, t, m, &ops, data, line)?
    {
        return Ok(Next::Fall);
    }
    super::a64s::step(s, t, m, &ops, data, line)
}
