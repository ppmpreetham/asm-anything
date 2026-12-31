mod a64;
mod a64f;
mod a64s;
mod a64v;
mod a64w;
mod arith;
mod build;
mod canon;
mod eval;
mod float;
mod fold;
mod frame;
mod heap;
mod invariant;
mod konst;
mod lean;
mod lin;
mod linear;
mod literals;
mod opened;
mod program;
mod prove;
mod relations;
mod run;
mod sat;
mod segment;
mod setup;
mod show;
mod simd;
mod simplex;
mod state;
mod sums;
mod sve;
mod svedata;
mod svemem;
mod term;
mod translate;
mod unbounded;
mod witness;
mod x86;
mod x86f;
mod x86k;
mod x86m;
mod x86p;
mod x86s;
mod x86v;

pub use lean::{Certificate, certificate};
pub use prove::{ArgValue, Verdict, Witness, plan, prove};
pub use unbounded::{Unbounded, unbounded};

fn setup_names(arch: aa_core::Arch, g: usize) -> String {
    match arch {
        aa_core::Arch::X86_64 => x86::GPR_NAMES.get(g).map_or_else(|| format!("r{g}"), |n| n[0].to_owned()),
        aa_core::Arch::Aarch64 if g == 31 => "sp".to_owned(),
        aa_core::Arch::Aarch64 => format!("x{g}"),
    }
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_linear;
#[cfg(test)]
mod tests_masks;
#[cfg(test)]
mod tests_simd;
#[cfg(test)]
mod tests_unbounded;
