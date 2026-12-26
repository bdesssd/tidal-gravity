use crate::mp::F;
pub const CATALOG: &str = include_str!("../orbits.txt");
pub struct Engine {
    pub id: usize,
    pub bits: i32,
    pub moving: bool,
    pub turns: usize,
    pub steps: usize,
    pub t: F,
    pub period: F,
    pub unit: F,
    pub state: Vec<F>,
    initial: Vec<F>,
    work: Vec<F>,
    pub order: usize,
}
fn array(p: i32, n: usize) -> Vec<F> {
    (0..n).map(|_| F::new(p)).collect()
}
impl Engine {
    pub fn new(id: usize, bits: i32, moving: bool) -> Self {
        assert!(
            (1..=50).contains(&id) && (matches!(bits, 256 | 512) || (cfg!(test) && bits == 640))
        );
        let line: Vec<_> = CATALOG
            .lines()
            .nth(id - 1)
            .unwrap()
            .split_whitespace()
            .collect();
        let state = array(bits, 12);
        let period = F::new(bits);
        let unit = F::new(bits);
        assert!(
            state[0].read(line[2], 10) && state[1].read(line[3], 10) && period.read(line[4], 10)
        );
        state[2].int(-1);
        state[2].shift(&state[2], -1);
        state[4].int(1);
        state[4].shift(&state[4], -1);
        // Native source coordinates; a physical length unit is 600 display units.
        // Time unit sqrt(600^3/(5*155000)); B drifts 1/4 source unit per period.
        unit.int(216000000);
        unit.over(&unit, 775000);
        unit.sqrt(&unit);
        if moving {
            for i in [6, 8, 10] {
                state[i].int(1);
                state[i].shift(&state[i], -2);
                state[i].div(&state[i], &period);
            }
        }
        let order = match bits {
            256 => 72,
            512 => 128,
            _ => 160,
        };
        Self {
            id,
            bits,
            moving,
            turns: 0,
            steps: 0,
            t: F::new(bits),
            period,
            unit,
            initial: state.clone(),
            state,
            order,
            work: array(bits, (order + 1) * 18 + 12),
        }
    }
    pub fn step(&mut self) -> Result<bool, ()> {
        self.advance(None)
    }
    fn advance(&mut self, cap: Option<&F>) -> Result<bool, ()> {
        let n = self.order;
        let m = n + 1;
        let (x, w) = self.work.split_at(6 * m);
        let (d, w) = w.split_at(6 * m);
        let (r, w) = w.split_at(3 * m);
        let (u, w) = w.split_at(3 * m);
        let [a, b, c, h, tmp, one, end, _, _, _, _, _] = w else {
            unreachable!()
        };
        one.int(1);
        for i in 0..12 {
            x[i].set(&self.state[i]);
        }
        for k in 0..n - 1 {
            for i in 0..6 {
                d[k * 6 + i].sub(&x[k * 6 + (i + 2) % 6], &x[k * 6 + i]);
                x[(k + 2) * 6 + i].int(0);
            }
            for l in 0..3 {
                let i = 2 * l;
                let other = (i + 2) % 6;
                let q = &r[k * 3 + l];
                q.int(0);
                // Squared distance polynomial. Accumulate symmetric pairs once.
                for j in 0..(k + 1) / 2 {
                    for z in [i, i + 1] {
                        a.mul(&d[j * 6 + z], &d[(k - j) * 6 + z]);
                        q.add(q, a);
                    }
                }
                q.shift(q, 1);
                if k % 2 == 0 {
                    for z in [i, i + 1] {
                        a.mul(&d[k / 2 * 6 + z], &d[k / 2 * 6 + z]);
                        q.add(q, a);
                    }
                }
                let v = &u[k * 3 + l];
                if k == 0 {
                    if !q.good() || q.exp() < -300 {
                        return Err(());
                    }
                    a.sqrt(q);
                    a.mul(a, q);
                    v.div(one, a);
                } else {
                    // u=r^(-3/2), 2 r u' = -3 r' u.
                    v.int(0);
                    for j in 1..=k {
                        a.mul(&r[j * 3 + l], &u[(k - j) * 3 + l]);
                        a.times(a, -((2 * k + j) as i32));
                        v.add(v, a);
                    }
                    a.times(&r[l], (2 * k) as i32);
                    v.div(v, a);
                }
                for z in 0..2 {
                    b.int(0);
                    for j in 0..=k {
                        a.mul(&d[j * 6 + i + z], &u[(k - j) * 3 + l]);
                        b.add(b, a);
                    }
                    let y = &x[(k + 2) * 6 + i + z];
                    let g = &x[(k + 2) * 6 + other + z];
                    y.add(y, b);
                    g.sub(g, b);
                }
            }
            for j in 0..6 {
                let v = &x[(k + 2) * 6 + j];
                v.over(v, (k + 1) * (k + 2));
                if !v.good() {
                    return Err(());
                }
            }
        }
        // For last four terms constrain both position and derivative contributions
        // using binary exponent upper bounds. Dyadic steps, clipped at period boundaries.
        let target = match self.bits {
            256 => 244,
            512 => 496,
            _ => 610,
        };
        let mut pow = -3;
        for k in n - 3..=n {
            for i in 0..6 {
                let e = x[6 * k + i].exp();
                pow = pow.min((-target - 8 - e).div_euclid(k as i32 - 1));
            }
        }
        if pow < -120 {
            return Err(());
        }
        h.shift(one, pow);
        end.times(&self.period, (self.turns + 1) as i32);
        tmp.sub(end, &self.t);
        if let Some(stop) = cap {
            c.sub(stop, &self.t);
            if h.cmp(c) > 0 {
                h.set(c)
            }
        }
        let done = h.cmp(tmp) >= 0;
        if done {
            h.set(tmp)
        }
        if h.cmp(&self.t) == 0 && h.exp() == -4096 {
            return Err(());
        }
        for i in 0..6 {
            a.set(&x[n * 6 + i]);
            b.times(a, n as i32);
            for k in (1..n).rev() {
                let y = &x[k * 6 + i];
                a.mul(a, h);
                a.add(a, y);
                c.times(y, k as i32);
                b.mul(b, h);
                b.add(b, c);
            }
            a.mul(a, h);
            a.add(a, &x[i]);
            if !a.good() || !b.good() {
                return Err(());
            }
            self.state[i].set(a);
            self.state[i + 6].set(b);
        }
        self.steps += 1;
        if done {
            self.t.set(end);
            self.turns += 1;
        } else {
            self.t.add(&self.t, h);
        }
        Ok(done)
    }
    pub fn err(&self) -> [String; 2] {
        let v = array(self.bits, 5);
        let [x, y, max, tmp, drift] = v.as_slice() else {
            unreachable!()
        };
        drift.mul(&self.t, &self.initial[6]);
        std::array::from_fn(|j| {
            max.int(0);
            for i in [0, 2, 4] {
                let i = i + 6 * j;
                x.sub(&self.state[i], &self.initial[i]);
                if j == 0 {
                    x.sub(x, drift);
                }
                y.sub(&self.state[i + 1], &self.initial[i + 1]);
                x.mul(x, x);
                y.mul(y, y);
                tmp.add(x, y);
                if tmp.cmp(max) > 0 {
                    max.set(tmp)
                }
            }
            max.sqrt(max);
            max.times(max, 600);
            if j == 1 {
                max.div(max, &self.unit);
            }
            max.string(10, 6)
        })
    }
    pub fn snapshot(&self) -> String {
        let mut text = format!(
            "TMP1 {} {} {} {} {}\n",
            self.id, self.bits, self.moving as usize, self.turns, self.steps
        );
        for v in std::iter::once(&self.t).chain(&self.state) {
            text.push_str(&v.string(16, 0));
            text.push('\n');
        }
        format!("{text}#{:08x}", crc32fast::hash(text.as_bytes()))
    }
    pub fn load(text: &str) -> Option<Self> {
        let (body, sum) = text.split_once('#')?;
        if sum != format!("{:08x}", crc32fast::hash(body.as_bytes())) {
            return None;
        }
        let mut parts = body.split_whitespace();
        if parts.next()? != "TMP1" {
            return None;
        }
        let id = parts.next()?.parse().ok()?;
        let bits = parts.next()?.parse().ok()?;
        let moving = match parts.next()? {
            "1" => true,
            "0" => false,
            _ => return None,
        };
        if !(1..=50).contains(&id) || !matches!(bits, 256 | 512) {
            return None;
        }
        let mut w = Self::new(id, bits, moving);
        w.turns = parts.next()?.parse().ok()?;
        w.steps = parts.next()?.parse().ok()?;
        if w.turns > 1000000 || w.steps > 10000000000 {
            return None;
        }
        for v in std::iter::once(&w.t).chain(&w.state) {
            let s = parts.next()?;
            if !v.read(s, 16) || v.string(16, 0) != s || v.exp() > 60 {
                return None;
            }
        }
        let lo = F::new(bits);
        lo.times(&w.period, w.turns as i32);
        if lo.cmp(&w.t) > 0 {
            return None;
        }
        lo.times(&w.period, (w.turns + 1) as i32);
        if lo.cmp(&w.t) <= 0 || parts.next().is_some() {
            return None;
        }
        Some(w)
    }
}
#[cfg(test)]
#[test]
#[ignore]
fn convergence() {
    let handles: Vec<_> = [256, 512, 640]
        .into_iter()
        .map(|p| {
            std::thread::spawn(move || {
                let mut w = Engine::new(4, p, false);
                let t = F::new(p);
                let mut out = Vec::new();
                for j in 1..=55 {
                    t.int(j);
                    t.shift(&t, -3);
                    while w.t.cmp(&t) < 0 {
                        w.advance(Some(&t)).unwrap();
                    }
                    assert_eq!(w.t.cmp(&t), 0);
                    out.push(w.state.clone());
                }
                println!("checkpoints bits={p} steps={}", w.steps);
                out
            })
        })
        .collect();
    let data: Vec<_> = handles.into_iter().map(|v| v.join().unwrap()).collect();
    for i in 0..2 {
        let d = F::new(640);
        let zero = F::new(640);
        for e in 0..2 {
            let max = F::new(640);
            for k in 0..55 {
                for j in 6 * e..6 * e + 6 {
                    d.sub(&data[i][k][j], &data[2][k][j]);
                    if d.cmp(&zero) < 0 {
                        d.times(&d, -1)
                    }
                    if d.cmp(&max) > 0 {
                        max.set(&d)
                    }
                }
            }
            println!(
                "bits={} 55 checkpoints vs 640  component={e} max={}",
                [256, 512][i],
                max.string(10, 10)
            );
            assert!(max.exp() < if i == 0 { -175 } else { -400 });
        }
    }
}
