use super::term::{T, Terms};

const FAN: usize = 16;
const BITS: u32 = 4;
const TOP_SHIFT: u32 = 28;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Mem(u32);

#[derive(Debug, Default)]
pub struct Heap {
    nodes: Vec<[u32; FAN]>,
}

fn slot(key: u64, shift: u32) -> usize {
    usize::try_from((key >> shift) & 0xf).unwrap_or(0)
}

fn cell(v: u32) -> Option<T> {
    v.checked_sub(1).map(T::from_id)
}

impl Heap {
    fn node(&self, at: u32) -> [u32; FAN] {
        at.checked_sub(1).and_then(|i| self.nodes.get(usize::try_from(i).ok()?)).copied().unwrap_or([0; FAN])
    }

    fn push(&mut self, node: [u32; FAN]) -> u32 {
        self.nodes.push(node);
        u32::try_from(self.nodes.len()).unwrap_or(u32::MAX)
    }

    pub fn get(&self, mem: Mem, key: u32) -> Option<T> {
        let key = u64::from(key);
        let leaf = (1..=TOP_SHIFT / BITS)
            .rev()
            .try_fold(mem.0, |at, level| Some(self.node(at)[slot(key, level * BITS)]).filter(|&n| n != 0))?;
        cell(self.node(leaf)[slot(key, 0)])
    }

    fn put(&mut self, at: u32, shift: u32, key: u64, vals: &[T]) -> u32 {
        let mut node = self.node(at);
        if shift == 0 {
            vals.iter().enumerate().for_each(|(i, v)| node[slot(key, 0) + i] = v.id() + 1);
            return self.push(node);
        }
        let (mut key, mut rest) = (key, vals);
        while !rest.is_empty() {
            let room = (((key >> shift) + 1) << shift) - key;
            let len = usize::try_from(room).map_or(rest.len(), |r| r.min(rest.len()));
            let s = slot(key, shift);
            node[s] = self.put(node[s], shift - BITS, key, &rest[..len]);
            key += u64::try_from(len).unwrap_or(0);
            rest = &rest[len..];
        }
        self.push(node)
    }

    pub fn store(&mut self, mem: Mem, key: u32, vals: &[T]) -> Mem {
        Mem(self.put(mem.0, TOP_SHIFT, u64::from(key), vals))
    }

    fn walk(
        &mut self,
        terms: &mut Terms,
        a: u32,
        b: u32,
        shift: u32,
        merge: impl Fn(&mut Terms, T, T) -> T + Copy,
    ) -> Option<u32> {
        if a == b {
            return Some(a);
        }
        let (x, y) = (self.node(a), self.node(b));
        let mut out = [0u32; FAN];
        for (o, (&p, &q)) in out.iter_mut().zip(x.iter().zip(&y)) {
            *o = match (p, q) {
                (p, q) if p == q => p,
                (0, _) | (_, 0) => return None,
                (p, q) if shift == 0 => merge(terms, T::from_id(p - 1), T::from_id(q - 1)).id() + 1,
                (p, q) => self.walk(terms, p, q, shift - BITS, merge)?,
            };
        }
        Some(self.push(out))
    }
}

impl Terms {
    pub fn load_cell(&self, mem: Mem, key: u32) -> Option<T> {
        self.heap.get(mem, key)
    }

    pub fn store_cells(&mut self, mem: Mem, key: u32, vals: &[T]) -> Mem {
        self.heap.store(mem, key, vals)
    }

    pub fn join_mem(&mut self, a: Mem, b: Mem, merge: impl Fn(&mut Self, T, T) -> T + Copy) -> Option<Mem> {
        let mut heap = std::mem::take(&mut self.heap);
        let joined = heap.walk(self, a.0, b.0, TOP_SHIFT, merge).map(Mem);
        self.heap = heap;
        joined
    }
}
