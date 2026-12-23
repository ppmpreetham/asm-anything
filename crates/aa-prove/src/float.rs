use std::ops::{Add, Div, Mul, Sub};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Fop {
    Add,
    Sub,
    Mul,
    Div,
    Sqrt,
    Fma,
    MinX86,
    MaxX86,
    Min,
    Max,
    MinNum,
    MaxNum,
    Eq,
    Lt,
    Le,
    Unord,
    Widen,
}

trait Ieee: Copy + PartialOrd + Add<Output = Self> + Sub<Output = Self> + Mul<Output = Self> + Div<Output = Self> {
    const QUIET: u64;
    fn load(bits: u64) -> Self;
    fn store(self) -> u64;
    fn root(self) -> Self;
    fn fused(self, b: Self, c: Self) -> Self;
    fn nan(self) -> bool;
    fn negative(self) -> bool;
    fn quiet(self) -> u64 {
        self.store() | Self::QUIET
    }
}

impl Ieee for f32 {
    const QUIET: u64 = 1 << 22;
    fn load(bits: u64) -> Self {
        Self::from_bits(u32::try_from(bits & u64::from(u32::MAX)).unwrap_or(0))
    }
    fn store(self) -> u64 {
        u64::from(self.to_bits())
    }
    fn root(self) -> Self {
        self.sqrt()
    }
    fn fused(self, b: Self, c: Self) -> Self {
        self.mul_add(b, c)
    }
    fn nan(self) -> bool {
        self.is_nan()
    }
    fn negative(self) -> bool {
        self.is_sign_negative()
    }
}

impl Ieee for f64 {
    const QUIET: u64 = 1 << 51;
    fn load(bits: u64) -> Self {
        Self::from_bits(bits)
    }
    fn store(self) -> u64 {
        self.to_bits()
    }
    fn root(self) -> Self {
        self.sqrt()
    }
    fn fused(self, b: Self, c: Self) -> Self {
        self.mul_add(b, c)
    }
    fn nan(self) -> bool {
        self.is_nan()
    }
    fn negative(self) -> bool {
        self.is_sign_negative()
    }
}

fn arm_extreme<F: Ieee>(a: F, b: F, want_min: bool, number: bool) -> u64 {
    match (a.nan(), b.nan()) {
        (true, false) if number => b.store(),
        (false, true) if number => a.store(),
        (true, _) => a.quiet(),
        (false, true) => b.quiet(),
        _ if a == b && a.negative() != b.negative() => {
            if a.negative() == want_min {
                a.store()
            } else {
                b.store()
            }
        }
        _ if (a < b) == want_min => a.store(),
        _ => b.store(),
    }
}

fn apply_in<F: Ieee>(op: Fop, args: &[u64]) -> u64 {
    let x = |i: usize| F::load(args.get(i).copied().unwrap_or(0));
    let (a, b) = (x(0), x(1));
    match op {
        Fop::Add => (a + b).store(),
        Fop::Sub => (a - b).store(),
        Fop::Mul => (a * b).store(),
        Fop::Div => (a / b).store(),
        Fop::Sqrt => a.root().store(),
        Fop::Fma => a.fused(b, x(2)).store(),
        Fop::MinX86 => if a < b { a } else { b }.store(),
        Fop::MaxX86 => if a > b { a } else { b }.store(),
        Fop::Min => arm_extreme(a, b, true, false),
        Fop::Max => arm_extreme(a, b, false, false),
        Fop::MinNum => arm_extreme(a, b, true, true),
        Fop::MaxNum => arm_extreme(a, b, false, true),
        Fop::Eq => u64::from(a == b),
        Fop::Lt => u64::from(a < b),
        Fop::Le => u64::from(a <= b),
        Fop::Unord => u64::from(a.nan() || b.nan()),
        Fop::Widen => a.store(),
    }
}

pub const fn quiet_nan(bits: u8) -> u64 {
    if bits == 32 { 0x7fc0_0000 } else { 0x7ff8_0000_0000_0000 }
}

impl Fop {
    pub const fn commutes(self) -> bool {
        matches!(self, Self::Add | Self::Mul | Self::Fma | Self::Eq | Self::Unord)
    }

    pub const fn result_width(self, operand: u8) -> u8 {
        match self {
            Self::Eq | Self::Lt | Self::Le | Self::Unord => 1,
            Self::Widen => 64,
            _ => operand,
        }
    }

    pub fn apply(self, operand: u8, args: &[u64]) -> u64 {
        match (self, operand) {
            (Self::Widen, _) => f64::from(f32::load(args.first().copied().unwrap_or(0))).store(),
            (_, 32) => apply_in::<f32>(self, args),
            _ => apply_in::<f64>(self, args),
        }
    }
}

pub fn ulps(a: u64, b: u64, bits: u8) -> u64 {
    let ordered = |v: u64| {
        let sign = 1u64 << (bits - 1);
        if v & sign == 0 { v | sign } else { !v & (sign | (sign - 1)) }
    };
    ordered(a).abs_diff(ordered(b))
}
