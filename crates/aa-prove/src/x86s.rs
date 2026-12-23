use super::program::Data;
use super::state::{Flags, State, Stop};
use super::term::{Bit, Shift, T, Terms};
use super::x86::{Next, Op, cond, op_bits, read, read_gpr, shift_kind, write, write_gpr};

fn width(ops: &[Op]) -> u8 {
    ops.iter().find_map(op_bits).unwrap_or(64)
}

fn label<'a>(ops: &[Op<'a>], line: usize) -> Result<&'a str, Stop> {
    match ops.first() {
        Some(&Op::Label(l)) => Ok(l),
        _ => Err(Stop::Unsupported { line, what: "indirect jump".into() }),
    }
}

fn lea(s: &State, t: &mut Terms, op: &Op, data: &Data, w: u8, line: usize) -> Result<T, Stop> {
    let sum = super::x86::effective(s, t, op, data, line)?;
    Ok(t.extract(sum, 0, w))
}

fn arith(s: &mut State, t: &mut Terms, m: &str, ops: &[Op], data: &Data, line: usize) -> Result<(), Stop> {
    let w = width(ops);
    let a = read(s, t, &ops[0], w, data, line)?;
    let b = read(s, t, &ops[1], w, data, line)?;
    let (r, flags) = match m {
        "add" => {
            let r = t.add(a, b);
            (r, Flags::Add { a, r })
        }
        "sub" | "cmp" => (t.sub(a, b), Flags::Sub { a, b }),
        "and" | "test" => {
            let r = t.bits(Bit::And, a, b);
            (r, Flags::Logic { r })
        }
        "or" => {
            let r = t.bits(Bit::Or, a, b);
            (r, Flags::Logic { r })
        }
        _ => {
            let r = t.bits(Bit::Xor, a, b);
            (r, Flags::Logic { r })
        }
    };
    s.flags = flags;
    if m == "cmp" || m == "test" { Ok(()) } else { write(s, t, &ops[0], r, data, line) }
}

fn shifted(s: &mut State, t: &mut Terms, kind: Shift, ops: &[Op], data: &Data, line: usize) -> Result<(), Stop> {
    let w = width(ops);
    let a = read(s, t, &ops[0], w, data, line)?;
    let amount = match ops.get(1) {
        Some(Op::Imm(n)) => t.c(n.cast_unsigned() & u64::from(w - 1), w),
        Some(Op::Gpr { idx: 1, .. }) => {
            let cl = read_gpr(s, t, 1, 8, false);
            let wide = t.zext(cl, w);
            let m = t.c(u64::from(w - 1), w);
            t.bits(Bit::And, wide, m)
        }
        None => t.c(1, w),
        _ => return Err(Stop::Unsupported { line, what: "shift amount".into() }),
    };
    let r = t.shift(kind, a, amount);
    s.flags = Flags::Logic { r };
    write(s, t, &ops[0], r, data, line)
}

fn unary(s: &mut State, t: &mut Terms, m: &str, ops: &[Op], data: &Data, line: usize) -> Result<(), Stop> {
    let w = width(ops);
    let a = read(s, t, &ops[0], w, data, line)?;
    let one = t.c(1, w);
    let r = match m {
        "inc" => {
            let r = t.add(a, one);
            s.flags = Flags::Add { a, r };
            r
        }
        "dec" => {
            s.flags = Flags::Sub { a, b: one };
            t.sub(a, one)
        }
        "neg" => {
            let z = t.c(0, w);
            s.flags = Flags::Sub { a: z, b: a };
            t.neg(a)
        }
        _ => t.not(a),
    };
    write(s, t, &ops[0], r, data, line)
}

fn stack(s: &mut State, t: &mut Terms, push: bool, ops: &[Op], data: &Data, line: usize) -> Result<(), Stop> {
    let eight = t.c(8, 64);
    if push {
        let v = read(s, t, &ops[0], 64, data, line)?;
        s.gpr[4] = t.sub(s.gpr[4], eight);
        let sp = t.konst(s.gpr[4]).ok_or(Stop::Unsupported { line, what: "symbolic stack pointer".into() })?;
        let bytes = super::simd::lane_bytes(t, v);
        s.store(t, sp, &bytes, line)
    } else {
        let sp = t.konst(s.gpr[4]).ok_or(Stop::Unsupported { line, what: "symbolic stack pointer".into() })?;
        let bytes = s.load(t, sp, 8, line)?;
        let v = super::simd::lanes(t, &bytes, 8)[0];
        s.gpr[4] = t.add(s.gpr[4], eight);
        write(s, t, &ops[0], v, data, line)
    }
}

