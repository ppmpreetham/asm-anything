use super::term::{Bit, Cmp, Node, Shift, T, Terms, mask};

impl Terms {
    pub(crate) fn settle(&mut self, t: T) -> T {
        let node = self.node(t);
        let w = self.width(t);
        match node {
            Node::Ite(c, a, b) if self.konst(c).is_some() => {
                if self.konst(c).is_some_and(|k| k & 1 == 1) {
                    a
                } else {
                    b
                }
            }
            Node::Bits(Bit::Xor, s) if s.len() == 2 && self.kid(s, 0) == self.kid(s, 1) => self.c(0, w),
            Node::Cmp(op, a, b) if a == b => self.c(u64::from(op == Cmp::Eq), 1),
            Node::Var(_) | Node::Ite(..) => t,
            _ if self.children(t).all(|x| self.konst(x).is_some()) => self.c(self.eval_closed(t), w),
            _ => t,
        }
    }

    pub(crate) fn folded(&mut self, node: Node, w: u8) -> T {
        let t = self.intern(node, w);
        self.settle(t)
    }

    pub(crate) fn compute_bound(&self, node: Node, w: u8) -> u64 {
        let full = mask(w);
        match node {
            Node::Const(v) => v,
            Node::Add(s) => self
                .kids(s)
                .iter()
                .try_fold(0u64, |acc, &x| acc.checked_add(self.bound(x)))
                .filter(|&v| v <= full)
                .unwrap_or(full),
            Node::Zext(x) => self.bound(x),
            Node::Ite(_, a, b) => self.bound(a).max(self.bound(b)),
            Node::Cmp(..) => 1,
            Node::Bits(Bit::And, s) => self.kids(s).iter().map(|&x| self.bound(x)).min().unwrap_or(full),
            Node::Shift(Shift::Lshr, x, s) => self.konst(s).map_or(full, |s| self.bound(x) >> s.min(63)),
            Node::Extract(x, 0) if self.bound(x) <= full => self.bound(x),
            _ => full,
        }
    }
}
