use aa_core::{Abi, Arch};
use miette::{Result, miette};

pub fn substitute(line: &str, abi: Abi, scope: &str) -> Result<String> {
    let mut out = String::with_capacity(line.len() + 8);
    let mut rest = line;
    while let Some(start) = rest.find(|c: char| c.is_ascii_alphabetic() || c == '_') {
        let (before, tail) = rest.split_at(start);
        out.push_str(before);
        let end = tail.find(|c: char| !(c.is_ascii_alphanumeric() || c == '_')).unwrap_or(tail.len());
        let (word, after) = tail.split_at(end);
        let glued = out.ends_with(|c: char| c.is_ascii_alphanumeric() || c == '.' || c == '_');
        rest = match (glued, word) {
            (false, "AA_LBL" | "AA_SYM" | "AA_PAGE" | "AA_LO12") => {
                let (name, after) = call_arg(after)?;
                out.push_str(&reference(word, abi, scope, name));
                after
            }
            (false, _) => {
                out.push_str(arg_reg(word, abi)?.as_deref().unwrap_or(word));
                after
            }
            (true, _) => {
                out.push_str(word);
                after
            }
        };
    }
    out.push_str(rest);
    Ok(out)
}

fn reference(word: &str, abi: Abi, scope: &str, name: &str) -> String {
    let label = local_label(abi, scope, name);
    match (word, abi.is_macho()) {
        ("AA_SYM", _) => symbol(abi, name),
        ("AA_PAGE", true) => format!("{label}@PAGE"),
        ("AA_LO12", true) => format!("{label}@PAGEOFF"),
        ("AA_LO12", false) => format!(":lo12:{label}"),
        _ => label,
    }
}

fn local_label(abi: Abi, scope: &str, name: &str) -> String {
    if abi.is_macho() { format!("L{scope}_{name}") } else { format!(".L{scope}_{name}") }
}

fn call_arg(s: &str) -> Result<(&str, &str)> {
    let inner = s.strip_prefix('(').ok_or_else(|| miette!("expected `(`"))?;
    let close = inner.find(')').ok_or_else(|| miette!("expected `)`"))?;
    Ok((inner[..close].trim(), &inner[close + 1..]))
}

fn symbol(abi: Abi, name: &str) -> String {
    if abi.is_macho() { format!("_{name}") } else { name.to_owned() }
}

fn arg_reg(word: &str, abi: Abi) -> Result<Option<String>> {
    let Some(rest) = word.strip_prefix("ARG") else { return Ok(None) };
    let split = rest.find(|c: char| !c.is_ascii_digit()).unwrap_or(rest.len());
    let (digits, suffix) = rest.split_at(split);
    let Ok(n) = digits.parse::<usize>() else { return Ok(None) };
    match (abi.arch(), abi.int_args().get(n), suffix) {
        (Arch::Aarch64, Some(_), "") => Ok(Some(format!("x{n}"))),
        (Arch::Aarch64, Some(_), "d") => Ok(Some(format!("w{n}"))),
        (Arch::X86_64, Some(r), "") => Ok(Some((*r).to_owned())),
        (Arch::X86_64, Some(r), "d") => Ok(Some(sub_reg(r, Width::D))),
        (Arch::X86_64, Some(r), "w") => Ok(Some(sub_reg(r, Width::W))),
        (Arch::X86_64, Some(r), "b") => Ok(Some(sub_reg(r, Width::B))),
        _ => Err(miette!("{word} is not an argument register on {abi}")),
    }
}

#[derive(Debug, Clone, Copy)]
enum Width {
    D,
    W,
    B,
}

fn sub_reg(r: &str, w: Width) -> String {
    match (r.strip_prefix('r').filter(|n| n.bytes().all(|b| b.is_ascii_digit())), w) {
        (Some(n), Width::D) => format!("r{n}d"),
        (Some(n), Width::W) => format!("r{n}w"),
        (Some(n), Width::B) => format!("r{n}b"),
        (None, Width::D) => format!("e{}", &r[1..]),
        (None, Width::W) => r[1..].to_owned(),
        (None, Width::B) => match &r[1..] {
            "di" => "dil".into(),
            "si" => "sil".into(),
            other => format!("{}l", &other[..1]),
        },
    }
}
