use super::term::{Node, T, Terms, mask};

impl Terms {
    pub fn c(&mut self, v: u64, w: u8) -> T {
        let v = v & mask(w);
        let kind = match v {
            0 | 1 => Some(v),
            _ if v == mask(w) => Some(2),
            _ => None,
        };
        let Some(slot) = kind.and_then(|k| usize::try_from(u64::from(w) * 3 + k).ok()) else {
            return self.intern(Node::Const(v), w);
        };
        if let Some(&Some(known)) = self.small.get(slot) {
            return known;
        }
        let made = self.intern(Node::Const(v), w);
        if self.small.len() <= slot {
            self.small.resize(slot + 1, None);
        }
        self.small[slot] = Some(made);
        made
    }
}
