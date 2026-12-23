use std::collections::BTreeMap;

use aa_core::Arch;

use super::program::{Program, number};
use super::state::STACK_TOP;

const SP: usize = 4;

fn moved(m: &str, ops: &[&str], sp: u64) -> Option<u64> {
    let imm = || ops.get(1).and_then(|o| number(o)).and_then(|n| u64::try_from(n).ok());
    match (m, ops.first().copied()) {
        ("push", _) => sp.checked_sub(8),
        ("pop", Some("rsp")) => None,
        ("pop", _) => sp.checked_add(8),
        ("sub", Some("rsp")) => sp.checked_sub(imm()?),
        ("add", Some("rsp")) => sp.checked_add(imm()?),
        (_, Some("rsp" | "esp" | "sp" | "spl")) => None,
        _ => Some(sp),
    }
}

pub fn offsets(p: &Program, arch: Arch) -> BTreeMap<usize, u64> {
    let mut seen: BTreeMap<usize, Option<u64>> = BTreeMap::new();
    if arch != Arch::X86_64 {
        return BTreeMap::new();
    }
    let mut work = vec![(0usize, STACK_TOP)];
    while let Some((pc, sp)) = work.pop() {
        match seen.get(&pc) {
            Some(&Some(old)) if old == sp => continue,
            Some(Some(_)) => {
                seen.insert(pc, None);
                continue;
            }
            Some(None) => continue,
            None => {
                seen.insert(pc, Some(sp));
            }
        }
        let Some(insn) = p.insns.get(pc) else { continue };
        let m = &*insn.mnemonic;
        let Some(next) = moved(m, &insn.ops, sp) else { continue };
        let label = insn.ops.first().and_then(|l| p.labels.get(l)).copied();
        match m {
            "ret" => {}
            "jmp" => work.extend(label.map(|l| (l, next))),
            _ if m.starts_with('j') => {
                work.extend(label.map(|l| (l, next)));
                work.push((pc + 1, next));
            }
            _ => work.push((pc + 1, next)),
        }
    }
    seen.into_iter().filter_map(|(pc, sp)| Some((pc, sp?))).collect()
}

pub const fn register(arch: Arch) -> Option<usize> {
    match arch {
        Arch::X86_64 => Some(SP),
        Arch::Aarch64 => None,
    }
}
