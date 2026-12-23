use arrayvec::ArrayVec;

use aa_core::{Access, Arch, Contract, Lang, LenExpr, ParamKind, Scalar};

use super::heap::Mem;
use super::simd::lane_bytes;
use super::state::{Flags, Kind, RODATA_BASE, Region, STACK_SIZE, STACK_TOP, SVE_LENGTHS, State, VBYTES};
use super::term::{T, Terms};

pub const BUFFER_STRIDE: u64 = 0x1_0000_0000;
pub const MAX_PARAMS: usize = 16;
const X86_ARGS: [usize; 6] = [7, 6, 2, 1, 8, 9];

pub type Layout = ArrayVec<Region, { MAX_PARAMS + 2 }>;

#[derive(Debug, Clone, Copy)]
pub struct Buffer {
    pub param: usize,
    pub base: u64,
    pub len: u64,
    pub writable: bool,
    pub first: Option<T>,
}

impl Buffer {
    pub fn byte(self, k: u64) -> Option<T> {
        self.first.filter(|_| k < self.len).map(|f| T::from_id(f.id() + u32::try_from(k).unwrap_or(0)))
    }
}

#[derive(Debug, Clone, Copy)]
pub enum Arg {
    Buffer(usize),
    Value(T),
}

#[derive(Debug, Default)]
pub struct Inputs<'a> {
    pub args: ArrayVec<Arg, MAX_PARAMS>,
    pub ints: ArrayVec<T, MAX_PARAMS>,
    pub floats: ArrayVec<[T; 16], MAX_PARAMS>,
    pub buffers: ArrayVec<Buffer, MAX_PARAMS>,
    pub scalars: ArrayVec<(&'a str, T), MAX_PARAMS>,
    pub vl: usize,
}

fn len_value(c: &Contract, length: usize, index: usize) -> Option<u64> {
    c.params.iter().find_map(|p| match p.kind {
        ParamKind::Buffer { len: len @ LenExpr::Param { index: i, .. }, .. } if i == index => {
            len.param_value(length).map(|(_, v)| v)
        }
        _ => None,
    })
}

fn scalar<'a>(i: &mut Inputs<'a>, t: &mut Terms, name: &'a str, ty: Scalar) {
    let w = u8::try_from(ty.size() * 8).unwrap_or(64);
    let value = t.var(w);
    i.scalars.push((name, value));
    i.args.push(Arg::Value(value));
    if ty.is_float() {
        let mut lanes = [value; 16];
        let bytes = lane_bytes(t, value);
        lanes.iter_mut().enumerate().for_each(|(k, b)| *b = bytes.get(k).copied().unwrap_or_else(|| t.var(8)));
        i.floats.push(lanes);
    } else if w < 64 {
        let garbage = t.var(64 - w);
        i.ints.push(t.concat(garbage, value));
    } else {
        i.ints.push(value);
    }
}

pub fn inputs<'a>(c: &'a Contract, length: usize, align: u64, t: &mut Terms) -> Inputs<'a> {
    let values: ArrayVec<u64, MAX_PARAMS> = (0..c.params.len()).map(|i| len_value(c, length, i).unwrap_or(0)).collect();
    let mut i = Inputs { vl: SVE_LENGTHS[0], ..Inputs::default() };
    for (k, p) in c.params.iter().enumerate() {
        match p.kind {
            ParamKind::Buffer { elem, access, len } => {
                let base = BUFFER_STRIDE * (u64::try_from(k).unwrap_or(0) + 1) + align;
                let n = u64::try_from(len.eval(&values) * elem.size()).unwrap_or(0);
                let first = (n > 0).then(|| t.var(8));
                (1..n).for_each(|_| {
                    t.var(8);
                });
                i.args.push(Arg::Buffer(i.buffers.len()));
                i.buffers.push(Buffer { param: k, base, len: n, writable: access != Access::Ro, first });
                i.ints.push(t.c(base, 64));
            }
            _ if len_value(c, length, k).is_some() => {
                let v = t.c(values[k], 64);
                i.args.push(Arg::Value(v));
                i.ints.push(v);
            }
            _ => scalar(&mut i, t, &p.name, c.kernel_type(p)),
        }
    }
    i
}

pub fn layout(i: &Inputs<'_>, rodata: &[u8]) -> Layout {
    let buffers = i.buffers.iter().map(|b| Region {
        base: b.base,
        len: b.len,
        writable: b.writable,
        kind: Kind::Buffer(b.param),
        first: b.first,
    });
    let stack =
        Region { base: STACK_TOP - STACK_SIZE, len: STACK_SIZE, writable: true, kind: Kind::Stack, first: None };
    let len = u64::try_from(rodata.len()).unwrap_or(0);
    let constants = Region { base: RODATA_BASE, len, writable: false, kind: Kind::Rodata, first: None };
    buffers.chain([stack, constants]).collect()
}

pub fn initial<'a>(arch: Arch, i: &Inputs<'_>, regions: &'a [Region], rodata: &'a [u8], t: &mut Terms) -> State<'a> {
    let zero = t.c(0, 8);
    let mut s = State {
        gpr: [zero; 32],
        vreg: [[zero; VBYTES]; 32],
        pred: [zero; 16],
        flags: Flags::Unset,
        mem: Mem::default(),
        pc: 0,
        vl: i.vl,
        open: false,
        regions,
        rodata,
    };
    s.gpr.iter_mut().for_each(|g| *g = t.var(64));
    s.vreg.iter_mut().flatten().for_each(|b| *b = t.var(8));
    s.pred.iter_mut().for_each(|p| *p = t.var(64));
    let order: &[usize] = match arch {
        Arch::X86_64 => &X86_ARGS,
        Arch::Aarch64 => &[0, 1, 2, 3, 4, 5, 6, 7],
    };
    order.iter().zip(&i.ints).for_each(|(&r, &v)| s.gpr[r] = v);
    i.floats.iter().zip(&mut s.vreg).for_each(|(f, v)| v[..16].copy_from_slice(f));
    s.gpr[if arch == Arch::X86_64 { 4 } else { 31 }] = t.c(STACK_TOP, 64);
    s
}

pub fn callee_saved(arch: Arch, lang: Lang) -> &'static [usize] {
    match (arch, lang) {
        (Arch::X86_64, Lang::Go) => &[4, 5],
        (Arch::Aarch64, Lang::Go) => &[18, 28, 29, 30, 31],
        (Arch::X86_64, _) => &[3, 4, 5, 12, 13, 14, 15],
        (Arch::Aarch64, _) => &[19, 20, 21, 22, 23, 24, 25, 26, 27, 28, 29, 30, 31],
    }
}
