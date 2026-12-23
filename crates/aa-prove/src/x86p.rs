use super::float::Fop;
use super::program::Data;
use super::simd::{lanes, sad, split, zip};
use super::state::{Bytes, Flags, State, Stop};
use super::term::{Bit, T, Terms};
use super::x86::{Op, write_gpr};
use super::x86f::{Shape, sources};
use super::x86v::{self, Ctx, bytes_of, vread, vwrite};

pub(crate) fn per128(a: &[T], f: &mut impl FnMut(&[T]) -> Bytes) -> Bytes {
    a.chunks(16).flat_map(f).collect()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Shuf {
    Dwords,
    LowWords,
    HighWords,
}

fn shuffle(src: &[T], imm: u64, kind: Shuf) -> Bytes {
    let pick = |i: usize| usize::try_from((imm >> (2 * (i % 4))) & 3).unwrap_or(0);
    per128(src, &mut |c| {
        let (size, count) = if kind == Shuf::Dwords { (4, 4) } else { (2, 8) };
        (0..count)
            .flat_map(|i| {
                let sel = match (kind, i < 4) {
                    (Shuf::Dwords, _) | (Shuf::LowWords, true) => pick(i),
                    (Shuf::HighWords, false) => 4 + pick(i),
                    _ => i,
                };
                c[sel * size..][..size].iter().copied()
            })
            .collect()
    })
}

fn unpack(a: &[T], b: &[T], size: usize, high: bool) -> Bytes {
    a.chunks(16)
        .zip(b.chunks(16))
        .flat_map(|(x, y)| {
            let half = if high { &x[8..] } else { &x[..8] };
            let other = if high { &y[8..] } else { &y[..8] };
            half.chunks(size).zip(other.chunks(size)).flat_map(|(p, q)| p.iter().chain(q).copied())
        })
        .collect()
}

fn pshufb(t: &mut Terms, a: &[T], ctl: &[T]) -> Bytes {
    let mut out = Bytes::new();
    for (x, c) in a.chunks(16).zip(ctl.chunks(16)) {
        out.extend(c.iter().map(|&k| {
            let zero = t.c(0, 8);
            let idx = t.extract(k, 0, 4);
            let picked = x.iter().zip(0u64..).fold(zero, |acc, (&b, i)| {
                let ci = t.c(i, 4);
                let hit = t.eq(idx, ci);
                t.ite(hit, b, acc)
            });
            let top = t.msb(k);
            t.ite(top, zero, picked)
        }));
    }
    out
}

pub fn permute(s: &mut State, t: &mut Terms, cx: Ctx<'_>) -> Result<bool, Stop> {
    let Ctx { base, vex, ops, dst_n, src_ix, data, line } = cx;
    match base {
        "psadbw" => {
            let a = vread(s, t, &ops[src_ix], dst_n, data, line)?;
            let b = vread(s, t, &ops[src_ix + 1], dst_n, data, line)?;
            let r = sad(t, &a, &b);
            vwrite(s, t, &ops[0], &r, vex, data, line)?;
        }
        "pshufd" | "pshuflw" | "pshufhw" => {
            let imm = match ops.last() {
                Some(Op::Imm(v)) => v.cast_unsigned(),
                _ => return Err(Stop::Unsupported { line, what: "shuffle without immediate".into() }),
            };
            let src = vread(s, t, &ops[1], dst_n, data, line)?;
            let kind = match base {
                "pshufd" => Shuf::Dwords,
                "pshuflw" => Shuf::LowWords,
                _ => Shuf::HighWords,
            };
            let r = shuffle(&src, imm, kind);
            vwrite(s, t, &ops[0], &r, vex, data, line)?;
        }
        _ if base.starts_with("punpck") => {
            let size = match base.get(7..) {
                Some("bw") => 1,
                Some("wd") => 2,
                Some("dq") => 4,
                Some("qdq") => 8,
                _ => return Ok(false),
            };
            let a = vread(s, t, &ops[src_ix], dst_n, data, line)?;
            let b = vread(s, t, &ops[src_ix + 1], dst_n, data, line)?;
            let r = unpack(&a, &b, size, base.as_bytes()[6] == b'h');
            vwrite(s, t, &ops[0], &r, vex, data, line)?;
        }
        "pshufb" => {
            let a = vread(s, t, &ops[src_ix], dst_n, data, line)?;
            let c = vread(s, t, &ops[src_ix + 1], dst_n, data, line)?;
            let r = pshufb(t, &a, &c);
            vwrite(s, t, &ops[0], &r, vex, data, line)?;
        }
        "pmovmskb" => {
            let n = bytes_of(&ops[1], 16);
            let src = vread(s, t, &ops[1], n, data, line)?;
            let msbs: Bytes = src.iter().rev().map(|&b| t.msb(b)).collect();
            let bits = super::simd::concat_all(t, &msbs).unwrap_or_else(|| t.c(0, 1));
            let v = t.zext(bits, 32);
            if let Op::Gpr { idx, bits, high } = ops[0] {
                let v = t.zext(v, bits.max(32));
                write_gpr(s, t, idx, bits, high, v);
            }
        }
        _ if base.starts_with("pbroadcast") => {
            let k = match base.as_bytes().last() {
                Some(b'b') => 1,
                Some(b'w') => 2,
                Some(b'd') => 4,
                Some(b'q') => 8,
                _ => return Ok(false),
            };
            let el = vread(s, t, &ops[1], k, data, line)?;
            let r: Bytes = el.iter().copied().cycle().take(dst_n).collect();
            vwrite(s, t, &ops[0], &r, true, data, line)?;
        }
        "extracti128" | "extractf128" => {
            let imm = usize::from(matches!(ops.last(), Some(Op::Imm(1))));
            let src = vread(s, t, &ops[1], 32, data, line)?;
            vwrite(s, t, &ops[0], &src[imm * 16..imm * 16 + 16], true, data, line)?;
        }
        "inserti128" | "insertf128" => {
            let imm = usize::from(matches!(ops.last(), Some(Op::Imm(1))));
            let mut a = vread(s, t, &ops[1], 32, data, line)?;
            let b = vread(s, t, &ops[2], 16, data, line)?;
            a[imm * 16..imm * 16 + 16].copy_from_slice(&b);
            vwrite(s, t, &ops[0], &a, true, data, line)?;
        }
        "ptest" => {
            let a = vread(s, t, &ops[0], dst_n, data, line)?;
            let b = vread(s, t, &ops[1], dst_n, data, line)?;
            let both = zip(t, &a, &b, 8, |t, x, y| t.bits(Bit::And, x, y));
            let r = both.into_iter().reduce(|x, y| t.bits(Bit::Or, x, y)).unwrap_or_else(|| t.c(0, 8));
            s.flags = Flags::Logic { r };
        }
        _ => return Ok(false),
    }
    Ok(true)
}

pub fn shuffles(s: &mut State, t: &mut Terms, m: &str, ops: &[Op], data: &Data, line: usize) -> Result<bool, Stop> {
    let vex = m.starts_with('v');
    let base = if vex { &m[1..] } else { m };
    let alias = match base {
        "unpcklps" => "punpckldq",
        "unpckhps" => "punpckhdq",
        "unpcklpd" => "punpcklqdq",
        "unpckhpd" => "punpckhqdq",
        _ => "",
    };
    let known = ["movhlps", "movlhps", "shufps", "haddps", "haddpd", "cvtps2pd", "cvtss2sd"].contains(&base);
    if ops.len() < 2 || (alias.is_empty() && !known) {
        return Ok(false);
    }
    if !alias.is_empty() {
        return x86v::dispatch(s, t, alias, vex, ops, data, line);
    }
    let sh = Shape { size: 4, scalar: false, vex, n: if let Op::Vec { bytes, .. } = ops[0] { bytes } else { 16 } };
    let (src1, src2) = sources(ops, sh);
    match base {
        "movhlps" | "movlhps" => {
            let (a, b) = (vread(s, t, src1, 16, data, line)?, vread(s, t, src2, 16, data, line)?);
            let (lo, hi) = if base == "movhlps" { (&b[8..], &a[8..]) } else { (&a[..8], &b[..8]) };
            let bytes: Bytes = lo.iter().chain(hi).copied().collect();
            vwrite(s, t, &ops[0], &bytes, vex, data, line)?;
        }
        "shufps" | "haddps" | "haddpd" => {
            let size = if base == "haddpd" { 8 } else { 4 };
            let (a, b) = (vread(s, t, src1, sh.n, data, line)?, vread(s, t, src2, sh.n, data, line)?);
            let imm = match ops.last() {
                Some(Op::Imm(v)) => u64::try_from(*v).unwrap_or(0),
                _ => 0,
            };
            let mut out = Vec::new();
            for (ca, cb) in a.chunks(16).zip(b.chunks(16)) {
                let (la, lb) = (lanes(t, ca, size), lanes(t, cb, size));
                if base == "shufps" {
                    let pick = |k: u64| usize::try_from(imm >> (2 * k) & 3).unwrap_or(0);
                    out.extend([la[pick(0)], la[pick(1)], lb[pick(2)], lb[pick(3)]]);
                } else {
                    for l in [&la, &lb] {
                        let sums: Bytes = l.chunks(2).map(|p| t.float(Fop::Add, &[p[0], p[1]])).collect();
                        out.extend(sums);
                    }
                }
            }
            let bytes = split(t, &out);
            vwrite(s, t, &ops[0], &bytes, vex, data, line)?;
        }
        "cvtps2pd" | "cvtss2sd" => {
            let scalar = base == "cvtss2sd";
            let src = ops.last().unwrap_or(src2);
            let count = if scalar { 1 } else { sh.n / 8 };
            let low = vread(s, t, src, 4 * count, data, line)?;
            let wide: Bytes = lanes(t, &low, 4).into_iter().map(|x| t.float(Fop::Widen, &[x])).collect();
            let mut bytes = split(t, &wide);
            if scalar {
                bytes.extend(vread(s, t, src1, 16, data, line)?.into_iter().skip(8));
            }
            vwrite(s, t, &ops[0], &bytes, vex, data, line)?;
        }
        _ => return Ok(false),
    }
    Ok(true)
}
