use serde::Deserialize;
use strum::{Display, EnumIter, EnumString, IntoStaticStr};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Display, IntoStaticStr)]
#[strum(serialize_all = "snake_case")]
pub enum Arch {
    X86_64,
    Aarch64,
}

impl Arch {
    pub const fn abis(self) -> [Abi; 3] {
        match self {
            Self::X86_64 => [Abi::SysvElf, Abi::SysvMacho, Abi::SysvCoff],
            Self::Aarch64 => [Abi::A64Elf, Abi::A64Macho, Abi::A64Coff],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Display, EnumIter, EnumString, IntoStaticStr)]
#[strum(serialize_all = "kebab-case")]
pub enum Abi {
    SysvElf,
    SysvMacho,
    SysvCoff,
    A64Elf,
    A64Macho,
    A64Coff,
}

impl Abi {
    pub const fn arch(self) -> Arch {
        match self {
            Self::SysvElf | Self::SysvMacho | Self::SysvCoff => Arch::X86_64,
            Self::A64Elf | Self::A64Macho | Self::A64Coff => Arch::Aarch64,
        }
    }

    pub const fn triple(self) -> &'static str {
        match self {
            Self::SysvElf => "x86_64-unknown-linux-gnu",
            Self::SysvMacho => "x86_64-apple-macos11",
            Self::SysvCoff => "x86_64-pc-windows-msvc",
            Self::A64Elf => "aarch64-unknown-linux-gnu",
            Self::A64Macho => "arm64-apple-macos11",
            Self::A64Coff => "aarch64-pc-windows-msvc",
        }
    }

    pub const fn is_elf(self) -> bool {
        matches!(self, Self::SysvElf | Self::A64Elf)
    }

    pub const fn is_macho(self) -> bool {
        matches!(self, Self::SysvMacho | Self::A64Macho)
    }

    pub const fn is_coff(self) -> bool {
        matches!(self, Self::SysvCoff | Self::A64Coff)
    }

    pub const fn int_args(self) -> &'static [&'static str] {
        match self {
            Self::SysvElf | Self::SysvMacho | Self::SysvCoff => &["rdi", "rsi", "rdx", "rcx", "r8", "r9"],
            Self::A64Elf | Self::A64Macho | Self::A64Coff => &["x0", "x1", "x2", "x3", "x4", "x5", "x6", "x7"],
        }
    }

    pub const fn callee_saved(self) -> &'static [&'static str] {
        match self {
            Self::SysvElf | Self::SysvMacho | Self::SysvCoff => &["rbx", "rbp", "r12", "r13", "r14", "r15"],
            Self::A64Elf | Self::A64Macho | Self::A64Coff => &[
                "x18", "x19", "x20", "x21", "x22", "x23", "x24", "x25", "x26", "x27", "x28", "x29", "v8", "v9", "v10",
                "v11", "v12", "v13", "v14", "v15",
            ],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Display, EnumIter, IntoStaticStr)]
#[strum(serialize_all = "lowercase")]
pub enum Feature {
    Sse2,
    Ssse3,
    Sse41,
    Sse42,
    Popcnt,
    Avx,
    Avx2,
    Bmi1,
    Bmi2,
    Fma,
    Lzcnt,
    Avx512f,
    Avx512bw,
    Avx512cd,
    Avx512dq,
    Avx512vl,
    Neon,
    Dotprod,
    Sve,
    Sve2,
}

impl Feature {
    pub const fn bit(self) -> u64 {
        1 << self as u32
    }

    pub const fn rust_name(self) -> &'static str {
        match self {
            Self::Sse41 => "sse4.1",
            Self::Sse42 => "sse4.2",
            Self::Sse2 => "sse2",
            Self::Ssse3 => "ssse3",
            Self::Popcnt => "popcnt",
            Self::Avx => "avx",
            Self::Avx2 => "avx2",
            Self::Bmi1 => "bmi1",
            Self::Bmi2 => "bmi2",
            Self::Fma => "fma",
            Self::Lzcnt => "lzcnt",
            Self::Avx512f => "avx512f",
            Self::Avx512bw => "avx512bw",
            Self::Avx512cd => "avx512cd",
            Self::Avx512dq => "avx512dq",
            Self::Avx512vl => "avx512vl",
            Self::Neon => "neon",
            Self::Dotprod => "dotprod",
            Self::Sve => "sve",
            Self::Sve2 => "sve2",
        }
    }

    pub fn c_macro(self) -> String {
        format!("AA_F_{}", <&str>::from(self).to_ascii_uppercase())
    }
}

