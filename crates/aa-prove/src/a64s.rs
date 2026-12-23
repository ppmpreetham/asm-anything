use arrayvec::ArrayVec;

use super::a64::{A, address, cond, read_x, shifted, symbol, write_x};
use super::program::{Data, OPS};
use super::simd::{lane_bytes, lanes};
use super::state::{Flags, State, Stop};
use super::term::{Bit, Shift, T, Terms};
use super::x86::Next;

fn unsupported(line: usize, what: &str) -> Stop {
    Stop::Unsupported { line, what: what.to_owned() }
}

fn label<'a>(ops: &[A<'a>], i: usize, line: usize) -> Result<&'a str, Stop> {
    match ops.get(i) {
        Some(&A::Word(l)) => Ok(l),
        _ => Err(unsupported(line, "branch without label")),
    }
}

fn width(ops: &[A]) -> u8 {
    match ops.first() {
        Some(A::X { bits, .. }) => *bits,
        _ => 64,
    }
}

fn operand(s: &State, t: &mut Terms, ops: &[A], i: usize, w: u8, data: &Data, line: usize) -> Result<T, Stop> {
    let v = match ops.get(i) {
        Some(A::Lo12(l)) => t.c(symbol(data, l, line)? & 0xfff, w),
        Some(A::Imm(n)) => {
            let k = match ops.get(i + 1) {
                Some(A::Mod("lsl", sh)) => n.cast_unsigned() << sh,
                _ => n.cast_unsigned(),
            };
            return Ok(t.c(k, w));
        }
        Some(a) => read_x(s, t, a).ok_or_else(|| unsupported(line, "operand"))?,
        None => return Err(unsupported(line, "missing operand")),
    };
    let v = shifted(t, v, ops.get(i + 1));
    Ok(t.zext(v, w))
}

fn three(s: &mut State, t: &mut Terms, m: &str, ops: &[A], data: &Data, line: usize) -> Result<(), Stop> {
    let w = width(ops);
    let a = operand(s, t, ops, 1, w, data, line)?;
    let b = operand(s, t, ops, 2, w, data, line)?;
    let r = match m {
        "add" | "adds" => t.add(a, b),
        "sub" | "subs" => t.sub(a, b),
        "and" | "ands" => t.bits(Bit::And, a, b),
        "orr" => t.bits(Bit::Or, a, b),
        "eor" => t.bits(Bit::Xor, a, b),
        "bic" | "bics" => {
            let nb = t.not(b);
            t.bits(Bit::And, a, nb)
        }
        "orn" => {
            let nb = t.not(b);
            t.bits(Bit::Or, a, nb)
        }
        "mul" => t.mul(a, b),
        "lsl" | "lsr" | "asr" => {
            let kind = match m {
                "lsl" => Shift::Shl,
                "lsr" => Shift::Lshr,
                _ => Shift::Ashr,
            };
            let mask = t.c(u64::from(w - 1), w);
            let amount = t.bits(Bit::And, b, mask);
            t.shift(kind, a, amount)
        }
        _ => return Err(unsupported(line, m)),
    };
    s.flags = match m {
        "adds" => Flags::Add { a, r },
        "subs" => Flags::Sub { a, b },
        "ands" | "bics" => Flags::Logic { r },
        _ => s.flags,
    };
    write_x(s, t, &ops[0], r);
    Ok(())
}

fn conditional(s: &mut State, t: &mut Terms, m: &str, ops: &[A], line: usize) -> Result<(), Stop> {
    let w = width(ops);
    let Some(&A::Word(cc)) = ops.last() else {
        return Err(unsupported(line, "conditional without condition"));
    };
    let c = cond(s, t, cc, line)?;
    let one = t.c(1, w);
    let reg = |s: &State, t: &mut Terms, i: usize| read_x(s, t, &ops[i]).map(|v| t.zext(v, w));
    let r = match m {
        "csel" | "csinc" | "csinv" | "csneg" => {
            let (a, b) = (reg(s, t, 1), reg(s, t, 2));
            let (a, b) = a.zip(b).ok_or_else(|| unsupported(line, m))?;
            let b = match m {
                "csinc" => t.add(b, one),
                "csinv" => t.not(b),
                "csneg" => t.neg(b),
                _ => b,
            };
            t.ite(c, a, b)
        }
        "cset" | "csetm" => {
            let (yes, no) = (if m == "cset" { one } else { t.c(u64::MAX, w) }, t.c(0, w));
            t.ite(c, yes, no)
        }
        _ => {
            let a = reg(s, t, 1).ok_or_else(|| unsupported(line, m))?;
            let changed = match m {
                "cinc" => t.add(a, one),
                "cinv" => t.not(a),
                _ => t.neg(a),
            };
            t.ite(c, changed, a)
        }
    };
    write_x(s, t, &ops[0], r);
    Ok(())
}

fn memory(s: &mut State, t: &mut Terms, m: &str, ops: &[A], data: &Data, line: usize) -> Result<(), Stop> {
    let pair = m.starts_with("ldp") || m.starts_with("stp");
    let regs = if pair { 2 } else { 1 };
    let w = width(ops);
    let size: u64 =
        match m.trim_start_matches("ld").trim_start_matches("st").trim_start_matches('u').trim_start_matches('r') {
            "b" | "sb" => 1,
            "h" | "sh" => 2,
            "sw" => 4,
            _ => u64::from(w / 8),
        };
    let post = match ops.get(regs + 1) {
        Some(A::Imm(n)) => Some(*n),
        _ => None,
    };
    let addr = address(s, t, &ops[regs], post, data, line)?;
    for (k, op) in ops.iter().take(regs).enumerate() {
        let at = addr + size * u64::try_from(k).unwrap_or(0);
        if m.starts_with("ld") {
            let bytes = s.load(t, at, size, line)?;
            let v = lanes(t, &bytes, bytes.len())[0];
            let v = if m.contains("ldrs") { t.sext(v, w) } else { t.zext(v, w) };
            write_x(s, t, op, v);
        } else {
            let v = read_x(s, t, op).ok_or_else(|| unsupported(line, "store source"))?;
            let v = t.extract(v, 0, u8::try_from(size * 8).unwrap_or(64));
            let bytes = lane_bytes(t, v);
            s.store(t, at, &bytes, line)?;
        }
    }
    Ok(())
}

