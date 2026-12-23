use std::hash::{BuildHasher, Hash, Hasher};
use std::ops::Range;

use hashbrown::{DefaultHashBuilder, HashTable};

use super::float::Fop;
use super::heap::Heap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct T(u32);

impl T {
    pub const fn id(self) -> u32 {
        self.0
    }

    pub(crate) const fn from_id(id: u32) -> Self {
        Self(id)
    }

    fn at(self) -> usize {
        index(self.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Span {
    start: u32,
    len: u32,
}

impl Span {
    pub fn len(self) -> usize {
        index(self.len)
    }

    fn range(self) -> Range<usize> {
        index(self.start)..index(self.start) + index(self.len)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Cmp {
    Eq,
    Ult,
    Slt,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Bit {
    And,
    Or,
    Xor,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Shift {
    Shl,
    Lshr,
    Ashr,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Nary {
    Add,
    Bits(Bit),
    Float(Fop),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Node {
    Const(u64),
    Var(u32),
    Add(Span),
    Mul(T, T),
    Bits(Bit, Span),
    Not(T),
    Shift(Shift, T, T),
    Extract(T, u8),
    Concat(T, T),
    Zext(T),
    Sext(T),
    Ite(T, T, T),
    Cmp(Cmp, T, T),
    Float(Fop, Span),
}

impl Node {
    const fn fixed(self) -> ([T; 3], usize) {
        let z = T(0);
        match self {
            Self::Const(_) | Self::Var(_) | Self::Add(_) | Self::Bits(..) | Self::Float(..) => ([z; 3], 0),
            Self::Not(a) | Self::Extract(a, _) | Self::Zext(a) | Self::Sext(a) => ([a, z, z], 1),
            Self::Mul(a, b) | Self::Shift(_, a, b) | Self::Concat(a, b) | Self::Cmp(_, a, b) => ([a, b, z], 2),
            Self::Ite(c, a, b) => ([c, a, b], 3),
        }
    }

    pub const fn nary(self) -> Option<(Nary, Span)> {
        match self {
            Self::Add(s) => Some((Nary::Add, s)),
            Self::Bits(op, s) => Some((Nary::Bits(op), s)),
            Self::Float(op, s) => Some((Nary::Float(op), s)),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Access {
    pub addr: T,
    pub size: u64,
    pub write: bool,
    pub guard: Option<T>,
    pub line: usize,
}

#[derive(Default)]
pub struct Terms {
    nodes: Vec<Node>,
    widths: Vec<u8>,
    bounds: Vec<u64>,
    kids: Vec<T>,
    scratch: Vec<T>,
    table: HashTable<T>,
    hasher: DefaultHashBuilder,
    vars: u32,
    pub(crate) small: Vec<Option<T>>,
    pub(crate) heap: Heap,
    pub(crate) raw: bool,
    pub(crate) accesses: Vec<Access>,
}

fn index(i: u32) -> usize {
    usize::try_from(i).unwrap_or(usize::MAX)
}

pub const fn mask(w: u8) -> u64 {
    if w >= 64 { u64::MAX } else { (1u64 << w) - 1 }
}

fn digest(hasher: &DefaultHashBuilder, w: u8, nary: Option<(Nary, &[T])>, node: Node) -> u64 {
    let mut h = hasher.build_hasher();
    w.hash(&mut h);
    match nary {
        Some((kind, parts)) => {
            kind.hash(&mut h);
            parts.hash(&mut h);
        }
        None => node.hash(&mut h),
    }
    h.finish()
}

fn stored(kids: &[T], node: Node) -> Option<(Nary, &[T])> {
    node.nary().map(|(kind, s)| (kind, &kids[s.range()]))
}

impl Terms {
    pub fn literal() -> Self {
        Self { raw: true, ..Self::default() }
    }

    pub fn node(&self, t: T) -> Node {
        self.nodes[t.at()]
    }

    pub fn width(&self, t: T) -> u8 {
        self.widths[t.at()]
    }

    pub fn bound(&self, t: T) -> u64 {
        self.bounds[t.at()]
    }

    pub fn kids(&self, s: Span) -> &[T] {
        &self.kids[s.range()]
    }

    pub fn kid(&self, s: Span, i: usize) -> T {
        self.kids[s.range()][i]
    }

    pub fn children(&self, t: T) -> impl Iterator<Item = T> + '_ {
        let node = self.node(t);
        let (fixed, n) = node.fixed();
        let parts = node.nary().map_or(&[][..], |(_, s)| self.kids(s));
        fixed.into_iter().take(n).chain(parts.iter().copied())
    }

    pub(crate) fn term(&self, id: u64) -> Option<T> {
        u32::try_from(id).ok().filter(|&i| index(i) < self.nodes.len()).map(T)
    }

    pub fn var_id(&self, t: T) -> Option<u32> {
        match self.node(t) {
            Node::Var(id) => Some(id),
            _ => None,
        }
    }

    pub fn konst(&self, t: T) -> Option<u64> {
        match self.node(t) {
            Node::Const(v) => Some(v),
            _ => None,
        }
    }

    pub fn len(&self) -> usize {
        self.nodes.len()
    }

    pub fn mark(&self) -> usize {
        self.scratch.len()
    }

    pub fn push_kid(&mut self, x: T) {
        self.scratch.push(x);
    }

    pub fn tail(&mut self, mark: usize) -> &mut [T] {
        &mut self.scratch[mark..]
    }

    pub fn tail_len(&self, mark: usize) -> usize {
        self.scratch.len() - mark
    }

    pub fn swap_remove_kid(&mut self, mark: usize, i: usize) {
        self.scratch.swap_remove(mark + i);
    }

    pub fn take_single(&mut self, mark: usize) -> T {
        let x = self.scratch[mark];
        self.scratch.truncate(mark);
        x
    }

    pub fn finish(&mut self, kind: Nary, mark: usize, w: u8) -> T {
        let parts = &self.scratch[mark..];
        let h = digest(&self.hasher, w, Some((kind, parts)), Node::Const(0));
        let (nodes, widths, kids) = (&self.nodes, &self.widths, &self.kids);
        let found = self
            .table
            .find(h, |&c| {
                widths[c.at()] == w && stored(kids, nodes[c.at()]).is_some_and(|(k, p)| k == kind && p == parts)
            })
            .copied();
        if let Some(t) = found {
            self.scratch.truncate(mark);
            return t;
        }
        let span = Span {
            start: u32::try_from(self.kids.len()).unwrap_or(u32::MAX),
            len: u32::try_from(parts.len()).unwrap_or(0),
        };
        self.kids.extend_from_slice(&self.scratch[mark..]);
        self.scratch.truncate(mark);
        let node = match kind {
            Nary::Add => Node::Add(span),
            Nary::Bits(op) => Node::Bits(op, span),
            Nary::Float(op) => Node::Float(op, span),
        };
        self.insert(node, w, h)
    }

    fn push(&mut self, node: Node, w: u8) -> T {
        debug_assert!(w <= 64, "terms are at most 64 bits wide");
        let t = T(u32::try_from(self.nodes.len()).unwrap_or(u32::MAX));
        let bound = self.compute_bound(node, w);
        self.nodes.push(node);
        self.widths.push(w);
        self.bounds.push(bound);
        t
    }

    fn insert(&mut self, node: Node, w: u8, h: u64) -> T {
        let t = self.push(node, w);
        let (nodes, widths, kids, hasher) = (&self.nodes, &self.widths, &self.kids, &self.hasher);
        self.table.insert_unique(h, t, |&c| digest(hasher, widths[c.at()], stored(kids, nodes[c.at()]), nodes[c.at()]));
        t
    }

    pub fn intern(&mut self, node: Node, w: u8) -> T {
        debug_assert!(node.nary().is_none(), "n-ary nodes are built with finish");
        let h = digest(&self.hasher, w, None, node);
        let (nodes, widths) = (&self.nodes, &self.widths);
        let found = self.table.find(h, |&c| widths[c.at()] == w && nodes[c.at()] == node).copied();
        found.unwrap_or_else(|| self.insert(node, w, h))
    }

    pub fn var(&mut self, w: u8) -> T {
        self.vars += 1;
        self.push(Node::Var(self.vars), w)
    }
}
