use std::fmt::Write;

use miette::{Result, miette};

const DROP: &[&str] = &[
    ".cfi_",
    ".type",
    ".size",
    ".globl",
    ".file",
    ".ident",
    ".addrsig",
    ".intel_syntax",
    ".att_syntax",
    ".text",
    ".section",
    ".loh",
    ".build_version",
    ".subsections_via_symbols",
    ".def",
    ".scl",
    ".endef",
];
const DATA: &[&str] =
    &[".byte", ".short", ".hword", ".word", ".long", ".int", ".quad", ".xword", ".octa", ".zero", ".fill"];

pub fn import(compiled: &str, symbol: &str) -> Result<String> {
    let lines: Vec<&str> = compiled.lines().map(|l| strip_comment(l.trim())).collect();
    let underscored = format!("_{symbol}");
    let start = lines
        .iter()
        .position(|l| l.strip_suffix(':').is_some_and(|s| s == symbol || s == underscored))
        .ok_or_else(|| miette!("`{symbol}` is not in the compiler output"))?;
    let end = lines[start..]
        .iter()
        .position(|l| l.starts_with(".Lfunc_end") || l.starts_with(".size"))
        .map_or(lines.len(), |e| start + e);
    let mut out = String::with_capacity(compiled.len());
    out.push_str("AA_FUNC\n");
    for line in lines[start + 1..end].iter().filter_map(|l| code_line(l)) {
        out.push_str(&line);
        out.push('\n');
    }
    out.push_str("AA_ENDFUNC\n");
    let mark = out.len();
    rodata(&lines, &mut out);
    if out.len() > mark {
        out.insert_str(mark, "AA_RODATA\n");
    }
    Ok(out)
}

fn strip_comment(line: &str) -> &str {
    let cut = [line.find("//"), line.find("# ")].into_iter().flatten().min();
    cut.map_or(line, |p| &line[..p]).trim_end()
}

fn code_line(line: &str) -> Option<String> {
    let skip = line.is_empty() || line.starts_with('#') || DROP.iter().any(|d| line.starts_with(d));
    (!skip).then(|| if line.ends_with(':') { scoped(line) } else { format!("    {}", scoped(line)) })
}

fn rodata(lines: &[&str], out: &mut String) {
    let mut inside = false;
    for &line in lines {
        if line.starts_with(".section") {
            inside = line.contains("rodata")
                || line.contains("__const")
                || line.contains("__literal")
                || line.contains(".rdata");
            continue;
        }
        if line.starts_with(".text") || line.starts_with(".globl") {
            inside = false;
        }
        let constant_label = line.starts_with(".LCPI") || line.starts_with("lCPI");
        if inside && line.starts_with(".p2align") {
            out.push_str("AA_ALIGN ");
            out.push_str(line.trim_start_matches(".p2align").split(',').next().unwrap_or("4").trim());
            out.push('\n');
        } else if inside && constant_label && line.ends_with(':') || inside && DATA.iter().any(|d| line.starts_with(d))
        {
            if line.ends_with(':') {
                out.push_str(&scoped(line));
            } else {
                out.push_str("    ");
                out.push_str(line);
            }
            out.push('\n');
        }
    }
}

fn scoped(line: &str) -> String {
    let page = |s: &str| s.replace(":lo12:.L", "AA_LO12_MARK").replace("@PAGEOFF", "").replace("@PAGE", "");
    let mut out = String::with_capacity(line.len() + 16);
    let line = page(line);
    let mut rest = line.as_str();
    while let Some(i) = rest.find(".L").or_else(|| rest.find("AA_LO12_MARK")) {
        let (head, tail) = rest.split_at(i);
        out.push_str(head);
        let (lo12, tail) = tail.strip_prefix("AA_LO12_MARK").map_or((false, &tail[2..]), |t| (true, t));
        let end = tail.find(|c: char| !(c.is_ascii_alphanumeric() || c == '_')).unwrap_or(tail.len());
        let name = &tail[..end];
        let _ = write!(out, "{}({name})", if lo12 { "AA_LO12" } else { "AA_LBL" });
        rest = &tail[end..];
    }
    out.push_str(rest);
    adrp(&out)
}

fn adrp(line: &str) -> String {
    match line.trim_start().strip_prefix("adrp") {
        Some(ops) if ops.contains("AA_LBL(") => line.replacen("AA_LBL(", "AA_PAGE(", 1),
        _ => line.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::import;

    #[test]
    fn imports_x86_with_constant_pool() {
        let clang = "\t.intel_syntax noprefix\n\t.section\t.rodata.cst16,\"aM\",@progbits,16\n\t.p2align\t4, 0x0\n.LCPI0_0:\n\t.byte\t1\n\t.byte\t2\n\t.text\n\t.globl\tk\n\t.p2align\t4, 0x90\n\t.type\tk,@function\nk:\n\t.cfi_startproc\n# %bb.0:\n\ttest\trsi, rsi\n\tje\t.LBB0_2\n\tmovdqa\txmm0, xmmword ptr [rip + .LCPI0_0]\n.LBB0_2:\n\tret\n.Lfunc_end0:\n\t.size\tk, .Lfunc_end0-k\n";
        insta::assert_snapshot!(import(clang, "k").expect("imports"));
    }

    #[test]
    fn imports_aarch64_page_relocations() {
        let clang = "\t.section\t.rodata.cst16,\"aM\",@progbits,16\n\t.p2align\t4, 0x0\n.LCPI0_0:\n\t.xword\t1\n\t.text\n\t.globl\tk\nk:                      // @k\n\tstr\td10, [sp, #-32]!         // 8-byte Folded Spill\n\tadrp\tx8, .LCPI0_0\n\tldr\tq0, [x8, :lo12:.LCPI0_0]\n\tcbz\tx1, .LBB0_2\n.LBB0_2:\n\tret\n.Lfunc_end0:\n";
        insta::assert_snapshot!(import(clang, "k").expect("imports"));
    }
}
