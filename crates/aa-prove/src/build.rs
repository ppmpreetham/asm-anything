use super::eval::{compare, sext, shift};
use super::float::{Fop, quiet_nan};
use super::term::{Cmp, Nary, Node, Shift, T, Terms, mask};

impl Terms {
    pub fn shift(&mut self, op: Shift, a: T, s: T) -> T {
        let w = self.width(a);
        if self.raw {
            return self.folded(Node::Shift(op, a, s), w);
        }
        match (self.konst(a), self.konst(s)) {
            (Some(x), Some(y)) => self.c(shift(op, x, y, w), w),
            (_, Some(0)) => a,
            (_, Some(n)) if n >= u64::from(w) && op != Shift::Ashr => self.c(0, w),
            (_, Some(n)) if op == Shift::Lshr => {
                let hi = self.extract(a, u8::try_from(n).unwrap_or(0), w - u8::try_from(n).unwrap_or(0));
                self.zext(hi, w)
            }
            _ => self.intern(Node::Shift(op, a, s), w),
        }
    }

    pub fn shl_c(&mut self, a: T, n: u32) -> T {
        let s = self.c(u64::from(n), self.width(a));
        self.shift(Shift::Shl, a, s)
    }

    pub fn lshr_c(&mut self, a: T, n: u32) -> T {
        let s = self.c(u64::from(n), self.width(a));
        self.shift(Shift::Lshr, a, s)
    }

    pub fn extract(&mut self, a: T, lo: u8, w: u8) -> T {
        let aw = self.width(a);
        if lo == 0 && w == aw {
            return a;
        }
        if self.raw {
            return self.folded(Node::Extract(a, lo), w);
        }
        if let Some(v) = self.konst(a) {
            return self.c(v >> lo, w);
        }
        if w == 1
            && let Node::Not(inner) = self.node(a)
            && let Node::Shift(Shift::Shl, ones, s) = self.node(inner)
            && self.konst(ones) == Some(mask(aw))
        {
            let bit = self.c(u64::from(lo), self.width(s));
            return self.cmp(Cmp::Ult, bit, s);
        }
        if let Some(t) = self.lift(a, w, |v| v >> lo) {
            return t;
        }
        match self.node(a) {
            Node::Extract(x, lo2) => self.extract(x, lo + lo2, w),
            Node::Concat(h, l) => {
                let lw = self.width(l);
                if lo + w <= lw {
                    self.extract(l, lo, w)
                } else if lo >= lw {
                    self.extract(h, lo - lw, w)
                } else {
                    self.intern(Node::Extract(a, lo), w)
                }
            }
            Node::Zext(x) | Node::Sext(x) if lo + w <= self.width(x) => self.extract(x, lo, w),
            Node::Zext(x) if lo == 0 => self.zext(x, w),
            Node::Zext(x) if lo >= self.width(x) => self.c(0, w),
            Node::Bits(op, s) => (1..s.len()).fold(self.extract(self.kid(s, 0), lo, w), |acc, i| {
                let part = self.extract(self.kid(s, i), lo, w);
                self.bits(op, acc, part)
            }),
            Node::Ite(c, x, y) => {
                let (x, y) = (self.extract(x, lo, w), self.extract(y, lo, w));
                self.ite(c, x, y)
            }
            _ => self.intern(Node::Extract(a, lo), w),
        }
    }

    pub fn concat(&mut self, h: T, l: T) -> T {
        let (hw, lw) = (self.width(h), self.width(l));
        if self.raw {
            return self.folded(Node::Concat(h, l), hw + lw);
        }
        if let (Some(x), Some(y)) = (self.konst(h), self.konst(l)) {
            return self.c((x << lw) | y, hw + lw);
        }
        if self.konst(h) == Some(0) {
            return self.zext(l, hw + lw);
        }
        if let (Some((c, a, b)), Some((d, x, y))) = (self.ite_consts(h), self.ite_consts(l))
            && c == d
        {
            let (yes, no) = (self.c((a << lw) | x, hw + lw), self.c((b << lw) | y, hw + lw));
            return self.ite(c, yes, no);
        }
        if let (Node::Extract(x, hl), Node::Extract(y, ll)) = (self.node(h), self.node(l))
            && x == y
            && hl == ll + lw
        {
            return self.extract(x, ll, hw + lw);
        }
        if let (Node::Extract(x, hl), Node::Concat(lh, ll)) = (self.node(h), self.node(l))
            && let Node::Extract(y, yl) = self.node(lh)
            && x == y
            && hl == yl + self.width(lh)
        {
            let merged = self.extract(x, yl, hw + self.width(lh));
            return self.concat(merged, ll);
        }
        self.intern(Node::Concat(h, l), hw + lw)
    }

