use std::collections::HashMap;

use super::term::{Cmp, Nary, Node, Span, T, Terms, mask};

const COPIES: u64 = 64;

#[derive(Debug, Default)]
pub struct Memo {
    nested: HashMap<T, T>,
    flat: HashMap<T, T>,
    weight: HashMap<T, u64>,
    order: Vec<T>,
    leaves: Vec<T>,
    stack: Vec<(T, bool)>,
    walk: Vec<(T, bool)>,
}

impl Memo {
    pub fn clear(&mut self) {
        self.nested.clear();
        self.flat.clear();
    }

    fn nested(&self, x: T) -> T {
        self.nested.get(&x).copied().unwrap_or(x)
    }
}

fn sums(t: &Terms, memo: &mut Memo, root: T) {
    memo.order.clear();
    memo.weight.clear();
    memo.stack.clear();
    memo.stack.push((root, false));
    while let Some((x, done)) = memo.stack.pop() {
        if done {
            memo.order.push(x);
            continue;
        }
        if memo.weight.contains_key(&x) {
            continue;
        }
        memo.weight.insert(x, 0);
        memo.stack.push((x, true));
        let added = t.children(x).filter(|&c| matches!(t.node(c), Node::Add(_)) && !memo.weight.contains_key(&c));
        memo.stack.extend(added.map(|c| (c, false)));
    }
}

fn flat(t: &mut Terms, memo: &mut Memo, sum: T) -> T {
    if !matches!(t.node(sum), Node::Add(_)) {
        return sum;
    }
    if let Some(&f) = memo.flat.get(&sum) {
        return f;
    }
    let w = t.width(sum);
    sums(t, memo, sum);
    memo.weight.insert(sum, 1);
    memo.leaves.clear();
    let mut k = 0u64;
    for &x in memo.order.iter().rev() {
        let c = memo.weight.get(&x).copied().unwrap_or(0);
        for y in t.children(x) {
            match t.node(y) {
                Node::Const(v) => k = k.wrapping_add(c.wrapping_mul(v)),
                node => {
                    if !matches!(node, Node::Add(_)) && !memo.weight.contains_key(&y) {
                        memo.leaves.push(y);
                    }
                    let slot = memo.weight.entry(y).or_insert(0);
                    *slot = slot.wrapping_add(c);
                }
            }
        }
    }
    let mark = t.mark();
    for &y in &memo.leaves {
        match memo.weight.get(&y).copied().unwrap_or(0) & mask(w) {
            n if n <= COPIES => (0..n).for_each(|_| t.push_kid(y)),
            n => {
                let times = t.c(n, w);
                let product = t.mul(y, times);
                t.push_kid(product);
            }
        }
    }
    let f = t.close_sum(mark, k & mask(w), w);
    memo.flat.insert(sum, f);
    f
}

fn get(t: &mut Terms, memo: &mut Memo, x: T) -> T {
    let y = memo.nested(x);
    flat(t, memo, y)
}

fn nary(t: &mut Terms, memo: &mut Memo, kind: Nary, s: Span, w: u8) -> T {
    let mark = t.mark();
    for i in 0..s.len() {
        let k = t.kid(s, i);
        let y = if kind == Nary::Add { memo.nested(k) } else { get(t, memo, k) };
        t.push_kid(y);
    }
    match kind {
        Nary::Float(op) if !op.commutes() => {}
        Nary::Float(_) => t.tail(mark)[..2].sort_unstable(),
        _ => t.tail(mark).sort_unstable(),
    }
    t.finish(kind, mark, w)
}

fn low_sum(t: &mut Terms, memo: &mut Memo, inner: T, w: u8) -> T {
    let Node::Add(s) = t.node(inner) else {
        return t.intern(Node::Extract(inner, 0), w);
    };
    let mark = t.mark();
    let mut k = 0u64;
    for i in 0..s.len() {
        let part = t.extract(t.kid(s, i), 0, w);
        match t.konst(part) {
            Some(v) => k = k.wrapping_add(v),
            None => t.push_kid(part),
        }
    }
    let sum = t.close_sum(mark, k & mask(w), w);
    flat(t, memo, sum)
}

fn rebuild(t: &mut Terms, x: T, memo: &mut Memo) -> T {
    let w = t.width(x);
    let mut m = |t: &mut Terms, y: T| get(t, memo, y);
    let node = match t.node(x) {
        Node::Add(s) => return nary(t, memo, Nary::Add, s, w),
        Node::Bits(op, s) => return nary(t, memo, Nary::Bits(op), s, w),
        Node::Float(op, s) => return nary(t, memo, Nary::Float(op), s, w),
        Node::Cmp(op, a, b) => {
            let (a, b) = (m(t, a), m(t, b));
            match op {
                Cmp::Eq if a == b => return t.c(1, 1),
                Cmp::Eq => Node::Cmp(op, a.min(b), a.max(b)),
                _ => Node::Cmp(op, a, b),
            }
        }
        Node::Mul(a, b) => {
            let (a, b) = (m(t, a), m(t, b));
            Node::Mul(a.min(b), a.max(b))
        }
        Node::Shift(op, a, b) => Node::Shift(op, m(t, a), m(t, b)),
        Node::Concat(a, b) => Node::Concat(m(t, a), m(t, b)),
        Node::Not(a) => Node::Not(m(t, a)),
        Node::Extract(a, 0) => {
            let inner = m(t, a);
            return low_sum(t, memo, inner, w);
        }
        Node::Extract(a, lo) => Node::Extract(m(t, a), lo),
        Node::Zext(a) => Node::Zext(m(t, a)),
        Node::Sext(a) => Node::Sext(m(t, a)),
        Node::Ite(c, a, b) => Node::Ite(m(t, c), m(t, a), m(t, b)),
        Node::Const(_) | Node::Var(_) => return x,
    };
    t.intern(node, w)
}

pub fn canon(t: &mut Terms, root: T, memo: &mut Memo) -> T {
    memo.walk.clear();
    memo.walk.push((root, false));
    while let Some((x, expanded)) = memo.walk.pop() {
        if memo.nested.contains_key(&x) {
            continue;
        }
        if expanded {
            let c = rebuild(t, x, memo);
            memo.nested.insert(x, c);
        } else {
            memo.walk.push((x, true));
            let fresh = t.children(x).filter(|c| !memo.nested.contains_key(c));
            memo.walk.extend(fresh.map(|c| (c, false)));
        }
    }
    get(t, memo, root)
}
