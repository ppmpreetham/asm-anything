use super::eval::bit;
use super::term::{Bit, Cmp, Nary, Node, T, Terms, mask};

impl Terms {
    pub(crate) fn ite_consts(&self, t: T) -> Option<(T, u64, u64)> {
        match self.node(t) {
            Node::Ite(c, a, b) => Some((c, self.konst(a)?, self.konst(b)?)),
            _ => None,
        }
    }

    pub(crate) fn lift(&mut self, t: T, w: u8, f: impl Fn(u64) -> u64) -> Option<T> {
        let (c, a, b) = self.ite_consts(t)?;
        let (a, b) = (self.c(f(a), w), self.c(f(b), w));
        Some(self.ite(c, a, b))
    }

    pub fn add(&mut self, a: T, b: T) -> T {
        self.add_n(&[a, b])
    }

    pub fn add_n(&mut self, xs: &[T]) -> T {
        let w = self.width(xs[0]);
        let mark = self.mark();
        if self.raw {
            if let [x] = xs {
                return *x;
            }
            xs.iter().for_each(|&x| self.push_kid(x));
            let t = self.finish(Nary::Add, mark, w);
            return self.settle(t);
        }
        let mut k = 0u64;
        for &x in xs {
            match self.konst(x) {
                Some(v) => k = k.wrapping_add(v),
                None => self.push_kid(x),
            }
        }
        self.close_sum(mark, k & mask(w), w)
    }

    pub(crate) fn close_sum(&mut self, mark: usize, k: u64, w: u8) -> T {
        self.cancel(mark, w);
        if self.tail_len(mark) == 1 && k != 0 {
            let single = self.take_single(mark);
            match self.lift(single, w, |v| v.wrapping_add(k)) {
                Some(t) => return t,
                None => self.push_kid(single),
            }
        }
        if k != 0 || self.tail_len(mark) == 0 {
            let c = self.c(k, w);
            self.push_kid(c);
        }
        self.tail(mark).sort_unstable();
        if self.tail_len(mark) == 1 { self.take_single(mark) } else { self.finish(Nary::Add, mark, w) }
    }

    fn negated(&self, x: T, w: u8) -> Option<T> {
        match self.node(x) {
            Node::Mul(a, b) if self.konst(b) == Some(mask(w)) => Some(a),
            Node::Mul(a, b) if self.konst(a) == Some(mask(w)) => Some(b),
            _ => None,
        }
    }

    fn cancel(&mut self, mark: usize, w: u8) {
        let mut i = 0;
        while i < self.tail_len(mark) {
            let x = self.tail(mark)[i];
            match self.negated(x, w).and_then(|y| self.tail(mark).iter().position(|&z| z == y)) {
                Some(j) => {
                    self.swap_remove_kid(mark, i.max(j));
                    self.swap_remove_kid(mark, i.min(j));
                    i = 0;
                }
                None => i += 1,
            }
        }
    }

    pub fn neg(&mut self, a: T) -> T {
        let w = self.width(a);
        if let Some(v) = self.konst(a) {
            return self.c(v.wrapping_neg(), w);
        }
        if let Some(t) = self.lift(a, w, u64::wrapping_neg) {
            return t;
        }
        if let Node::Add(s) = self.node(a) {
            let mark = self.mark();
            let mut k = 0u64;
            for i in 0..s.len() {
                let n = self.neg(self.kid(s, i));
                match self.konst(n) {
                    Some(v) => k = k.wrapping_add(v),
                    None => self.push_kid(n),
                }
            }
            return self.close_sum(mark, k & mask(w), w);
        }
        let m = self.c(u64::MAX, w);
        self.mul(a, m)
    }

    pub fn sub(&mut self, a: T, b: T) -> T {
        if a == b {
            return self.c(0, self.width(a));
        }
        let nb = self.neg(b);
        self.add(a, nb)
    }

    pub fn mul(&mut self, a: T, b: T) -> T {
        let w = self.width(a);
        if self.raw {
            return self.folded(Node::Mul(a, b), w);
        }
        let (a, b) = if a > b { (b, a) } else { (a, b) };
        match (self.konst(a), self.konst(b)) {
            (Some(x), Some(y)) => self.c(x.wrapping_mul(y), w),
            (Some(0), _) | (_, Some(0)) => self.c(0, w),
            (Some(1), _) => b,
            (_, Some(1)) => a,
            _ => self.intern(Node::Mul(a, b), w),
        }
    }

    pub fn bits(&mut self, op: Bit, a: T, b: T) -> T {
        let w = self.width(a);
        if self.raw {
            let mark = self.mark();
            self.push_kid(a);
            self.push_kid(b);
            let t = self.finish(Nary::Bits(op), mark, w);
            return self.settle(t);
        }
        let ones = mask(w);
        match (op, self.konst(a), self.konst(b)) {
            (_, Some(x), Some(y)) => return self.c(bit(op, x, y), w),
            (Bit::And, Some(0), _) | (Bit::And, _, Some(0)) => return self.c(0, w),
            (Bit::And, Some(k), _) if k == ones => return b,
            (Bit::And, _, Some(k)) if k == ones => return a,
            (Bit::Or | Bit::Xor, Some(0), _) => return b,
            (Bit::Or | Bit::Xor, _, Some(0)) => return a,
            (Bit::Or, Some(k), _) | (Bit::Or, _, Some(k)) if k == ones => return self.c(ones, w),
            _ => {}
        }
        if a == b {
            return if op == Bit::Xor { self.c(0, w) } else { a };
        }
        for (x, y) in [(a, b), (b, a)] {
            if let Some(k) = self.konst(y)
                && let Some(t) = self.lift(x, w, |v| bit(op, v, k))
            {
                return t;
            }
        }
        let mark = self.mark();
        self.push_kid(a.min(b));
        self.push_kid(a.max(b));
        self.finish(Nary::Bits(op), mark, w)
    }

    pub fn not(&mut self, a: T) -> T {
        let w = self.width(a);
        if self.raw {
            return self.folded(Node::Not(a), w);
        }
        match self.node(a) {
            Node::Const(v) => self.c(!v, w),
            Node::Not(x) => x,
            _ => self.lift(a, w, |v| !v).unwrap_or_else(|| self.intern(Node::Not(a), w)),
        }
    }

    fn offset(&self, a: T) -> Option<(T, u64)> {
        let Node::Add(s) = self.node(a) else {
            return None;
        };
        let (x, y) = (self.kid(s, 0), self.kid(s, 1));
        match (s.len(), self.konst(x), self.konst(y)) {
            (2, Some(k), None) => Some((y, k)),
            (2, None, Some(k)) => Some((x, k)),
            _ => None,
        }
    }

    pub fn eq(&mut self, a: T, b: T) -> T {
        let moved = match (self.offset(a), self.konst(b), self.offset(b), self.konst(a)) {
            (Some((x, k)), Some(c), ..) | (_, _, Some((x, k)), Some(c)) if !self.raw => Some((x, c.wrapping_sub(k))),
            _ => None,
        };
        match moved {
            Some((x, c)) => {
                let c = self.c(c, self.width(x));
                self.cmp(Cmp::Eq, x, c)
            }
            None => self.cmp(Cmp::Eq, a, b),
        }
    }
}