    pub fn zext(&mut self, a: T, w: u8) -> T {
        let aw = self.width(a);
        if w == aw {
            return a;
        }
        if w < aw {
            return self.extract(a, 0, w);
        }
        if self.raw {
            return self.folded(Node::Zext(a), w);
        }
        if let Some(v) = self.konst(a) {
            return self.c(v, w);
        }
        if aw == 1 {
            let (one, zero) = (self.c(1, w), self.c(0, w));
            return self.ite(a, one, zero);
        }
        if let Some(t) = self.lift(a, w, |v| v) {
            return t;
        }
        match self.node(a) {
            Node::Zext(x) => self.zext(x, w),
            Node::Add(s)
                if self
                    .kids(s)
                    .iter()
                    .try_fold(0u64, |v, &x| v.checked_add(self.bound(x)))
                    .is_some_and(|v| v <= mask(aw)) =>
            {
                let mark = self.mark();
                let mut k = 0u64;
                for i in 0..s.len() {
                    let wide = self.zext(self.kid(s, i), w);
                    match self.konst(wide) {
                        Some(v) => k = k.wrapping_add(v),
                        None => self.push_kid(wide),
                    }
                }
                self.close_sum(mark, k & mask(w), w)
            }
            _ => self.intern(Node::Zext(a), w),
        }
    }

    pub fn sext(&mut self, a: T, w: u8) -> T {
        let aw = self.width(a);
        if w <= aw {
            return self.extract(a, 0, w);
        }
        if self.raw {
            return self.folded(Node::Sext(a), w);
        }
        if let Some(v) = self.konst(a) {
            return self.c(sext(v, aw), w);
        }
        if let Some(t) = self.lift(a, w, |v| sext(v, aw)) {
            return t;
        }
        self.intern(Node::Sext(a), w)
    }

    pub fn ite(&mut self, c: T, a: T, b: T) -> T {
        let w = self.width(a);
        if self.raw {
            return self.folded(Node::Ite(c, a, b), w);
        }
        match self.konst(c) {
            Some(1) => return a,
            Some(_) => return b,
            None => {}
        }
        if a == b {
            return a;
        }
        if w == 1 && self.konst(a) == Some(1) && self.konst(b) == Some(0) {
            return c;
        }
        if let Node::Not(inner) = self.node(c) {
            return self.ite(inner, b, a);
        }
        if let Some(k) = self.offset_of(a, b) {
            let (kt, zero) = (self.c(k, w), self.c(0, w));
            let step = self.ite(c, kt, zero);
            return self.add(b, step);
        }
        if let Some(k) = self.offset_of(b, a) {
            let (kt, zero) = (self.c(k, w), self.c(0, w));
            let step = self.ite(c, zero, kt);
            return self.add(a, step);
        }
        self.intern(Node::Ite(c, a, b), w)
    }

    fn offset_of(&self, sum: T, base: T) -> Option<u64> {
        match self.node(sum) {
            Node::Add(s) if s.len() == 2 && self.kids(s).contains(&base) => {
                self.kids(s).iter().find_map(|&x| self.konst(x))
            }
            _ => {
                let ((c1, a1, b1), (c2, a2, b2)) = (self.ite_consts(sum)?, self.ite_consts(base)?);
                let d = a1.wrapping_sub(a2) & mask(self.width(sum));
                (c1 == c2 && d == b1.wrapping_sub(b2) & mask(self.width(sum)) && d != 0).then_some(d)
            }
        }
    }

    pub fn cmp(&mut self, op: Cmp, a: T, b: T) -> T {
        let w = self.width(a);
        if self.raw {
            return self.folded(Node::Cmp(op, a, b), 1);
        }
        if let (Some(x), Some(y)) = (self.konst(a), self.konst(b)) {
            return self.c(u64::from(compare(op, x, y, w)), 1);
        }
        if a == b {
            return self.c(u64::from(op == Cmp::Eq), 1);
        }
        if op == Cmp::Eq {
            for (x, y) in [(a, b), (b, a)] {
                if let (Some((c, p, q)), Some(k)) = (self.ite_consts(x), self.konst(y)) {
                    return match (p == k, q == k) {
                        (true, true) => self.c(1, 1),
                        (true, false) => c,
                        (false, true) => self.not(c),
                        (false, false) => self.c(0, 1),
                    };
                }
            }
            if let (Node::Zext(x), Node::Zext(y)) = (self.node(a), self.node(b))
                && self.width(x) == self.width(y)
            {
                return self.cmp(op, x, y);
            }
            let (a, b) = if a > b { (b, a) } else { (a, b) };
            return self.intern(Node::Cmp(op, a, b), 1);
        }
        if op == Cmp::Ult && self.konst(b) == Some(0) {
            return self.c(0, 1);
        }
        self.intern(Node::Cmp(op, a, b), 1)
    }

    pub fn msb(&mut self, a: T) -> T {
        let w = self.width(a);
        self.extract(a, w - 1, 1)
    }

    pub fn float(&mut self, op: Fop, args: &[T]) -> T {
        let w = op.result_width(self.width(args[0]));
        let mark = self.mark();
        args.iter().for_each(|&x| self.push_kid(x));
        if op.commutes() {
            self.tail(mark)[..2].sort_unstable();
        }
        let t = self.finish(Nary::Float(op), mark, w);
        self.settle(t)
    }

    pub fn canonical_nan(&mut self, x: T) -> T {
        let w = self.width(x);
        let unordered = self.float(Fop::Unord, &[x, x]);
        let nan = self.c(quiet_nan(w), w);
        self.ite(unordered, nan, x)
    }
}
