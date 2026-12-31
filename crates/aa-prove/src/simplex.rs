use super::lin::Lin;
use super::term::T;

const PIVOTS: usize = 4000;
const LIMIT: usize = 4096;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Q(i128, i128);

const fn gcd(mut a: i128, mut b: i128) -> i128 {
    while b != 0 {
        (a, b) = (b, a % b);
    }
    a.abs()
}

impl Q {
    const ZERO: Self = Self(0, 1);

    fn new(n: i128, d: i128) -> Option<Self> {
        if d == 0 {
            return None;
        }
        let g = gcd(n, d).max(1);
        let s = if d < 0 { -1 } else { 1 };
        Some(Self(n / g * s, d / g * s))
    }

    fn int(n: i128) -> Self {
        Self(n, 1)
    }

    fn add(self, o: Self) -> Option<Self> {
        let n = self.0.checked_mul(o.1)?.checked_add(o.0.checked_mul(self.1)?)?;
        Self::new(n, self.1.checked_mul(o.1)?)
    }

    fn mul(self, o: Self) -> Option<Self> {
        let (g1, g2) = (gcd(self.0, o.1).max(1), gcd(o.0, self.1).max(1));
        Self::new((self.0 / g1).checked_mul(o.0 / g2)?, (self.1 / g2).checked_mul(o.1 / g1)?)
    }

    fn neg(self) -> Self {
        Self(-self.0, self.1)
    }

    fn inv(self) -> Option<Self> {
        Self::new(self.1, self.0)
    }

    fn sub(self, o: Self) -> Option<Self> {
        self.add(o.neg())
    }

    fn lt(self, o: Self) -> Option<bool> {
        Some(self.0.checked_mul(o.1)? < o.0.checked_mul(self.1)?)
    }

    const fn sign(self) -> i128 {
        self.0.signum()
    }
}

struct Tableau {
    cells: Vec<Q>,
    width: usize,
    basic: Vec<usize>,
    nonbasic: Vec<usize>,
    value: Vec<Q>,
    lower: Vec<Option<Q>>,
}

impl Tableau {
    fn at(&self, r: usize, c: usize) -> Q {
        self.cells[r * self.width + c]
    }

    fn pivot(&mut self, r: usize, c: usize, target: Q) -> Option<()> {
        let a = self.at(r, c);
        let (b, nb) = (self.basic[r], self.nonbasic[c]);
        let theta = target.sub(self.value[b])?.mul(a.inv()?)?;
        self.value[nb] = self.value[nb].add(theta)?;
        self.value[b] = target;
        for i in (0..self.basic.len()).filter(|&i| i != r) {
            let v = self.value[self.basic[i]].add(self.at(i, c).mul(theta)?)?;
            self.value[self.basic[i]] = v;
        }
        let inv = a.inv()?;
        for k in 0..self.width {
            let cell = if k == c { inv } else { self.at(r, k).mul(inv)?.neg() };
            self.cells[r * self.width + k] = cell;
        }
        for i in (0..self.basic.len()).filter(|&i| i != r) {
            let f = self.at(i, c);
            if f == Q::ZERO {
                continue;
            }
            for k in 0..self.width {
                let row = self.at(r, k);
                let cell = if k == c { f.mul(row)? } else { self.at(i, k).add(f.mul(row)?)? };
                self.cells[i * self.width + k] = cell;
            }
        }
        (self.basic[r], self.nonbasic[c]) = (nb, b);
        Some(())
    }

    fn feasible(&mut self) -> Option<bool> {
        for _ in 0..PIVOTS {
            let violated = (0..self.basic.len())
                .filter_map(|r| {
                    let v = self.basic[r];
                    let low = self.lower[v]?;
                    self.value[v].lt(low).map(|below| below.then_some((v, r, low)))?
                })
                .min_by_key(|&(v, ..)| v);
            let Some((_, r, low)) = violated else {
                return Some(true);
            };
            let free = |c: usize| {
                let x = self.nonbasic[c];
                let a = self.at(r, c).sign();
                a > 0 || (a < 0 && self.lower[x].is_none())
            };
            let Some(c) = (0..self.width).filter(|&c| free(c)).min_by_key(|&c| self.nonbasic[c]) else {
                return Some(false);
            };
            self.pivot(r, c, low)?;
        }
        None
    }
}

pub fn refuted(rows: &[Lin]) -> bool {
    if rows.iter().any(|r| r.is_const() && r.k < 0) {
        return true;
    }
    let mut vars: Vec<T> = Vec::new();
    for v in rows.iter().flat_map(Lin::vars) {
        if !vars.contains(&v) {
            vars.push(v);
        }
    }
    let live: Vec<&Lin> = rows.iter().filter(|r| !r.is_const()).collect();
    let (n, m) = (vars.len(), live.len());
    if n == 0 || m * n > LIMIT * 16 {
        return false;
    }
    let mut cells = vec![Q::ZERO; m * n];
    for (r, row) in live.iter().enumerate() {
        for &(x, k) in row.terms() {
            if let Some(c) = vars.iter().position(|&v| v == x) {
                cells[r * n + c] = Q::int(k);
            }
        }
    }
    let mut lower = vec![None; n + m];
    for (r, row) in live.iter().enumerate() {
        lower[n + r] = Some(Q::int(-row.k));
    }
    let mut tab = Tableau {
        cells,
        width: n,
        basic: (n..n + m).collect(),
        nonbasic: (0..n).collect(),
        value: vec![Q::ZERO; n + m],
        lower,
    };
    tab.feasible() == Some(false)
}
