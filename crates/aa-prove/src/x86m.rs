use super::program::Data;
use super::simd::{filled, own};
use super::state::{State, Stop};
use super::term::Terms;
use super::x86::{Op, address};
use super::x86k::{KBASE, Masking};
use super::x86v;

fn open_move(
    s: &mut State,
    t: &mut Terms,
    size: usize,
    ops: &[Op],
    mk: Masking,
    data: &Data,
    line: usize,
) -> Result<(), Stop> {
    let n = match (&ops[0], &ops[1]) {
        (Op::Vec { bytes, .. }, _) | (_, Op::Vec { bytes, .. }) => *bytes,
        _ => return Err(Stop::Unsupported { line, what: "masked move operands".into() }),
    };
    let k = mk.k.map_or_else(|| t.c(u64::MAX, 64), |k| s.gpr[KBASE + k]);
    let step = u64::try_from(size).unwrap_or(1);
    let zero = t.c(0, 8);
    let (mem, write) = match (&ops[0], &ops[1]) {
        (Op::Vec { .. }, m @ Op::Mem { .. }) => (m, false),
        (m @ Op::Mem { .. }, Op::Vec { .. }) => (m, true),
        _ => return Err(Stop::Unsupported { line, what: "masked move operands".into() }),
    };
    let base = address(s, t, mem, data, line)?;
    for i in 0..n / size {
        let bit = t.extract(k, u8::try_from(i).unwrap_or(u8::MAX), 1);
        if t.konst(bit) == Some(0) {
            if let (Op::Vec { idx, .. }, true) = (&ops[0], mk.zero) {
                s.vreg[*idx][i * size..(i + 1) * size].fill(zero);
            }
            continue;
        }
        let at = base + step * u64::try_from(i).unwrap_or(0);
        State::guarded(t, at, step, write, Some(bit), line)
            .ok_or_else(|| Stop::Unsupported { line, what: "masked access outside the open regions".into() })?;
        if let Op::Vec { idx, .. } = ops[0] {
            for b in &mut s.vreg[idx][i * size..(i + 1) * size] {
                let fresh = t.var(8);
                let kept = if mk.zero { zero } else { *b };
                *b = t.ite(bit, fresh, kept);
            }
        }
    }
    if let Op::Vec { idx, .. } = ops[0] {
        s.vreg[idx][n..].iter_mut().for_each(|b| *b = zero);
    }
    Ok(())
}

pub fn masked_move(
    s: &mut State,
    t: &mut Terms,
    size: usize,
    ops: &[Op],
    mk: Masking,
    data: &Data,
    line: usize,
) -> Result<(), Stop> {
    let k = mk.k.map_or_else(|| t.c(u64::MAX, 64), |k| s.gpr[KBASE + k]);
    if s.open {
        return open_move(s, t, size, ops, mk, data, line);
    }
    let n = match (&ops[0], &ops[1]) {
        (Op::Vec { bytes, .. }, _) | (_, Op::Vec { bytes, .. }) => *bytes,
        _ => return Err(Stop::Unsupported { line, what: "masked move operands".into() }),
    };
    let on = |t: &mut Terms, i: usize| -> Result<bool, Stop> {
        let lo = u8::try_from(i).unwrap_or(u8::MAX);
        let bit = t.extract(k, lo, 1);
        t.konst(bit)
            .map(|b| b == 1)
            .ok_or_else(|| Stop::Unsupported { line, what: "mask depends on input data".into() })
    };
    let step = u64::try_from(size).unwrap_or(1);
    match (&ops[0], &ops[1]) {
        (Op::Vec { idx, .. }, src) => {
            let zero = t.c(0, 8);
            let base = match src {
                Op::Mem { .. } => Some(address(s, t, src, data, line)?),
                _ => None,
            };
            for i in 0..n / size {
                let enabled = on(t, i)?;
                let bytes = match (enabled, base, src) {
                    (true, Some(a), _) => s.load(t, a + step * u64::try_from(i).unwrap_or(0), step, line)?,
                    (true, None, Op::Vec { idx: from, .. }) => own(&s.vreg[*from][i * size..(i + 1) * size]),
                    (false, ..) if mk.zero => filled(zero, size),
                    (false, ..) => own(&s.vreg[*idx][i * size..(i + 1) * size]),
                    _ => return Err(Stop::Unsupported { line, what: "masked move source".into() }),
                };
                s.vreg[*idx][i * size..(i + 1) * size].copy_from_slice(&bytes);
            }
            s.vreg[*idx][n..].iter_mut().for_each(|b| *b = zero);
        }
        (dst @ Op::Mem { .. }, Op::Vec { idx, .. }) => {
            let a = address(s, t, dst, data, line)?;
            for i in 0..n / size {
                if on(t, i)? {
                    let bytes = own(&s.vreg[*idx][i * size..(i + 1) * size]);
                    s.store(t, a + step * u64::try_from(i).unwrap_or(0), &bytes, line)?;
                }
            }
        }
        _ => return Err(Stop::Unsupported { line, what: "masked move operands".into() }),
    }
    Ok(())
}

fn element(m: &str) -> Option<usize> {
    match m.get(m.len().saturating_sub(2)..)? {
        "ps" | "ss" => Some(4),
        "pd" | "sd" => Some(8),
        _ => match m.chars().last()? {
            'b' => Some(1),
            'w' => Some(2),
            'd' => Some(4),
            'q' => Some(8),
            _ => None,
        },
    }
}

pub fn masked_op(
    s: &mut State,
    t: &mut Terms,
    m: &str,
    ops: &[Op],
    mk: Masking,
    data: &Data,
    line: usize,
) -> Result<(), Stop> {
    let unsupported = |what: String| Stop::Unsupported { line, what };
    let (Some(k), Some(&Op::Vec { idx, bytes })) = (mk.k, ops.first()) else {
        return Err(unsupported(format!("masked `{m}` needs a vector destination")));
    };
    if ops.iter().skip(1).any(|o| matches!(o, Op::Mem { .. })) {
        return Err(unsupported(format!("masked `{m}` with a memory source: load it with a masked move first")));
    }
    let size = element(m).ok_or_else(|| unsupported(format!("element size of masked `{m}`")))?;
    let (mask, old) = (s.gpr[KBASE + k], s.vreg[idx]);
    if !x86v::step(s, t, m, ops, data, line)? {
        return Err(unsupported(format!("masked `{m}` is not modeled")));
    }
    let zero = t.c(0, 8);
    for i in 0..bytes / size {
        let bit = t.extract(mask, u8::try_from(i).unwrap_or(u8::MAX), 1);
        for b in i * size..(i + 1) * size {
            let kept = if mk.zero { zero } else { old[b] };
            s.vreg[idx][b] = t.ite(bit, s.vreg[idx][b], kept);
        }
    }
    s.vreg[idx][bytes..].iter_mut().for_each(|b| *b = zero);
    Ok(())
}