pub fn step<'a>(
    s: &mut State,
    t: &mut Terms,
    m: &str,
    ops: &[A<'a>],
    data: &Data,
    line: usize,
) -> Result<Next<'a>, Stop> {
    let w = width(ops);
    match m {
        "ret" => return Ok(Next::Ret),
        "nop" => {}
        "b" => return Ok(Next::Jump(label(ops, 0, line)?)),
        _ if m.starts_with("b.") => return Ok(Next::Branch(cond(s, t, &m[2..], line)?, label(ops, 0, line)?)),
        "cbz" | "cbnz" => {
            let v = read_x(s, t, &ops[0]).ok_or_else(|| unsupported(line, m))?;
            let zero = t.c(0, t.width(v));
            let z = t.eq(v, zero);
            let c = if m == "cbz" { z } else { t.not(z) };
            return Ok(Next::Branch(c, label(ops, 1, line)?));
        }
        "tbz" | "tbnz" => {
            let v = read_x(s, t, &ops[0]).ok_or_else(|| unsupported(line, m))?;
            let bit = match ops.get(1) {
                Some(A::Imm(n)) => u8::try_from(*n).unwrap_or(0),
                _ => 0,
            };
            let b = t.extract(v, bit, 1);
            let c = if m == "tbnz" { b } else { t.not(b) };
            return Ok(Next::Branch(c, label(ops, 2, line)?));
        }
        "mov" | "movz" => {
            let v = operand(s, t, ops, 1, w, data, line)?;
            write_x(s, t, &ops[0], v);
        }
        "movk" => {
            let (imm, sh) = match (&ops[1], ops.get(2)) {
                (A::Imm(n), Some(A::Mod(_, sh))) => (n.cast_unsigned(), *sh),
                (A::Imm(n), _) => (n.cast_unsigned(), 0),
                _ => return Err(unsupported(line, "movk")),
            };
            let old = read_x(s, t, &ops[0]).ok_or_else(|| unsupported(line, "movk"))?;
            let keep = t.c(!(0xffffu64 << sh), w);
            let cleared = t.bits(Bit::And, old, keep);
            let ins = t.c(imm << sh, w);
            let v = t.bits(Bit::Or, cleared, ins);
            write_x(s, t, &ops[0], v);
        }
        "adrp" => {
            let page = symbol(data, label(ops, 1, line)?, line)? & !0xfff;
            let v = t.c(page, 64);
            write_x(s, t, &ops[0], v);
        }
        "cmp" | "cmn" | "tst" => {
            let mut full: ArrayVec<A, { OPS + 1 }> = ArrayVec::new();
            full.push(A::X { idx: 31, bits: width(ops), zero: true });
            full.extend(ops.iter().copied());
            let op = match m {
                "cmp" => "subs",
                "cmn" => "adds",
                _ => "ands",
            };
            three(s, t, op, &full, data, line)?;
        }
        "neg" | "mvn" => {
            let a = operand(s, t, ops, 1, w, data, line)?;
            let r = if m == "neg" { t.neg(a) } else { t.not(a) };
            write_x(s, t, &ops[0], r);
        }
        "madd" | "msub" => {
            let (a, b, c) = (
                operand(s, t, ops, 1, w, data, line)?,
                operand(s, t, ops, 2, w, data, line)?,
                operand(s, t, ops, 3, w, data, line)?,
            );
            let p = t.mul(a, b);
            let r = if m == "madd" { t.add(c, p) } else { t.sub(c, p) };
            write_x(s, t, &ops[0], r);
        }
        "ubfx" | "sbfx" => {
            let a = operand(s, t, ops, 1, w, data, line)?;
            let (lsb, width_bits) = match (ops.get(2), ops.get(3)) {
                (Some(A::Imm(l)), Some(A::Imm(n))) => (u8::try_from(*l).unwrap_or(0), u8::try_from(*n).unwrap_or(1)),
                _ => return Err(unsupported(line, m)),
            };
            let f = t.extract(a, lsb, width_bits);
            let r = if m == "ubfx" { t.zext(f, w) } else { t.sext(f, w) };
            write_x(s, t, &ops[0], r);
        }
        "uxtb" | "uxth" | "sxtb" | "sxth" | "sxtw" => {
            let a = read_x(s, t, &ops[1]).ok_or_else(|| unsupported(line, m))?;
            let from = if m.ends_with('b') {
                8
            } else if m.ends_with('h') {
                16
            } else {
                32
            };
            let low = t.extract(a, 0, from);
            let r = if m.starts_with('u') { t.zext(low, w) } else { t.sext(low, w) };
            write_x(s, t, &ops[0], r);
        }
        _ if m.starts_with("cs") || matches!(m, "cinc" | "cinv" | "cneg") => conditional(s, t, m, ops, line)?,
        _ if m.starts_with("ld") || m.starts_with("st") => memory(s, t, m, ops, data, line)?,
        _ => three(s, t, m, ops, data, line)?,
    }
    Ok(Next::Fall)
}