#[derive(
    Debug,
    Clone,
    Copy,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    Display,
    EnumString,
    EnumIter,
    IntoStaticStr,
    Deserialize,
    serde::Serialize,
)]
pub enum Target {
    #[strum(serialize = "x86_64-v1")]
    #[serde(rename = "x86_64-v1")]
    X86V1,
    #[strum(serialize = "x86_64-v2")]
    #[serde(rename = "x86_64-v2")]
    X86V2,
    #[strum(serialize = "x86_64-v3")]
    #[serde(rename = "x86_64-v3")]
    X86V3,
    #[strum(serialize = "x86_64-v4")]
    #[serde(rename = "x86_64-v4")]
    X86V4,
    #[strum(serialize = "aarch64-neon")]
    #[serde(rename = "aarch64-neon")]
    A64Neon,
    #[strum(serialize = "aarch64-dotprod")]
    #[serde(rename = "aarch64-dotprod")]
    A64Dotprod,
    #[strum(serialize = "aarch64-sve")]
    #[serde(rename = "aarch64-sve")]
    A64Sve,
    #[strum(serialize = "aarch64-sve2")]
    #[serde(rename = "aarch64-sve2")]
    A64Sve2,
}

impl Target {
    pub const fn arch(self) -> Arch {
        match self {
            Self::X86V1 | Self::X86V2 | Self::X86V3 | Self::X86V4 => Arch::X86_64,
            Self::A64Neon | Self::A64Dotprod | Self::A64Sve | Self::A64Sve2 => Arch::Aarch64,
        }
    }

    pub const fn features(self) -> &'static [Feature] {
        use Feature::{
            Avx, Avx2, Avx512bw, Avx512cd, Avx512dq, Avx512f, Avx512vl, Bmi1, Bmi2, Dotprod, Fma, Lzcnt, Neon, Popcnt,
            Sse2, Sse41, Sse42, Ssse3, Sve, Sve2,
        };
        match self {
            Self::X86V1 => &[Sse2],
            Self::X86V2 => &[Sse2, Ssse3, Sse41, Sse42, Popcnt],
            Self::X86V3 => &[Sse2, Ssse3, Sse41, Sse42, Popcnt, Avx, Avx2, Bmi1, Bmi2, Fma, Lzcnt],
            Self::X86V4 => &[
                Sse2, Ssse3, Sse41, Sse42, Popcnt, Avx, Avx2, Bmi1, Bmi2, Fma, Lzcnt, Avx512f, Avx512bw, Avx512cd,
                Avx512dq, Avx512vl,
            ],
            Self::A64Neon => &[Neon],
            Self::A64Dotprod => &[Neon, Dotprod],
            Self::A64Sve => &[Neon, Sve],
            Self::A64Sve2 => &[Neon, Sve, Sve2],
        }
    }

    pub fn feature_mask(self) -> u64 {
        self.features().iter().fold(0, |m, f| m | f.bit())
    }

    pub const fn march(self) -> &'static str {
        match self {
            Self::X86V1 => "-march=x86-64",
            Self::X86V2 => "-march=x86-64-v2",
            Self::X86V3 => "-march=x86-64-v3",
            Self::X86V4 => "-march=x86-64-v4",
            Self::A64Neon => "-march=armv8-a",
            Self::A64Dotprod => "-march=armv8.2-a+dotprod",
            Self::A64Sve => "-march=armv8.2-a+sve",
            Self::A64Sve2 => "-march=armv9-a+sve2",
        }
    }

    pub const fn c_attr(self) -> &'static str {
        match self {
            Self::X86V1 => "sse2",
            Self::X86V2 => "sse4.2,popcnt",
            Self::X86V3 => "avx2,bmi,bmi2,fma,lzcnt,popcnt",
            Self::X86V4 => "avx512f,avx512bw,avx512cd,avx512dq,avx512vl,avx2,bmi,bmi2,fma,lzcnt",
            Self::A64Neon => "neon",
            Self::A64Dotprod => "dotprod",
            Self::A64Sve => "sve",
            Self::A64Sve2 => "sve2",
        }
    }

    pub const fn rust_features(self) -> &'static str {
        match self {
            Self::X86V1 => "sse2",
            Self::X86V2 => "sse2,ssse3,sse4.1,sse4.2,popcnt",
            Self::X86V3 => "avx,avx2,bmi1,bmi2,fma,lzcnt,popcnt",
            Self::X86V4 => "avx512f,avx512bw,avx512cd,avx512dq,avx512vl,avx2,bmi1,bmi2,fma,lzcnt",
            Self::A64Neon => "neon",
            Self::A64Dotprod => "neon,dotprod",
            Self::A64Sve => "neon,sve",
            Self::A64Sve2 => "neon,sve,sve2",
        }
    }

    pub fn ident(self) -> String {
        self.to_string().replace('-', "_")
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Variant {
    Asm(Target),
    Intrinsics(Target),
}

impl Variant {
    pub const fn target(self) -> Target {
        match self {
            Self::Asm(t) | Self::Intrinsics(t) => t,
        }
    }

    pub fn symbol(self, unit: &str) -> String {
        match self {
            Self::Asm(t) => format!("aa_{unit}_{}", t.ident()),
            Self::Intrinsics(t) => format!("aa_{unit}_{}_intr", t.ident()),
        }
    }

    pub fn label(self) -> String {
        match self {
            Self::Asm(t) => format!("asm:{t}"),
            Self::Intrinsics(t) => format!("intr:{t}"),
        }
    }
}
