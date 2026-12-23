use std::fmt::Write;

use aa_core::{Contract, LENGTH_EDGES, LenExpr, ParamKind, Scalar};

#[derive(Debug)]
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_f491_4f6c_dd1d)
    }

    fn below(&mut self, n: usize) -> usize {
        usize::try_from(self.next() % u64::try_from(n.max(1)).unwrap_or(1)).unwrap_or(0)
    }
}

fn len_params(c: &Contract) -> impl Iterator<Item = LenExpr> + '_ {
    c.params.iter().filter_map(|p| match p.kind {
        ParamKind::Buffer { len: len @ LenExpr::Param { .. }, .. } => Some(len),
        _ => None,
    })
}

fn scalar(rng: &mut Rng, s: Scalar, hint: Option<u8>) -> u64 {
    let bits = s.size() * 8;
    let max = if bits == 64 { u64::MAX } else { (1u64 << bits) - 1 };
    let pick = rng.below(8);
    match (s, pick) {
        (Scalar::Bool, _) => rng.next() & 1,
        (Scalar::F32, _) => u64::from(f32_value(rng).to_bits()),
        (Scalar::F64, _) => f64_value(rng).to_bits(),
        (Scalar::U8, 0..=3) if hint.is_some() => hint.map_or(0, u64::from),
        (_, 0) => 0,
        (_, 1) => 1,
        (_, 2) if s.is_signed() => u64::MAX,
        (_, 2) => max,
        (_, 3) if s.is_signed() => max >> 1,
        (_, 4) => rng.next() % 16,
        _ if s.is_signed() => sign_extend(rng.next() & max, bits),
        _ => rng.next() & max,
    }
}

fn sign_extend(v: u64, bits: usize) -> u64 {
    let shift = 64 - bits;
    u64::from_ne_bytes(((i64::from_ne_bytes(v.to_ne_bytes()) << shift) >> shift).to_ne_bytes())
}

fn f32_value(rng: &mut Rng) -> f32 {
    let v = rng.below(2_000_000);
    u16::try_from(v % 1000).map_or(0.0, f32::from) - 500.0
        + u16::try_from(v / 1000 % 1000).map_or(0.0, f32::from) / 1000.0
}

#[allow(clippy::cast_precision_loss)]
fn f64_value(rng: &mut Rng) -> f64 {
    match rng.below(10) {
        0 => 0.0,
        1 => -0.0,
        2 => 1.0,
        _ => (rng.next() % 2_000_000) as f64 / 1000.0 - 1000.0,
    }
}

const HEX: &[u8; 16] = b"0123456789abcdef";

fn element(rng: &mut Rng, elem: Scalar, pattern: usize, i: usize, hint: Option<u8>) -> u64 {
    let hinted = |rng: &mut Rng, one_in: usize| (rng.below(one_in) == 0).then_some(hint).flatten().map(u64::from);
    match (elem.is_float(), pattern) {
        (true, _) => scalar(rng, elem, None),
        (false, 0) => 0,
        (false, 1) => u64::MAX,
        (false, 2) => u64::try_from(i).unwrap_or(0),
        (false, 3) => hinted(rng, 16).unwrap_or(0),
        (false, 4) => hinted(rng, 2).unwrap_or_else(|| rng.next()),
        _ => hinted(rng, 8).unwrap_or_else(|| rng.next()),
    }
}

fn buffer(out: &mut String, rng: &mut Rng, elem: Scalar, count: usize, hint: Option<u8>) {
    if count == 0 || elem.size() == 0 {
        out.push_str(" -");
        return;
    }
    out.push(' ');
    out.reserve(count * elem.size() * 2);
    let pattern = rng.below(8);
    for i in 0..count {
        let v = element(rng, elem, pattern, i, hint);
        for &b in &v.to_le_bytes()[..elem.size().min(8)] {
            out.push(char::from(HEX[usize::from(b >> 4)]));
            out.push(char::from(HEX[usize::from(b & 0xf)]));
        }
    }
}

fn case(out: &mut String, c: &Contract, rng: &mut Rng, (length, values): (usize, &mut Vec<u64>)) {
    let hint = u8::try_from(rng.next() & 0xff).ok();
    values.clear();
    values.resize(c.params.len(), 0);
    for (i, v) in len_params(c).filter_map(|len| len.param_value(length)) {
        values[i] = v;
    }
    let fixed = |i: usize| len_params(c).any(|len| len.param_value(length).is_some_and(|(k, _)| k == i));
    out.push('C');
    for (i, p) in c.params.iter().enumerate() {
        match p.kind {
            ParamKind::Buffer { elem, len, .. } => buffer(out, rng, elem, len.eval(values), hint),
            _ if fixed(i) => {
                let _ = write!(out, " {:x}", values[i]);
            }
            _ => {
                values[i] = scalar(rng, c.kernel_type(p), hint);
                let _ = write!(out, " {:x}", values[i]);
            }
        }
    }
    out.push('\n');
}

pub fn inputs(c: &Contract, count: usize, seed: u64) -> String {
    let mut rng = Rng(seed | 1);
    let mut lengths = LENGTH_EDGES.iter().copied().filter(|&l| l <= c.max_len);
    let (mut out, mut values) = (String::new(), Vec::new());
    for _ in 0..count {
        let length = lengths.next().unwrap_or_else(|| rng.below(c.max_len + 1));
        case(&mut out, c, &mut rng, (length, &mut values));
    }
    out
}

pub fn bench_inputs(c: &Contract, length: usize, count: usize) -> String {
    let mut rng = Rng(0x9e37_79b9_7f4a_7c15);
    let (mut out, mut values) = (String::new(), Vec::new());
    for _ in 0..count {
        case(&mut out, c, &mut rng, (length, &mut values));
    }
    out
}

#[cfg(test)]
mod tests {
    use aa_core::{Contract, RawContract};

    use super::inputs;

    const UNIT: &str = r#"
name = "k"
lang = "c"
source = "k.c"
function = "k"
returns = "void"
max_len = 300
[[param]]
name = "dst"
type = "ptr<u16>"
access = "wo"
len = "n"
[[param]]
name = "src"
type = "ptr<u8>"
len = "n*2"
[[param]]
name = "n"
type = "usize"
"#;

    #[test]
    fn buffer_lengths_follow_their_length_parameter() {
        let c = Contract::try_from(toml::from_str::<RawContract>(UNIT).expect("parses")).expect("valid");
        let text = inputs(&c, 200, 3);
        assert_eq!(text.lines().count(), 200);
        for line in text.lines() {
            let f: Vec<&str> = line.split(' ').collect();
            let n = usize::from_str_radix(f[3], 16).expect("hex");
            let bytes = |t: &str| if t == "-" { 0 } else { t.len() / 2 };
            assert_eq!((f[0], bytes(f[1]), bytes(f[2])), ("C", n * 2, n * 2), "{line}");
        }
    }
}
