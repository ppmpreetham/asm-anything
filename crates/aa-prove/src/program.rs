use std::borrow::Cow;
use std::collections::HashMap;

use aa_core::Arch;
use arrayvec::ArrayVec;

pub const OPS: usize = 6;

pub type Ops<'a> = ArrayVec<&'a str, OPS>;
pub type Data<'a> = HashMap<&'a str, u64>;

#[derive(Debug)]
pub struct Insn<'a> {
    pub line: usize,
    pub mnemonic: Cow<'a, str>,
    pub ops: Ops<'a>,
}

#[derive(Debug, Default)]
pub struct Program<'a> {
    pub insns: Vec<Insn<'a>>,
    pub labels: HashMap<&'a str, usize>,
    pub rodata: Vec<u8>,
    pub data_labels: Data<'a>,
}

pub fn split_ops(s: &str) -> Option<Ops<'_>> {
    let (mut out, mut depth, mut start) = (Ops::new(), 0i32, 0);
    for (i, ch) in s.char_indices().chain([(s.len(), ',')]) {
        depth += i32::from(matches!(ch, '[' | '{')) - i32::from(matches!(ch, ']' | '}'));
        if (ch == ',' && depth == 0) || i == s.len() {
            let part = s[start..i].trim();
            if !part.is_empty() {
                out.try_push(part).ok()?;
            }
            start = i + 1;
        }
    }
    Some(out)
}

pub fn number(s: &str) -> Option<i64> {
    let s = s.trim().trim_start_matches('#');
    let (neg, s) = s.strip_prefix('-').map_or((false, s), |r| (true, r));
    let v = match s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")) {
        Some(h) => u64::from_str_radix(h, 16).ok()?.cast_signed(),
        None => s.parse::<i64>().ok()?,
    };
    Some(if neg { v.wrapping_neg() } else { v })
}

fn data_size(directive: &str, arch: Arch) -> Option<usize> {
    Some(match (directive, arch) {
        (".byte", _) => 1,
        (".short" | ".hword" | ".2byte", _) | (".word", Arch::X86_64) => 2,
        (".long" | ".int" | ".4byte", _) | (".word", Arch::Aarch64) => 4,
        (".quad" | ".xword" | ".8byte", _) => 8,
        (".octa", _) => 16,
        _ => return None,
    })
}

fn mnemonic(head: &str) -> Cow<'_, str> {
    if head.bytes().any(|b| b.is_ascii_uppercase()) {
        Cow::Owned(head.to_ascii_lowercase())
    } else {
        Cow::Borrowed(head)
    }
}

fn instruction<'a>(line: usize, head: &'a str, rest: &'a str) -> Insn<'a> {
    match split_ops(rest) {
        Some(ops) => Insn { line, mnemonic: mnemonic(head), ops },
        None => Insn { line, mnemonic: Cow::Owned(format!("{head} with more than {OPS} operands")), ops: Ops::new() },
    }
}

fn directive(p: &mut Program<'_>, head: &str, rest: &str, arch: Arch) {
    match head {
        ".p2align" => {
            let align = 1usize << number(rest.split(',').next().unwrap_or("0")).unwrap_or(0);
            p.rodata.resize(p.rodata.len().next_multiple_of(align), 0);
        }
        ".zero" | ".space" => {
            p.rodata.resize(p.rodata.len() + usize::try_from(number(rest).unwrap_or(0)).unwrap_or(0), 0);
        }
        d => {
            if let Some(size) = data_size(d, arch) {
                for v in rest.split(',').filter_map(number) {
                    p.rodata.extend_from_slice(&v.to_le_bytes()[..size.min(8)]);
                    p.rodata.resize(p.rodata.len() + size.saturating_sub(8), 0);
                }
            }
        }
    }
}

pub fn parse(text: &str, arch: Arch) -> Program<'_> {
    let mut p = Program::default();
    let mut data = false;
    for (n, raw) in text.lines().enumerate() {
        let line = raw.trim();
        if line.starts_with(".section") {
            data = !line.contains(".text");
            continue;
        }
        if line == ".text" {
            data = false;
            continue;
        }
        if let Some(label) = line.strip_suffix(':') {
            if data {
                p.data_labels.insert(label, u64::try_from(p.rodata.len()).unwrap_or(u64::MAX));
            } else {
                p.labels.insert(label, p.insns.len());
            }
            continue;
        }
        let (head, rest) = line.split_once(char::is_whitespace).unwrap_or((line, ""));
        match (data, head) {
            (true, h) => directive(&mut p, h, rest, arch),
            (false, h) if !h.is_empty() && !h.starts_with('.') => p.insns.push(instruction(n + 1, h, rest)),
            _ => {}
        }
    }
    p
}
