use super::a64::A;
use super::a64v::{half, vbytes, widen};
use super::simd::{lane_bytes, lanes, map, own, popcount, split, zip};
use super::state::{Bytes, State, Stop};
use super::term::{Cmp, Shift, T, Terms};

#[derive(Debug, Clone, Copy)]
pub struct Vx<'a> {
    pub m: &'a str,
    pub ops: &'a [A<'a>],
    pub a: &'a [T],
    pub b: Option<&'a [T]>,
    pub imm: Option<u64>,
    pub idx: usize,
    pub n: usize,
    pub elem: usize,
    pub line: usize,
}

pub fn special(s: &mut State, t: &mut Terms, vx: Vx<'_>) -> Result<Bytes, Stop> {
    let Vx { m, ops, a, b, imm, idx, n, elem, line } = vx;
    let un = |what: &str| Stop::Unsupported { line, what: format!("AArch64 SIMD `{m}` {what}") };
    Ok(match m {
        "ushll" | "ushll2" | "sshll" | "sshll2" | "uxtl" | "uxtl2" | "sxtl" | "sxtl2" => {
            let src_elem = elem / 2;
            let w = widen(t, &half(a, m.ends_with('2')), src_elem, m.starts_with('s'));
            let sh = u32::try_from(imm.unwrap_or(0)).unwrap_or(0);
            map(t, &w, elem, |t, x| t.shl_c(x, sh))
        }
        "uaddw" | "uaddw2" | "saddw" | "saddw2" => {
            let b = vbytes(s, &ops[2]).ok_or_else(|| un("source"))?;
            let w = widen(t, &half(&b, m.ends_with('2')), elem / 2, m.starts_with('s'));
            zip(t, a, &w, elem, super::term::Terms::add)
        }
        "uaddlv" | "saddlv" | "addv" | "umaxv" | "uminv" => {
            let src_elem = match &ops[1] {
                A::V { elem, .. } => *elem,
                _ => 1,
            };
            let w = u8::try_from(n * 8).unwrap_or(64);
            let el = lanes(t, a, src_elem);
            let ext: Bytes = el.iter().map(|&e| if m.starts_with('s') { t.sext(e, w) } else { t.zext(e, w) }).collect();
            let r = match m {
                "umaxv" | "uminv" => ext
                    .into_iter()
                    .reduce(|x, y| {
                        let lt = t.cmp(Cmp::Ult, x, y);
                        if m == "umaxv" { t.ite(lt, y, x) } else { t.ite(lt, x, y) }
                    })
                    .unwrap_or_else(|| t.c(0, w)),
                _ => t.add_n(&ext),
            };
            lane_bytes(t, r)
        }
        "addp" if b.is_none() => {
            let el = lanes(t, a, 8);
            let r = t.add(el[0], el[1]);
            lane_bytes(t, r)
        }
        "addp" => {
            let both: Bytes = a.iter().chain(b.unwrap_or_default()).copied().collect();
            let el = lanes(t, &both, elem);
            let sums: Bytes = el.chunks(2).map(|p| t.add(p[0], p[1])).collect();
            split(t, &sums)
        }
        "uaddlp" | "uadalp" => {
            let src_elem = elem / 2;
            let el = lanes(t, a, src_elem);
            let w = u8::try_from(elem * 8).unwrap_or(64);
            let sums: Bytes = el
                .chunks(2)
                .map(|p| {
                    let (x, y) = (t.zext(p[0], w), t.zext(p[1], w));
                    t.add(x, y)
                })
                .collect();
            let mut r = split(t, &sums);
            if m == "uadalp" {
                let acc = own(&s.vreg[idx][..n]);
                r = zip(t, &acc, &r, elem, super::term::Terms::add);
            }
            r
        }
        "ushr" | "sshr" | "shl" => {
            let kind = match m {
                "ushr" => Shift::Lshr,
                "sshr" => Shift::Ashr,
                _ => Shift::Shl,
            };
            let k = imm.unwrap_or(0);
            map(t, a, elem, |t, x| {
                let c = t.c(k, t.width(x));
                t.shift(kind, x, c)
            })
        }
        "ext" => {
            let b = b.ok_or_else(|| un("second source"))?;
            let k = usize::try_from(imm.unwrap_or(0)).unwrap_or(0);
            a.iter().chain(b).skip(k).take(n).copied().collect()
        }
        "cnt" => map(t, a, 1, |t, x| popcount(t, x, 8)),
        "xtn" | "xtn2" => {
            let src = vbytes(s, &ops[1]).ok_or_else(|| un("source"))?;
            let el = lanes(t, &src, elem * 2);
            let w = u8::try_from(elem * 8).unwrap_or(64);
            let narrow: Bytes = el.into_iter().map(|e| t.extract(e, 0, w)).collect();
            let low = split(t, &narrow);
            if m == "xtn2" { s.vreg[idx][..8].iter().copied().chain(low).collect() } else { low }
        }
        _ => return Err(un("is not modeled")),
    })
}
