use std::fmt::Write;

use aa_core::{Abi, Arch};
use miette::{Result, bail, miette};

use super::regs::substitute;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Output {
    Asm,
    Typed,
}

#[derive(Debug, Clone, Copy)]
enum Line<'a> {
    If(&'a str),
    Else,
    Endif,
    Annotation(&'a str),
    Func,
    EndFunc,
    Rodata,
    Text,
    Align(&'a str),
    Adr(&'a str),
    Code(&'a str, Option<&'a str>),
    Todo,
    Skip,
}

#[derive(Debug)]
struct Frame {
    taking: bool,
    taken: bool,
    parent: bool,
}

#[derive(Debug)]
struct Expander {
    abi: Abi,
    symbol: String,
    scope: String,
    out: Output,
    text: String,
    frames: Vec<Frame>,
    funcs: usize,
    open: bool,
}

pub fn expand(src: &str, abi: Abi, symbol: &str, out: Output) -> Result<String> {
    let mut ex = Expander {
        abi,
        symbol: if abi.is_macho() { format!("_{symbol}") } else { symbol.to_owned() },
        scope: symbol.to_owned(),
        out,
        text: String::with_capacity(src.len() + src.len() / 4),
        frames: Vec::new(),
        funcs: 0,
        open: false,
    };
    if abi.arch() == Arch::X86_64 {
        ex.put(".intel_syntax noprefix");
    }
    ex.put(".text");
    src.lines()
        .enumerate()
        .try_for_each(|(n, raw)| ex.line(classify(raw, abi.arch())).map_err(|e| miette!("line {}: {e}", n + 1)))?;
    ex.finish()
}

fn classify(raw: &str, arch: Arch) -> Line<'_> {
    let t = raw.trim();
    match t {
        "#else" => return Line::Else,
        "#endif" => return Line::Endif,
        "AA_FUNC" => return Line::Func,
        "AA_ENDFUNC" => return Line::EndFunc,
        "AA_RODATA" => return Line::Rodata,
        "AA_TEXT" => return Line::Text,
        "AA_TODO" => return Line::Todo,
        _ => {}
    }
    if let Some(c) = t.strip_prefix("#if ") {
        return Line::If(c.trim());
    }
    if t.starts_with("#:") || t.starts_with("#!") {
        return Line::Annotation(t);
    }
    if t.starts_with('#') || t.starts_with("//") {
        return Line::Skip;
    }
    if let Some(rest) = t.strip_prefix("AA_ALIGN") {
        return Line::Align(rest.trim());
    }
    if let Some(rest) = t.strip_prefix("AA_ADR") {
        return Line::Adr(rest.trim());
    }
    let (code, ann) = match raw.find("#:") {
        Some(p) => (&raw[..p], Some(raw[p..].trim())),
        None => (raw, None),
    };
    let code = strip_comment(code, arch);
    if code.trim().is_empty() && ann.is_none() { Line::Skip } else { Line::Code(code.trim_end(), ann) }
}

fn strip_comment(s: &str, arch: Arch) -> &str {
    let cut =
        [s.find("//"), s.find("/*"), (arch == Arch::X86_64).then(|| s.find('#')).flatten()].into_iter().flatten().min();
    cut.map_or(s, |p| &s[..p])
}

impl Expander {
    fn active(&self) -> bool {
        self.frames.last().is_none_or(|f| f.taking && f.parent)
    }

    fn line(&mut self, line: Line<'_>) -> Result<()> {
        match line {
            Line::If(c) => {
                let parent = self.active();
                let v = cond(c, self.abi)?;
                self.frames.push(Frame { taking: v, taken: v, parent });
            }
            Line::Else => {
                let f = self.frames.last_mut().ok_or_else(|| miette!("#else without #if"))?;
                f.taking = !f.taken;
                f.taken = true;
            }
            Line::Endif => {
                self.frames.pop().ok_or_else(|| miette!("#endif without #if"))?;
            }
            _ if !self.active() => {}
            other => self.emit(other)?,
        }
        Ok(())
    }

    fn put(&mut self, line: &str) {
        self.text.push_str(line);
        self.text.push('\n');
    }

    fn emit(&mut self, line: Line<'_>) -> Result<()> {
        match line {
            Line::Annotation(a) => self.annotate(a),
            Line::Func => self.func()?,
            Line::EndFunc => self.end_func()?,
            Line::Rodata => self.put(rodata(self.abi)),
            Line::Text => self.put(".text"),
            Line::Align(n) => {
                let _ = writeln!(self.text, ".p2align {n}");
            }
            Line::Adr(rest) => self.adr(rest)?,
            Line::Code(code, ann) => {
                if !code.trim().is_empty() {
                    let code = substitute(code, self.abi, &self.scope)?;
                    if self.abi.is_macho() {
                        self.put(&code.replace(".L", "L"));
                    } else {
                        self.put(&code);
                    }
                }
                if let Some(a) = ann {
                    self.annotate(a);
                }
            }
            Line::Todo => return Err(miette!("unfinished stub: replace AA_TODO with the kernel")),
            Line::If(_) | Line::Else | Line::Endif | Line::Skip => {}
        }
        Ok(())
    }

    fn annotate(&mut self, a: &str) {
        if self.out == Output::Typed {
            self.put(a);
        }
    }

    fn func(&mut self) -> Result<()> {
        if self.funcs > 0 {
            bail!("one AA_FUNC per source");
        }
        self.funcs += 1;
        self.open = true;
        let sym = &self.symbol;
        let _ = writeln!(self.text, ".globl {sym}\n.p2align 4");
        if self.abi.is_elf() {
            let kind = if self.abi.arch() == Arch::X86_64 { "@function" } else { "%function" };
            let _ = writeln!(self.text, ".type {sym},{kind}");
        }
        if self.abi.is_coff() {
            let _ = writeln!(self.text, ".def {sym}\n.scl 2\n.type 32\n.endef");
        }
        let _ = writeln!(self.text, "{sym}:");
        Ok(())
    }

    fn end_func(&mut self) -> Result<()> {
        if !std::mem::take(&mut self.open) {
            bail!("AA_ENDFUNC without AA_FUNC");
        }
        if self.abi.is_elf() {
            let _ = writeln!(self.text, ".size {0}, .-{0}", self.symbol);
        }
        Ok(())
    }

    fn adr(&mut self, rest: &str) -> Result<()> {
        if self.abi.arch() != Arch::Aarch64 {
            bail!("AA_ADR is AArch64 only, use [rip + AA_LBL(x)] on x86_64");
        }
        let rest = substitute(rest, self.abi, &self.scope)?;
        let (reg, label) = rest.split_once(',').ok_or_else(|| miette!("AA_ADR <reg>, <label>"))?;
        let (reg, label) = (reg.trim(), label.trim());
        let (page, off) = if self.abi.is_macho() {
            (format!("{label}@PAGE"), format!("{label}@PAGEOFF"))
        } else {
            (label.to_owned(), format!(":lo12:{label}"))
        };
        let _ = writeln!(self.text, "    adrp {reg}, {page}\n    add {reg}, {reg}, {off}");
        Ok(())
    }

    fn finish(mut self) -> Result<String> {
        let problem = match (self.frames.is_empty(), self.funcs, self.open) {
            (false, ..) => Some("unterminated #if"),
            (_, 0, _) => Some("no AA_FUNC"),
            (_, _, true) => Some("AA_FUNC without AA_ENDFUNC"),
            _ => None,
        };
        if let Some(problem) = problem {
            bail!("{problem}");
        }
        if self.abi.arch() == Arch::X86_64 {
            self.put(".att_syntax prefix");
        }
        self.put(".text");
        Ok(self.text)
    }
}

fn cond(c: &str, abi: Abi) -> Result<bool> {
    let (neg, name) = c.strip_prefix('!').map_or((false, c), |r| (true, r.trim()));
    let v = match name {
        "AA_ELF" => abi.is_elf(),
        "AA_MACHO" => abi.is_macho(),
        "AA_COFF" => abi.is_coff(),
        other => return Err(miette!("unknown condition `{other}`")),
    };
    Ok(v != neg)
}

const fn rodata(abi: Abi) -> &'static str {
    match abi {
        Abi::SysvMacho | Abi::A64Macho => ".section __TEXT,__const",
        Abi::SysvCoff | Abi::A64Coff => ".section .rdata,\"dr\"",
        Abi::SysvElf | Abi::A64Elf => ".section .rodata",
    }
}

#[cfg(test)]
mod tests;
