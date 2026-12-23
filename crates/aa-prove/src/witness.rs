use std::collections::HashMap;

use aa_core::Contract;

use super::float::ulps;
use super::prove::{ArgValue, Verdict, Witness};
use super::setup::{Arg, Buffer, Inputs};
use super::term::{T, Terms};

const WITNESS_ROUNDS: u64 = 64;
const FIXED_ROUNDS: u64 = 5;

pub fn reported(c: &Contract, w: Witness) -> Verdict {
    let float_ret = c.ret.filter(|r| r.is_float()).and_then(|r| u8::try_from(r.size() * 8).ok());
    match float_ret {
        Some(bits) if c.float_ulps > 0 && ulps(w.original, w.kernel, bits) <= u64::from(c.float_ulps) => {
            Verdict::Unknown {
                length: w.length,
                align: w.align,
                what: format!(
                    "the result differs from the seed by {} ulp (within float_ulps, e.g. reassociation); only exact equality is proved",
                    ulps(w.original, w.kernel, bits)
                ),
            }
        }
        _ => Verdict::Counterexample(w),
    }
}

pub fn witness(
    t: &Terms,
    i: &Inputs<'_>,
    env: &HashMap<u32, u64>,
    pairs: &[(T, T)],
    length: usize,
    align: u64,
) -> Witness {
    let byte = |b: Buffer, k: u64| b.byte(k).map_or(0, |v| u8::try_from(t.eval(v, env)).unwrap_or(0));
    let args = i
        .args
        .iter()
        .map(|a| match *a {
            Arg::Buffer(k) => ArgValue::Bytes((0..i.buffers[k].len).map(|n| byte(i.buffers[k], n)).collect()),
            Arg::Value(v) => ArgValue::Value(t.eval(v, env)),
        })
        .collect();
    let (original, kernel) =
        pairs.iter().map(|(x, y)| (t.eval(*x, env), t.eval(*y, env))).find(|(x, y)| x != y).unwrap_or_default();
    let scalars = i.scalars.iter().map(|&(n, v)| (n.to_owned(), t.eval(v, env))).collect();
    Witness { length, align, args, scalars, original, kernel }
}

fn input_vars<'a>(t: &'a Terms, i: &'a Inputs<'_>) -> impl Iterator<Item = u32> + 'a {
    let bytes = i.buffers.iter().flat_map(|b| (0..b.len).filter_map(|k| b.byte(k)));
    bytes.chain(i.scalars.iter().map(|&(_, v)| v)).filter_map(|v| t.var_id(v))
}

fn mixed(seed: u64, k: u64) -> u64 {
    let mut x = seed ^ k.wrapping_mul(0x9e37_79b9_7f4a_7c15);
    x ^= x >> 33;
    x = x.wrapping_mul(0xff51_afd7_ed55_8ccd);
    x ^ (x >> 29)
}

fn fill(round: u64, k: u64) -> u64 {
    match round {
        0 => 0,
        1 => 0xff,
        2 => 0x41,
        3 => k.wrapping_mul(0x9e37_79b9) >> 7,
        4 => k ^ 0x5a,
        r => mixed(r - 4, k),
    }
}

pub fn adversarial(t: &Terms, i: &Inputs<'_>, pairs: &[(T, T)], length: usize, align: u64) -> Option<Witness> {
    let mut env = HashMap::new();
    (0..FIXED_ROUNDS + WITNESS_ROUNDS).find_map(|round| {
        env.clear();
        env.extend(input_vars(t, i).zip(0u64..).map(|(v, k)| (v, fill(round, k))));
        pairs
            .iter()
            .any(|(x, y)| t.eval(*x, &env) != t.eval(*y, &env))
            .then(|| witness(t, i, &env, pairs, length, align))
    })
}
