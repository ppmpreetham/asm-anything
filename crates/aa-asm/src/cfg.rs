use std::collections::HashMap;

use aa_core::Arch;

use super::insn::Insn;

#[derive(Debug)]
pub struct Cfg {
    pub succ: Vec<Vec<usize>>,
}

pub fn labels(text: &str, insns: &[Insn<'_>]) -> HashMap<String, usize> {
    text.lines()
        .enumerate()
        .filter_map(|(i, l)| l.trim().strip_suffix(':').map(|name| (name.to_owned(), i + 1)))
        .map(|(name, line)| (name, insns.iter().position(|insn| insn.line > line).unwrap_or(insns.len())))
        .collect()
}

pub fn build(text: &str, insns: &[Insn<'_>], arch: Arch) -> Cfg {
    let labels = labels(text, insns);
    let target = |insn: &Insn<'_>| insn.operands().last().and_then(|t| labels.get(t).copied());
    let succ = insns
        .iter()
        .enumerate()
        .map(|(i, insn)| {
            let next = (i + 1 < insns.len()).then_some(i + 1);
            match flow(insn.mnemonic, arch) {
                Flow::Stop => Vec::new(),
                Flow::Jump => target(insn).into_iter().collect(),
                Flow::Branch => target(insn).into_iter().chain(next).collect(),
                Flow::Next => next.into_iter().collect(),
            }
        })
        .collect();
    Cfg { succ }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Flow {
    Next,
    Jump,
    Branch,
    Stop,
}

pub fn flow(m: &str, arch: Arch) -> Flow {
    match arch {
        Arch::X86_64 => match m {
            "ret" | "ud2" => Flow::Stop,
            "jmp" => Flow::Jump,
            _ if m.starts_with('j') => Flow::Branch,
            _ => Flow::Next,
        },
        Arch::Aarch64 => match m {
            "ret" | "br" | "brk" => Flow::Stop,
            "b" => Flow::Jump,
            "cbz" | "cbnz" | "tbz" | "tbnz" => Flow::Branch,
            _ if m.starts_with("b.") => Flow::Branch,
            _ => Flow::Next,
        },
    }
}

pub fn forward(cfg: &Cfg, entry: bool, step: impl Fn(usize, bool) -> bool) -> Vec<Option<bool>> {
    let mut state: Vec<Option<bool>> = vec![None; cfg.succ.len()];
    let mut work = Vec::from([(0usize, entry)]);
    while let Some((i, value)) = work.pop() {
        let Some(slot) = state.get_mut(i) else { continue };
        let joined = slot.map_or(value, |old| old || value);
        if *slot == Some(joined) {
            continue;
        }
        *slot = Some(joined);
        let out = step(i, joined);
        work.extend(cfg.succ[i].iter().map(|&s| (s, out)));
    }
    state
}
