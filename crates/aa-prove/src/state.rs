use arrayvec::ArrayVec;

use super::heap::Mem;
use super::term::{Access, T, Terms};

pub const RODATA_BASE: u64 = 0x0010_0000_0000;
pub const STACK_TOP: u64 = 0x0020_0000_0000;
pub const STACK_SIZE: u64 = 0x1_0000;
pub const VBYTES: usize = 64;
pub const SVE_LENGTHS: [usize; 3] = [16, 32, 64];
pub const OPEN_BASE: u64 = 1 << 62;
const OPEN_SHIFT: u32 = 24;
const REGION_SHIFT: u32 = 24;

pub type Bytes = ArrayVec<T, VBYTES>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Buffer(usize),
    Rodata,
    Stack,
}

#[derive(Debug, Clone, Copy)]
pub struct Region {
    pub base: u64,
    pub len: u64,
    pub writable: bool,
    pub kind: Kind,
    pub first: Option<T>,
}

#[derive(Debug, Clone, Copy)]
pub enum Flags {
    Unset,
    Sub { a: T, b: T },
    Add { a: T, r: T },
    Logic { r: T },
    Bits { z: T, c: T },
    Pred { n: T, z: T, c: T },
}

#[derive(Debug, Clone, Copy)]
pub struct State<'a> {
    pub gpr: [T; 32],
    pub vreg: [[T; VBYTES]; 32],
    pub pred: [T; 16],
    pub flags: Flags,
    pub mem: Mem,
    pub pc: usize,
    pub vl: usize,
    pub open: bool,
    pub regions: &'a [Region],
    pub rodata: &'a [u8],
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Stop {
    Fault { line: usize, what: String },
    Unsupported { line: usize, what: String },
    Limit,
}

fn fault(line: usize, what: String) -> Stop {
    Stop::Fault { line, what }
}

impl State<'_> {
    pub fn locate(&self, t: &mut Terms, addr: T, line: usize) -> Result<u64, Stop> {
        match (t.konst(addr), self.open) {
            (Some(v), false) => Ok(v),
            (Some(v), true) if self.region(v, 1).is_some() => Ok(v),
            (_, true) => Ok(OPEN_BASE + (u64::from(addr.id()) << OPEN_SHIFT)),
            (None, false) => Err(Stop::Unsupported { line, what: "memory address depends on input data".into() }),
        }
    }

    pub fn guarded(t: &mut Terms, addr: u64, size: u64, write: bool, guard: Option<T>, line: usize) -> Option<()> {
        let rel = addr.checked_sub(OPEN_BASE)?;
        let base = t.term(rel >> OPEN_SHIFT)?;
        let offset = t.c(rel & ((1 << OPEN_SHIFT) - 1), 64);
        let at = t.add(base, offset);
        t.accesses.push(Access { addr: at, size, write, guard, line });
        Some(())
    }

    fn region(&self, addr: u64, size: u64) -> Option<(usize, Region)> {
        self.regions
            .iter()
            .copied()
            .enumerate()
            .find(|(_, r)| addr >= r.base && addr.saturating_add(size) <= r.base + r.len)
    }

    fn key(index: usize, r: Region, addr: u64) -> u32 {
        let index = u32::try_from(index).unwrap_or(0) << REGION_SHIFT;
        index | u32::try_from(addr - r.base).unwrap_or(0)
    }

    pub fn load(&self, t: &mut Terms, addr: u64, size: u64, line: usize) -> Result<Bytes, Stop> {
        let wide = usize::try_from(size).ok().filter(|&n| n <= VBYTES);
        let Some(n) = wide else {
            return Err(Stop::Unsupported { line, what: format!("a {size}-byte access") });
        };
        if self.open && Self::guarded(t, addr, size, false, None, line).is_some() {
            return Ok((0..n).map(|_| t.var(8)).collect());
        }
        let Some((index, r)) = self.region(addr, size) else {
            return Err(fault(line, format!("reads {size} bytes at {}, outside every buffer", self.describe(addr))));
        };
        Ok((addr..addr + size)
            .map(|a| {
                let at = a - r.base;
                let stored = if r.writable { t.load_cell(self.mem, Self::key(index, r, a)) } else { None };
                stored.unwrap_or_else(|| match (r.kind, r.first) {
                    (Kind::Buffer(_), Some(first)) => T::from_id(first.id() + u32::try_from(at).unwrap_or(0)),
                    (Kind::Rodata, _) => {
                        let byte = usize::try_from(at).ok().and_then(|i| self.rodata.get(i)).copied().unwrap_or(0);
                        t.c(u64::from(byte), 8)
                    }
                    _ if self.open => t.var(8),
                    _ => t.c(0, 8),
                })
            })
            .collect())
    }

    pub fn store(&mut self, t: &mut Terms, addr: u64, data: &[T], line: usize) -> Result<(), Stop> {
        let size = u64::try_from(data.len()).unwrap_or(u64::MAX);
        if self.open && Self::guarded(t, addr, size, true, None, line).is_some() {
            return Ok(());
        }
        match self.region(addr, size) {
            Some((index, r)) if r.writable => {
                self.mem = t.store_cells(self.mem, Self::key(index, r, addr), data);
                Ok(())
            }
            Some(_) => Err(fault(line, format!("writes {size} bytes at {}, a read-only buffer", self.describe(addr)))),
            None => Err(fault(line, format!("writes {size} bytes at {}, outside every buffer", self.describe(addr)))),
        }
    }

    pub fn written(&self, t: &Terms, addr: u64) -> Option<T> {
        self.region(addr, 1).and_then(|(index, r)| t.load_cell(self.mem, Self::key(index, r, addr)))
    }

    fn describe(&self, addr: u64) -> String {
        self.regions
            .iter()
            .filter(|r| r.kind != Kind::Rodata)
            .map(|r| (r, addr.cast_signed().wrapping_sub(r.base.cast_signed())))
            .min_by_key(|(_, d)| d.unsigned_abs())
            .map_or_else(
                || format!("{addr:#x}"),
                |(r, d)| match r.kind {
                    Kind::Buffer(i) => format!("buffer {i}{d:+} (length {})", r.len),
                    Kind::Stack => format!("stack{:+}", addr.cast_signed().wrapping_sub(STACK_TOP.cast_signed())),
                    Kind::Rodata => format!("{addr:#x}"),
                },
            )
    }
}