pub fn step<'a>(
    s: &mut State,
    t: &mut Terms,
    m: &str,
    ops: &[Op<'a>],
    data: &Data,
    line: usize,
) -> Result<Next<'a>, Stop> {
    match m {
        "ret" => return Ok(Next::Ret),
        "jmp" => return Ok(Next::Jump(label(ops, line)?)),
        "nop" | "endbr64" => {}
        _ if m.starts_with('j') => return Ok(Next::Branch(cond(s, t, &m[1..], line)?, label(ops, line)?)),
        "mov" | "movabs" => {
            let v = read(s, t, &ops[1], width(ops), data, line)?;
            write(s, t, &ops[0], v, data, line)?;
        }
        "movzx" | "movsx" | "movsxd" => {
            let (dw, sw) = (op_bits(&ops[0]).unwrap_or(64), op_bits(&ops[1]).unwrap_or(8));
            let v = read(s, t, &ops[1], sw, data, line)?;
            let v = if m == "movzx" { t.zext(v, dw) } else { t.sext(v, dw) };
            write(s, t, &ops[0], v, data, line)?;
        }
        "lea" => {
            let w = op_bits(&ops[0]).unwrap_or(64);
            let v = lea(s, t, &ops[1], data, w, line)?;
            write(s, t, &ops[0], v, data, line)?;
        }
        "add" | "sub" | "cmp" | "and" | "test" | "or" | "xor" => arith(s, t, m, ops, data, line)?,
        "inc" | "dec" | "neg" | "not" => unary(s, t, m, ops, data, line)?,
        "imul" => {
            let w = width(ops);
            let (a, b) = match ops.len() {
                3 => (read(s, t, &ops[1], w, data, line)?, read(s, t, &ops[2], w, data, line)?),
                _ => (read(s, t, &ops[0], w, data, line)?, read(s, t, &ops[1], w, data, line)?),
            };
            let r = t.mul(a, b);
            write(s, t, &ops[0], r, data, line)?;
        }
        "push" | "pop" => stack(s, t, m == "push", ops, data, line)?,
        "bzhi" => {
            let w = width(ops);
            let (v, i) = (read(s, t, &ops[1], w, data, line)?, read(s, t, &ops[2], w, data, line)?);
            let low = t.extract(i, 0, 8);
            let n = t.zext(low, w);
            let ones = t.c(u64::MAX, w);
            let high = t.shift(Shift::Shl, ones, n);
            let keep = t.not(high);
            let r = t.bits(Bit::And, v, keep);
            write(s, t, &ops[0], r, data, line)?;
            s.flags = Flags::Unset;
        }
        "popcnt" => {
            let w = width(ops);
            let v = read(s, t, &ops[1], w, data, line)?;
            let r = super::simd::popcount(t, v, w);
            write(s, t, &ops[0], r, data, line)?;
        }
        _ if shift_kind(m).is_some() => shifted(s, t, shift_kind(m).unwrap_or(Shift::Shl), ops, data, line)?,
        _ if m.starts_with("set") => {
            let c = cond(s, t, &m[3..], line)?;
            let v = t.zext(c, 8);
            write(s, t, &ops[0], v, data, line)?;
        }
        _ if m.starts_with("cmov") => {
            let w = width(ops);
            let c = cond(s, t, &m[4..], line)?;
            let (new, old) = (read(s, t, &ops[1], w, data, line)?, read(s, t, &ops[0], w, data, line)?);
            let v = t.ite(c, new, old);
            if let Op::Gpr { idx, bits, high } = ops[0] {
                write_gpr(s, t, idx, bits, high, v);
            }
        }
        other => return Err(Stop::Unsupported { line, what: format!("x86 instruction `{other}`") }),
    }
    Ok(Next::Fall)
}
