use std::collections::HashMap;

use arrayvec::ArrayVec;

use super::term::{Bit, Cmp, Node, Shift, T, Terms, mask};

pub const fn bit(op: Bit, a: u64, b: u64) -> u64 {
    match op {
        Bit::And => a & b,
        Bit::Or => a | b,
        Bit::Xor => a ^ b,
    }
}

pub fn shift(op: Shift, a: u64, s: u64, w: u8) -> u64 {
    let s = u32::try_from(s).unwrap_or(u32::MAX);
    match op {
        Shift::Shl => a.checked_shl(s).unwrap_or(0),
        Shift::Lshr => (a & mask(w)).checked_shr(s).unwrap_or(0),
        Shift::Ashr => {
            let v = sext(a & mask(w), w).cast_signed();
            v.checked_shr(s).unwrap_or(if v < 0 { -1 } else { 0 }).cast_unsigned()
        }
    }
}

pub fn sext(v: u64, w: u8) -> u64 {
    if w >= 64 || w == 0 {
        return v;
    }
    let sh = 64 - u32::from(w);
    ((v << sh).cast_signed() >> sh).cast_unsigned()
}

pub fn compare(op: Cmp, a: u64, b: u64, w: u8) -> bool {
    match op {
        Cmp::Eq => a == b,
        Cmp::Ult => a < b,
        Cmp::Slt => sext(a, w).cast_signed() < sext(b, w).cast_signed(),
    }
}

impl Terms {
    pub fn eval_closed(&self, t: T) -> u64 {
        self.step(t, |_| 0, |x| self.konst(x).unwrap_or(0))
    }

    fn step(&self, t: T, var: impl Fn(u32) -> u64, ev: impl Fn(T) -> u64) -> u64 {
        let v = match self.node(t) {
            Node::Const(v) => v,
            Node::Var(id) => var(id),
            Node::Add(s) => self.kids(s).iter().fold(0u64, |a, &x| a.wrapping_add(ev(x))),
            Node::Mul(a, b) => ev(a).wrapping_mul(ev(b)),
            Node::Bits(op, s) => self.kids(s).iter().map(|&x| ev(x)).reduce(|a, b| bit(op, a, b)).unwrap_or(0),
            Node::Not(a) => !ev(a),
            Node::Shift(op, a, s) => shift(op, ev(a), ev(s), self.width(a)),
            Node::Extract(a, lo) => ev(a) >> lo,
            Node::Concat(h, l) => (ev(h) << self.width(l)) | ev(l),
            Node::Zext(a) => ev(a),
            Node::Sext(a) => sext(ev(a), self.width(a)),
            Node::Ite(c, a, b) => {
                if ev(c) & 1 == 1 {
                    ev(a)
                } else {
                    ev(b)
                }
            }
            Node::Cmp(op, a, b) => u64::from(compare(op, ev(a), ev(b), self.width(a))),
            Node::Float(op, s) => {
                let args: ArrayVec<u64, 3> = self.kids(s).iter().map(|&x| ev(x)).collect();
                op.apply(self.kids(s).first().map_or(32, |&x| self.width(x)), &args)
            }
        };
        v & mask(self.width(t))
    }

    pub fn eval(&self, t: T, env: &HashMap<u32, u64>) -> u64 {
        let mut done: HashMap<T, u64> = HashMap::new();
        let mut stack = vec![(t, false)];
        while let Some((x, ready)) = stack.pop() {
            if done.contains_key(&x) {
                continue;
            }
            if ready {
                let v = self.step(x, |id| env.get(&id).copied().unwrap_or(0), |y| done.get(&y).copied().unwrap_or(0));
                done.insert(x, v);
            } else {
                stack.push((x, true));
                stack.extend(self.children(x).filter(|c| !done.contains_key(c)).map(|c| (c, false)));
            }
        }
        done.get(&t).copied().unwrap_or(0)
    }
}
