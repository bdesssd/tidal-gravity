use super::*;
use crate::{Lab, Mode, engine::Engine, mp::F, session::Session};
use std::{
    collections::BTreeSet,
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicUsize, Ordering},
        mpsc::{Receiver, sync_channel},
    },
    time::Instant,
};
pub const CAP: usize = 80;
type P = [F; 2];
type Outcome<T> = Result<T, Fault>;
fn square(a: &P) -> F {
    a[0].sq().plus(&a[1].sq())
}
fn inner(a: &P, b: &P) -> F {
    a[0].by(&b[0]).plus(&a[1].by(&b[1]))
}
fn diff(a: &P, b: &P) -> P {
    std::array::from_fn(|j| b[j].minus(&a[j]))
}
fn display(a: &P) -> V {
    [a[0].screen(), a[1].screen()]
}
fn from_ui(p: i32, v: V) -> P {
    v.map(|x| F::decimal(p, x))
}
fn adjust(a: &P, b: &P, f: &F) -> P {
    std::array::from_fn(|k| a[k].plus(&b[k].by(f)))
}
fn shorter(h: &F, t: &F) {
    if t.sign() > 0 && t.cmp(h) < 0 {
        h.set(t)
    }
}
#[derive(Clone)]
struct Node {
    id: u64,
    p: P,
    v: P,
    m: F,
    u: F,
    r: F,
    spin: F,
}
impl Node {
    fn from(b: &Ball, g: f64, k: i32) -> Self {
        let u = F::decimal(k, b.units);
        let f = F::decimal(k, g);
        let m = if b.exact.is_some() {
            F::decimal(k, b.mass_at(g))
        } else {
            u.by(&f)
        };
        if b.exact.is_some() && g > 0. {
            u.div(&m, &f)
        }
        let r = u.cube_root().scale(11).split(2);
        let v = if let Some((seed, speed)) = b.launch {
            let angle = F::decimal(k, seed);
            angle.shift(&angle, -63);
            angle.mul(&angle, &F::pi(k));
            angle.trig().map(|d| d.by(&F::decimal(k, speed)))
        } else {
            from_ui(k, b.v)
        };
        Self {
            id: b.id,
            p: from_ui(k, b.p),
            v,
            m,
            u,
            r,
            spin: F::decimal(k, b.spin),
        }
    }
    fn resize(&mut self, k: i32) {
        for x in self.p.iter_mut().chain(self.v.iter_mut()).chain([
            &mut self.m,
            &mut self.u,
            &mut self.r,
            &mut self.spin,
        ]) {
            *x = x.cast(k)
        }
    }
    fn mirror(&self, b: &mut Ball, g: f64) {
        b.launch = None;
        b.p = display(&self.p);
        b.v = display(&self.v);
        b.units = self.u.screen();
        b.radius = self.r.screen();
        b.spin = self.spin.screen();
        b.exact = Some((g, self.m.screen()));
        b.carry = [0.; 4];
    }
}
#[derive(Clone)]
struct Orbit {
    id: usize,
    moving: bool,
    turns: usize,
    last: [String; 2],
    period: F,
    origin: Vec<[F; 4]>,
}
#[derive(Clone)]
pub struct High {
    strategy: usize,
    bits: i32,
    body: Vec<Node>,
    serial: u64,
    time: F,
    credit: [F; 4],
    mass: f64,
    rate: f64,
    speed: f64,
    seed: u64,
    area: usize,
    periodic: bool,
    elastic: bool,
    merge: bool,
    passing: BTreeSet<(u64, u64)>,
    orbit: Option<Orbit>,
    base: Option<[F; 6]>,
    pub drift: String,
    steps: u64,
}
fn bits(mode: usize) -> i32 {
    if mode == 3 { 256 } else { 512 }
}
impl High {
    fn from(w: &World) -> Self {
        let k = bits(w.precision);
        let mut s = Self {
            bits: k,
            body: w.balls.iter().map(|b| Node::from(b, w.mass, k)).collect(),
            serial: w.serial,
            time: F::decimal(k, w.ticks)
                .split(120)
                .plus(&F::decimal(k, w.partial)),
            credit: w.credit.map(|x| F::decimal(k, x)),
            strategy: w.strategy,
            mass: w.mass,
            rate: w.rate,
            speed: w.speed,
            seed: w.seed,
            area: w.area,
            periodic: w.periodic,
            elastic: w.elastic,
            merge: w.merge,
            passing: w.passing.clone(),
            orbit: None,
            base: None,
            drift: String::new(),
            steps: 0,
        };
        s.measure();
        s
    }
    fn matches(&self, w: &World) -> bool {
        self.strategy == w.strategy
            && self.bits == bits(w.precision)
            && self.periodic == w.periodic
            && self.area == w.area
            && self.elastic == w.elastic
            && self.merge == w.merge
            && self.mass == w.mass
            && self.rate == w.rate
            && self.speed == w.speed
            && self.seed == w.seed
            && self.serial == w.serial
            && self
                .body
                .iter()
                .map(|b| b.id)
                .eq(w.balls.iter().map(|b| b.id))
    }
    fn sync(&mut self, w: &World) {
        let k = bits(w.precision);
        let changed = self.mass != w.mass
            || self.periodic != w.periodic
            || self.area != w.area
            || !self
                .body
                .iter()
                .map(|b| b.id)
                .eq(w.balls.iter().map(|b| b.id));
        if changed {
            self.orbit = None;
            self.base = None;
        }
        if k != self.bits {
            self.bits = k;
            self.base = None;
            self.time = self.time.cast(k);
            for c in &mut self.credit {
                *c = c.cast(k)
            }
            if let Some(o) = &mut self.orbit {
                o.period = o.period.cast(k);
                for row in &mut o.origin {
                    for x in row {
                        *x = x.cast(k)
                    }
                }
            }
            for b in &mut self.body {
                b.resize(k)
            }
        }
        let old = std::mem::take(&mut self.body);
        for b in &w.balls {
            let mut a = old
                .iter()
                .find(|q| q.id == b.id)
                .cloned()
                .unwrap_or_else(|| Node::from(b, w.mass, k));
            if self.mass != w.mass {
                a.m = a.u.by(&F::decimal(k, w.mass));
            }
            self.body.push(a)
        }
        self.strategy = w.strategy;
        self.mass = w.mass;
        self.rate = w.rate;
        self.speed = w.speed;
        self.seed = w.seed;
        self.serial = w.serial;
        self.periodic = w.periodic;
        self.area = w.area;
        self.elastic = w.elastic;
        self.merge = w.merge;
        self.passing.retain(|(a, b)| {
            self.body.iter().any(|h| h.id == *a) && self.body.iter().any(|h| h.id == *b)
        });
        self.measure();
    }
    fn len(&self, z: usize) -> F {
        F::num(self.bits, [1280, 720][z] * self.area as i32)
    }
    fn delta(&self, i: usize, j: usize) -> P {
        let a = &self.body[i];
        let b = &self.body[j];
        let d = diff(&a.p, &b.p);
        if self.periodic {
            for z in 0..2 {
                let l = self.len(z);
                let half = l.split(2);
                let turns = d[z].plus(&half).ratio(&l).floor();
                d[z].sub(&d[z], &turns.by(&l));
                if d[z].plus(&half).sign() == 0 && b.v[z].cmp(&a.v[z]) < 0 {
                    d[z].add(&d[z], &l);
                }
            }
        }
        d
    }
    fn measure(&mut self) {
        let p = self.bits;
        let k = F::new(p);
        let u = F::new(p);
        let px = F::new(p);
        let py = F::new(p);
        let scale = F::new(p);
        let total = F::new(p);
        for (i, a) in self.body.iter().enumerate() {
            let vv = square(&a.v);
            k.add(&k, &vv.by(&a.m).split(2));
            total.add(&total, &a.m);
            scale.add(&scale, &vv.root().by(&a.m));
            px.add(&px, &a.v[0].by(&a.m));
            py.add(&py, &a.v[1].by(&a.m));
            for j in 0..i {
                let d = square(&self.delta(i, j)).root();
                if d.sign() == 0 {
                    self.drift = "重合点".into();
                    return;
                }
                u.add(&u, &a.m.by(&self.body[j].m).scale(155000).ratio(&d));
            }
        }
        let refp = u.by(&total).scale(2).root();
        if scale.cmp(&refp) < 0 {
            scale.set(&refp)
        }
        let energy = k.minus(&u);
        let b = self.base.get_or_insert_with(|| {
            [
                self.time.clone(),
                energy.clone(),
                px.clone(),
                py.clone(),
                k.plus(&u),
                scale,
            ]
        });
        let ratio = |x: F, d: &F| {
            if d.sign() == 0 {
                "—".into()
            } else {
                x.ratio(d).string(10, 2)
            }
        };
        self.drift = format!(
            "能量 {}    动量 {}",
            ratio(energy.minus(&b[1]).absval(), &b[4]),
            ratio(
                px.minus(&b[2]).sq().plus(&py.minus(&b[3]).sq()).root(),
                &b[5]
            )
        );
    }
    fn event(&mut self) {
        self.base = None;
        self.orbit = None;
    }
    fn contacts(&mut self, inherit: &mut Vec<(u64, u64)>) -> Outcome<()> {
        if self.elastic || !self.merge {
            self.passing.clear();
        }
        if !self.elastic && !self.merge {
            return Ok(());
        }
        let p = self.bits;
        let eps = F::decimal(p, if p == 256 { "1e-55" } else { "1e-115" });
        for _ in 0..128 {
            let mut changed = false;
            'outer: for j in 1..self.body.len() {
                for i in 0..j {
                    let a = &self.body[i];
                    let b = &self.body[j];
                    let x = self.delta(i, j);
                    let r = a.r.plus(&b.r);
                    let d = square(&x).root();
                    let key = (a.id, b.id);
                    if d.cmp(&r.plus(&eps)) > 0 {
                        self.passing.remove(&key);
                        continue;
                    }
                    if !self.elastic && self.passing.contains(&key) {
                        continue;
                    }
                    let v = diff(&a.v, &b.v);
                    let normal = if d.sign() > 0 {
                        x.clone().map(|f| f.ratio(&d))
                    } else if square(&v).sign() > 0 {
                        let s = square(&v).root();
                        v.clone().map(|f| f.scale(-1).ratio(&s))
                    } else {
                        [F::num(p, 1), F::new(p)]
                    };
                    let vn = inner(&v, &normal);
                    let sum = a.m.plus(&b.m);
                    let units = a.u.plus(&b.u);
                    let fb = if sum.sign() > 0 {
                        b.m.ratio(&sum)
                    } else {
                        b.u.ratio(&units)
                    };
                    let fa = F::num(p, 1).minus(&fb);
                    let imp = if vn.sign() >= 0 {
                        F::new(p)
                    } else if self.merge {
                        vn.scale(-8).split(5)
                    } else {
                        vn.scale(-2)
                    };
                    let after = adjust(&v, &normal, &imp);
                    if self.merge && square(&after).by(&r).cmp(&sum.scale(310000)) < 0 {
                        let id = self.serial;
                        self.serial += 1;
                        let spin = a
                            .spin
                            .plus(&b.spin)
                            .plus(&fa.by(&b.m).by(&x[0].by(&v[1]).minus(&x[1].by(&v[0]))));
                        let c = Node {
                            id,
                            p: adjust(&a.p, &x, &fb),
                            v: adjust(&a.v, &v, &fb),
                            m: sum,
                            r: units.cube_root().scale(11).split(2),
                            u: units,
                            spin,
                        };
                        inherit.extend([(a.id, id), (b.id, id)]);
                        self.body[i] = c;
                        self.body.remove(j);
                        self.passing.retain(|(l, h)| {
                            ![key.0, key.1].contains(l) && ![key.0, key.1].contains(h)
                        });
                        changed = true;
                        break 'outer;
                    }
                    if !self.elastic {
                        self.passing.insert(key);
                        continue;
                    }
                    if vn.sign() >= 0 && d.cmp(&r.minus(&eps)) >= 0 {
                        continue;
                    }
                    let clearance = if vn.absval().cmp(&F::num(p, 2)) < 0 {
                        F::decimal(p, "0.002")
                    } else {
                        eps.scale(4)
                    };
                    let gap = r.plus(&clearance).minus(&d);
                    let (l, h) = self.body.split_at_mut(j);
                    let a = &mut l[i];
                    let b = &mut h[0];
                    a.p = adjust(&a.p, &normal, &gap.by(&fb).scale(-1));
                    b.p = adjust(&b.p, &normal, &gap.by(&fa));
                    a.v = adjust(&a.v, &normal, &imp.by(&fb).scale(-1));
                    b.v = adjust(&b.v, &normal, &imp.by(&fa));
                    changed = true;
                }
            }
            if !changed {
                return Ok(());
            }
            self.event()
        }
        Err(Fault::Crowded)
    }
}

type Trail = Vec<(u64, Vec<(f64, V)>, V)>;
struct Update {
    state: High,
    inherit: Vec<(u64, u64)>,
    trails: Trail,
    period_end: bool,
    elapsed: f64,
}
struct Control {
    stop: AtomicBool,
    progress: AtomicUsize,
}
impl Control {
    fn new() -> Self {
        Self {
            stop: AtomicBool::new(false),
            progress: AtomicUsize::new(0),
        }
    }
}
fn poly(v: &[F], stride: usize, n: usize, h: &F, derivative: bool) -> F {
    let x = F::new(h.bits());
    let t = F::new(h.bits());
    for k in ((derivative as usize)..=n).rev() {
        x.mul(&x, h);
        let c = &v[k * stride];
        if derivative {
            t.times(c, k as i32);
            x.add(&x, &t)
        } else {
            x.add(&x, c)
        }
    }
    x
}
// Positive gap polynomial. Test its minimum as well as its endpoint so
// a fast transit with both endpoints outside does not bypass contact.
fn root_limit(v: &[F], stride: usize, n: usize, h: &F) {
    if v[0].sign() <= 0 {
        return;
    }
    let bound = F::new(h.bits());
    for j in (1..=n).rev() {
        bound.add(&bound, &v[j * stride].absval());
        bound.mul(&bound, h)
    }
    if v[0].cmp(&bound) > 0 {
        return;
    }
    let bisect = |right: &F, derivative: bool| {
        let l = F::new(h.bits());
        let r = right.clone();
        for _ in 0..h.bits() + 4 {
            let mid = l.plus(&r).split(2);
            if mid.cmp(&r) == 0 || mid.cmp(&l) == 0 {
                break;
            }
            let val = poly(v, stride, n, &mid, derivative);
            if (derivative && val.sign() < 0) || (!derivative && val.sign() > 0) {
                l.set(&mid)
            } else {
                r.set(&mid)
            }
        }
        r
    };
    let end = if poly(v, stride, n, h, false).sign() <= 0 {
        h.clone()
    } else if v[stride].sign() < 0 && poly(v, stride, n, h, true).sign() > 0 {
        let m = bisect(h, true);
        if poly(v, stride, n, &m, false).sign() > 0 {
            return;
        }
        m
    } else {
        return;
    };
    shorter(h, &bisect(&end, false));
}
struct Scratch {
    buf: Vec<F>,
}
impl High {
    fn polynomial(&self, h: &F, scratch: &mut Scratch, ctrl: &Control) -> Outcome<usize> {
        let p = self.bits;
        let n = if p == 256 { 72 } else { 128 };
        let count = self.body.len();
        let stride = 2 * count;
        let m = n + 1;
        let size = stride * m + 4 * m * count * count.saturating_sub(1) / 2 + 7;
        scratch.buf.resize_with(size, || F::new(p));
        let (x, buf) = scratch.buf.split_at(stride * m);
        let (pairs, tmp) = buf.split_at(buf.len() - 7);
        let [a, b, c, one, f, g, t] = tmp else {
            unreachable!()
        };
        one.int(1);
        for (i, body) in self.body.iter().enumerate() {
            for z in 0..2 {
                x[2 * i + z].set(&body.p[z]);
                x[stride + 2 * i + z].set(&body.v[z]);
            }
        }
        let masses: Vec<_> = self.body.iter().map(|b| b.m.scale(155000)).collect();
        let target = if p == 256 { 244 } else { 496 };
        // Pairwise force truncation. Always evaluate both reactions together.
        // The screen estimate only selects candidates; the terms are MPFR.
        let np = count * count.saturating_sub(1) / 2;
        let mut order = vec![n - 2; np];
        let mut quiet = vec![0u8; np];
        let mut protected = vec![false; np];
        let mut adaptive = self.strategy == 1 || (self.strategy == 2 && count > 5);
        let mut pow = -3;
        if adaptive {
            let mut close = vec![false; count];
            let mut id = 0;
            for j in 1..count {
                for i in 0..j {
                    let [dx, dy] = display(&self.delta(i, j));
                    let r = dx.hypot(dy);
                    let [vx, vy] = display(&diff(&self.body[i].v, &self.body[j].v));
                    let freq =
                        (vx.hypot(vy) + ((masses[i].screen() + masses[j].screen()) / r).sqrt()) / r;
                    if r < 55. || freq > 3. || !freq.is_finite() {
                        protected[id] = true;
                        close[i] = true;
                        close[j] = true;
                    }
                    id += 1;
                }
            }
            if self.strategy == 2 && close.iter().filter(|v| **v).count() * 2 >= count {
                adaptive = false;
            }
        }
        let budget = if self.strategy == 1 {
            p * 3 / 8
        } else {
            p * 2 / 3
        };
        let mut trial = -3i32;
        let mut active = np;
        let mut used = n;
        for k in 0..n - 1 {
            ctrl.progress.store(k * 100 / n, Ordering::Relaxed);
            for q in &x[(k + 2) * stride..(k + 3) * stride] {
                q.int(0)
            }
            let mut off = 0;
            for j in 1..count {
                for i in 0..j {
                    if ctrl.stop.load(Ordering::Relaxed) {
                        return Err(Fault::Invalid);
                    }
                    let id = off / (4 * m);
                    if k > order[id] {
                        off += 4 * m;
                        continue;
                    }
                    let (d, rest) = pairs[off..off + 4 * m].split_at(2 * m);
                    off += 4 * m;
                    let (r, u) = rest.split_at(m);
                    if k == 0 {
                        let disp = self.delta(i, j);
                        for z in 0..2 {
                            d[z].set(&disp[z]);
                        }
                    } else {
                        for z in 0..2 {
                            d[2 * k + z]
                                .sub(&x[k * stride + 2 * j + z], &x[k * stride + 2 * i + z]);
                        }
                    }
                    let q = &r[k];
                    q.int(0);
                    for l in 0..(k + 1) / 2 {
                        for z in 0..2 {
                            a.mul(&d[2 * l + z], &d[2 * (k - l) + z]);
                            q.add(q, a);
                        }
                    }
                    q.shift(q, 1);
                    if k % 2 == 0 {
                        for z in 0..2 {
                            a.mul(&d[k + z], &d[k + z]);
                            q.add(q, a);
                        }
                    }
                    let v = &u[k];
                    if masses[i].sign() == 0 && masses[j].sign() == 0 {
                        continue;
                    }
                    if k == 0 {
                        if !q.good() || q.exp() < -300 {
                            return Err(Fault::Collision);
                        }
                        a.sqrt(q);
                        a.mul(a, q);
                        v.div(one, a);
                    } else {
                        v.int(0);
                        for l in 1..=k {
                            a.mul(&r[l], &u[k - l]);
                            a.times(a, -((2 * k + l) as i32));
                            v.add(v, a);
                        }
                        a.times(&r[0], (2 * k) as i32);
                        v.div(v, a);
                    }
                    let mut largest = -4096;
                    for z in 0..2 {
                        b.int(0);
                        for l in 0..=k {
                            a.mul(&d[2 * l + z], &u[k - l]);
                            b.add(b, a);
                        }
                        let left = &x[(k + 2) * stride + 2 * i + z];
                        let right = &x[(k + 2) * stride + 2 * j + z];
                        f.mul(b, &masses[j]);
                        g.mul(b, &masses[i]);
                        largest = largest.max(f.exp()).max(g.exp());
                        left.add(left, f);
                        right.sub(right, g);
                    }
                    // Six consecutive negligible force terms at the trial
                    // interval (at most 1/8), with a 24-bit safety margin.
                    if adaptive && !protected[id] && k >= 12 && k < n - 3 {
                        quiet[id] = if largest + trial * (k as i32 + 1) < -budget - 24 {
                            quiet[id] + 1
                        } else {
                            0
                        };
                        if quiet[id] >= 6 {
                            pow = pow.min(trial);
                            order[id] = k;
                            active -= 1;
                        }
                    }
                }
            }
            for q in &x[(k + 2) * stride..(k + 3) * stride] {
                q.over(q, (k + 1) * (k + 2));
                if !q.good() {
                    return Err(Fault::Invalid);
                }
                if adaptive && (12..=16).contains(&k) {
                    // Cap the interval used for the tail test using the
                    // observed coefficient growth of the whole system.
                    trial = trial.min((-q.exp()).div_euclid(k as i32 + 1) - 3);
                }
                if k + 2 >= n - 3 {
                    pow = pow.min((-target - 8 - q.exp()).div_euclid(k as i32 + 1));
                }
            }
            if active == 0 && adaptive && np > 0 {
                used = k + 2;
                break;
            }
        }
        if pow < -140 {
            return Err(Fault::Exhausted);
        }
        a.shift(one, pow);
        shorter(h, a);
        let mut off = 0;
        for j in 1..count {
            for i in 0..j {
                let degree = order[off / (4 * m)];
                let (d, z) = pairs[off..off + 4 * m].split_at(m * 2);
                off += m * 4;
                let (r, _) = z.split_at(m);
                if self.merge || self.elastic {
                    c.add(&self.body[i].r, &self.body[j].r);
                    c.mul(c, c);
                    r[0].sub(&r[0], c);
                    root_limit(r, 1, degree, h);
                }
                if self.periodic {
                    for axis in 0..2 {
                        let half = self.len(axis).split(2);
                        for sign in [-1, 1] {
                            for l in 0..=degree {
                                r[l].times(&d[2 * l + axis], sign);
                            }
                            r[0].add(&r[0], &half);
                            root_limit(r, 1, degree, h);
                        }
                    }
                }
            }
        }
        t.set(h);
        if !t.good() || t.sign() <= 0 {
            return Err(Fault::Exhausted);
        }
        Ok(used)
    }
    fn random(&mut self) -> F {
        self.seed = self
            .seed
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        let x = F::decimal(self.bits, self.seed);
        x.shift(&x, -64);
        x
    }
    fn emit(&mut self, side: usize) {
        let k = self.bits;
        let a = self
            .random()
            .scale(2)
            .minus(&F::num(k, 1))
            .scale(23)
            .split(20);
        let along = self.random();
        let speed = F::decimal(k, self.speed);
        let [u, v] = a.trig().map(|x| x.by(&speed));
        let j = side / 2;
        let mut pt = [F::new(k), F::new(k)];
        let mut vel = [u.scale(if side % 2 == 0 { 1 } else { -1 }), v];
        if j == 1 {
            vel.swap(0, 1)
        }
        if side % 2 == 1 {
            pt[j] = self.len(j)
        }
        pt[1 - j] = along.by(&self.len(1 - j));
        self.body.push(Node {
            id: self.serial,
            p: pt,
            v: vel,
            m: F::decimal(k, self.mass),
            u: F::num(k, 1),
            r: F::num(k, 11).split(2),
            spin: F::new(k),
        });
        self.serial += 1;
        self.event();
    }
    fn integrate(&mut self, scratch: &mut Scratch, ctrl: &Control) -> Outcome<Update> {
        let mut inherit = vec![];
        self.contacts(&mut inherit)?;
        let p = self.bits;
        let one = F::num(p, 1);
        let h = one.split(8);
        let until = self
            .orbit
            .as_ref()
            .map(|o| o.period.scale(o.turns as i32 + 1));
        if let Some(t) = &until {
            shorter(&h, &t.minus(&self.time));
        }
        let rate = F::decimal(p, if self.periodic { 0. } else { self.rate }).split(4);
        if rate.sign() > 0 {
            for c in &self.credit {
                shorter(&h, &one.minus(c).ratio(&rate));
            }
        }
        let n = self.polynomial(&h, scratch, ctrl)?;
        let time = self.time.plus(&h);
        if time.cmp(&self.time) <= 0 {
            return Err(Fault::Exhausted);
        }
        let stride = self.body.len() * 2;
        let mut trails = Vec::new();
        let dims = [self.len(0), self.len(1)];
        let x = &scratch.buf;
        for (i, body) in self.body.iter_mut().enumerate() {
            let mut samples = vec![(self.time.screen(), display(&body.p))];
            for sub in 1..15 {
                let tau = F::num(p, sub).split(120);
                if tau.cmp(&h) >= 0 {
                    break;
                }
                let pos =
                    std::array::from_fn(|z| poly(&x[2 * i + z..], stride, n, &tau, false).screen());
                samples.push((self.time.plus(&tau).screen(), pos));
            }
            let mut shifts = [0.; 2];
            for z in 0..2 {
                let q = &x[2 * i + z..];
                let pos = poly(q, stride, n, &h, false);
                let vel = poly(q, stride, n, &h, true);
                if !pos.good() || !vel.good() {
                    return Err(Fault::Invalid);
                }
                if self.periodic {
                    let shift = pos.ratio(&dims[z]).floor().by(&dims[z]);
                    pos.sub(&pos, &shift);
                    shifts[z] = shift.screen();
                }
                body.p[z] = pos;
                body.v[z] = vel;
            }
            trails.push((body.id, samples, shifts));
        }
        self.time = time;
        self.steps += 1;
        self.contacts(&mut inherit)?;
        if !self.periodic {
            let before = self.body.len();
            let low = F::num(p, -430);
            let high = dims.map(|v| v.plus(&F::num(p, 430)));
            self.body
                .retain(|a| (0..2).all(|z| a.p[z].cmp(&low) >= 0 && a.p[z].cmp(&high[z]) <= 0));
            if self.body.len() != before {
                self.event();
                self.passing.retain(|(a, b)| {
                    self.body.iter().any(|x| x.id == *a) && self.body.iter().any(|x| x.id == *b)
                });
            }
        }
        if rate.sign() > 0 {
            let inc = h.by(&rate);
            for s in 0..4 {
                let c = &self.credit[s];
                c.add(c, &inc);
                if c.cmp(&one) >= 0 || one.minus(c).exp() < -p + 8 {
                    c.int(0);
                    if self.body.len() < CAP {
                        self.emit(s)
                    }
                }
            }
        }
        let mut period_end = false;
        if let (Some(t), Some(o)) = (until, self.orbit.as_mut()) {
            if self.time.cmp(&t) >= 0 {
                self.time.set(&t);
                o.turns += 1;
                period_end = true;
                for j in 0..2 {
                    let max = F::new(p);
                    for (b, row) in self.body.iter().zip(&o.origin) {
                        let mut d = std::array::from_fn(|z| {
                            if j == 0 {
                                b.p[z].minus(&row[z])
                            } else {
                                b.v[z].minus(&row[z + 2])
                            }
                        });
                        if o.moving && j == 0 {
                            d[0] = d[0].minus(&F::num(p, 150).scale(o.turns as i32))
                        }
                        let q = square(&d);
                        if q.cmp(&max) > 0 {
                            max.set(&q)
                        }
                    }
                    o.last[j] = max.root().string(10, 5);
                }
            }
        }
        self.measure();
        Ok(Update {
            state: self.clone(),
            trails,
            inherit,
            period_end,
            elapsed: h.screen(),
        })
    }
}

pub struct Job {
    ctrl: Arc<Control>,
    rx: Receiver<Outcome<Update>>,
    ready: Option<Update>,
}
impl Job {
    fn start(mut current: High) -> Self {
        let (tx, rx) = sync_channel(2);
        let ctrl = Arc::new(Control::new());
        let flag = ctrl.clone();
        std::thread::spawn(move || {
            let mut sc = Scratch { buf: vec![] };
            while !flag.stop.load(Ordering::Relaxed) {
                let result = current.integrate(&mut sc, &flag);
                let failed = result.is_err();
                if tx.send(result).is_err() || failed {
                    break;
                }
            }
        });
        Self {
            ctrl,
            rx,
            ready: None,
        }
    }
    pub fn percent(&self) -> usize {
        self.ctrl.progress.load(Ordering::Relaxed)
    }
}
impl Drop for Job {
    fn drop(&mut self) {
        self.ctrl.stop.store(true, Ordering::Relaxed)
    }
}
impl High {
    fn publish(&self, w: &mut World) {
        let mut old = std::mem::take(&mut w.balls);
        for a in &self.body {
            let mut b = if let Some(i) = old.iter().position(|x| x.id == a.id) {
                old.swap_remove(i)
            } else {
                let mut b = Ball::new(display(&a.p), display(&a.v));
                b.id = a.id;
                b
            };
            if self.body.len() > LONG_LIMIT {
                b.older = VecDeque::new()
            }
            a.mirror(&mut b, self.mass);
            w.balls.push(b);
        }
        w.serial = self.serial;
        w.seed = self.seed;
        w.credit = std::array::from_fn(|j| self.credit[j].screen().min(1.));
        w.passing = self.passing.clone();
        if w.focus
            .is_some_and(|id| !w.balls.iter().any(|b| b.id == id))
        {
            w.focus = None
        }
        w.ticks = self.time.scale(120).floor().screen() as u64;
        w.partial = self
            .time
            .minus(&F::decimal(self.bits, w.ticks).split(120))
            .screen()
            .clamp(0., DT);
        w.next = DT;
        w.started = w.partial > 0.;
        w.reference = None;
    }
    pub fn status(&self) -> Option<(usize, bool, usize, f64, [String; 2])> {
        self.orbit.as_ref().map(|o| {
            (
                o.id,
                o.moving,
                o.turns,
                self.time.ratio(&o.period).screen(),
                o.last.clone(),
            )
        })
    }
}
impl Lab {
    pub fn prep(&mut self) {
        if self.world.precision < 3 || self.mode == Mode::Edit {
            self.job = None;
            self.high = None;
            return;
        }
        if self.high.as_ref().is_none_or(|h| !h.matches(&self.world)) {
            self.job = None;
            if let Some(h) = &mut self.high {
                h.sync(&self.world)
            } else {
                self.high = Some(High::from(&self.world))
            }
            self.high.as_ref().unwrap().publish(&mut self.world);
        }
    }
    fn apply_high(&mut self, out: Update) {
        let w = &mut self.world;
        for (from, to) in out.inherit {
            if w.focus == Some(from) {
                w.focus = Some(to)
            }
        }
        for (id, pts, shift) in out.trails {
            let keep = out.state.body.len() <= LONG_LIMIT && w.balls.len() <= LONG_LIMIT;
            if let Some(b) = w.balls.iter_mut().find(|b| b.id == id) {
                for (t, p) in pts {
                    b.record(t, p, keep, true);
                }
                if shift != [0.; 2] {
                    for (_, p) in b.trail.iter_mut().chain(&mut b.older) {
                        for z in 0..2 {
                            p[z] -= shift[z];
                        }
                    }
                }
            }
        }
        out.state.publish(w);
        self.high = Some(out.state);
        if self.once && out.period_end {
            self.mode = Mode::Pause;
            self.job = None;
            self.lag = 0.;
            self.notice = Some((Instant::now(), "周期结束，点继续可接着计算"));
        }
    }
    pub fn advance_high(&mut self, dt: f64) {
        self.prep();
        if self.mode != Mode::Run {
            self.job = None;
            return;
        }
        self.lag = (self.lag + dt * self.playback).min(0.5);
        let job = self
            .job
            .get_or_insert_with(|| Job::start(self.high.as_ref().unwrap().clone()));
        if job.ready.is_none() {
            let result = match job.rx.try_recv() {
                Ok(v) => v,
                Err(std::sync::mpsc::TryRecvError::Empty) => return,
                Err(_) => Err(Fault::Invalid),
            };
            match result {
                Ok(out) => job.ready = Some(out),
                Err(e) => {
                    self.mode = Mode::Pause;
                    self.fault = Some(e);
                    self.job = None;
                    return;
                }
            }
        }
        if self.lag >= job.ready.as_ref().unwrap().elapsed {
            let out = job.ready.take().unwrap();
            self.lag -= out.elapsed;
            self.apply_high(out)
        }
    }
    pub fn select_strategy(&mut self, s: usize) {
        if s > 2 || self.world.strategy == s {
            return;
        }
        self.job = None;
        self.world.strategy = s;
        if let Some(h) = &mut self.high {
            h.strategy = s;
        }
    }
    pub fn select_precision(&mut self, mode: usize) {
        if mode >= 3 && self.points.len().max(self.world.balls.len()) > CAP {
            self.notice = Some((Instant::now(), "多倍精度最多 80 球，请先减少球数"));
            return;
        }
        self.job = None;
        self.lag = 0.;
        self.world.precision = mode;
        self.prep();
    }
    pub fn open_orbit(&mut self, id: usize, k: i32, moving: bool) {
        let e = Engine::new(id, k, moving);
        self.install(&e, &e, true);
    }
    pub fn import_old(&mut self, s: Session) {
        let e = &s.e;
        let initial = Engine::new(e.id, e.bits, e.moving);
        self.install(e, &initial, s.once);
        let total = self.high.as_ref().unwrap().time.screen();
        let n = s.history.len();
        let t0 = (total - 1000.).max(0.);
        let span = (total - t0).min(1000.);
        for (i, row) in s.history.iter().enumerate() {
            for j in 0..3 {
                let p = [
                    1190. + 600. * row[j * 2].screen(),
                    800. - 600. * row[j * 2 + 1].screen(),
                ];
                self.world.balls[j].record(t0 + span * (i as f64 / n as f64), p, true, true);
            }
        }
        self.world.balls.iter_mut().for_each(|b| {
            while b.trail.front().is_some_and(|r| total - r.0 > TRAIL_BUFFER) {
                b.trail.pop_front();
            }
        });
        if s.tail == 0 {
            self.trail = 0
        }
    }
    fn install(&mut self, e: &Engine, initial: &Engine, once: bool) {
        let k = e.bits;
        let mut fresh = Lab::new();
        fresh.folded = self.folded;
        fresh.world.strategy = self.world.strategy;
        let w = &mut fresh.world;
        w.area = 2;
        w.precision = if k == 256 { 3 } else { 4 };
        w.mass = 5.;
        w.rate = 0.;
        w.elastic = false;
        w.merge = false;
        w.periodic = false;
        let convert = |source: &Engine, i: usize| -> [F; 4] {
            let q = &source.state;
            [
                F::num(k, 1190).plus(&q[2 * i].scale(600)),
                F::num(k, 800).minus(&q[2 * i + 1].scale(600)),
                q[6 + 2 * i].scale(600).ratio(&e.unit),
                q[7 + 2 * i].scale(-600).ratio(&e.unit),
            ]
        };
        let origin: Vec<_> = (0..3).map(|i| convert(initial, i)).collect();
        fresh.points = origin
            .iter()
            .map(|row| [row[0].screen(), row[1].screen()])
            .collect();
        w.start(&fresh.points, 0.);
        let mut hi = High::from(w);
        for (i, b) in hi.body.iter_mut().enumerate() {
            let [x, y, u, v] = convert(e, i);
            b.p = [x, y];
            b.v = [u, v];
        }
        hi.time = e.t.by(&e.unit);
        hi.steps = e.steps as u64;
        let period = e.period.by(&e.unit);
        let last = if e.turns > 0 && hi.time.cmp(&period.scale(e.turns as i32)) == 0 {
            e.err()
        } else {
            ["—".into(), "—".into()]
        };
        hi.orbit = Some(Orbit {
            id: e.id,
            moving: e.moving,
            turns: e.turns,
            last,
            period: period.clone(),
            origin,
        });
        hi.base = None;
        hi.measure();
        hi.publish(w);
        fresh.range = EXTENDED;
        fresh.trail = ((period.screen() * 30.).ceil() as usize).min(EXTENDED);
        fresh.speed = 0.;
        fresh.zoom = 1.55;
        fresh.high = Some(hi);
        fresh.mode = Mode::Pause;
        fresh.once = once;
        fresh.catalog = e.id;
        fresh.library_bits = k;
        fresh.moving = e.moving;
        *self = fresh;
    }
}

impl High {
    pub(super) fn store(&self) -> String {
        use std::fmt::Write;
        let mut out = format!(
            "{} {} {} {}\n",
            self.steps,
            self.orbit.as_ref().map_or(0, |o| o.id),
            self.orbit.as_ref().is_some_and(|o| o.moving) as usize,
            self.orbit.as_ref().map_or(0, |o| o.turns)
        );
        let mut put = |x: &F| writeln!(out, "{}", x.string(16, 0)).unwrap();
        put(&self.time);
        for c in &self.credit {
            put(c)
        }
        for b in &self.body {
            for x in b.p.iter().chain(&b.v).chain([&b.m, &b.u, &b.r, &b.spin]) {
                put(x)
            }
        }
        if let Some(o) = &self.orbit {
            put(&o.period);
            for row in &o.origin {
                for x in row {
                    put(x)
                }
            }
        }
        if let Some(o) = &self.orbit {
            writeln!(out, "{} {}", o.last[0], o.last[1]).unwrap();
        }
        out
    }
    pub(super) fn restore(w: &World, s: &str) -> Result<Self, ()> {
        let mut a = Self::from(w);
        let mut it = s.split_whitespace();
        let mut num = || it.next().and_then(|v| v.parse::<usize>().ok()).ok_or(());
        a.steps = num()? as u64;
        let id = num()?;
        let moving = num()?;
        let turns = num()?;
        if a.steps > 100000000000 || id > 50 || moving > 1 || turns > 1000000 || w.balls.len() > CAP
        {
            return Err(());
        }
        let mut get = |x: &F| -> Result<(), ()> {
            let s = it.next().ok_or(())?;
            if !x.read(s, 16) || !(-4096..120).contains(&x.exp()) || x.string(16, 0) != s {
                return Err(());
            }
            Ok(())
        };
        get(&a.time)?;
        if a.time.sign() < 0 || (a.time.screen() - (w.ticks as f64 * DT + w.partial)).abs() > 1e-4 {
            return Err(());
        }
        for c in &a.credit {
            get(c)?;
            if c.sign() < 0 || c.cmp(&F::num(a.bits, 1)) > 0 {
                return Err(());
            }
        }
        for (b, old) in a.body.iter().zip(&w.balls) {
            for x in b.p.iter().chain(&b.v).chain([&b.m, &b.u, &b.r, &b.spin]) {
                get(x)?
            }
            if display(&b.p) != old.p
                || display(&b.v) != old.v
                || b.u.screen() != old.units
                || b.r.screen() != old.radius
                || b.spin.screen() != old.spin
                || b.m.screen() != old.mass_at(w.mass)
                || b.m.sign() < 0
            {
                return Err(());
            }
        }
        if id > 0 {
            if w.balls.len() != 3 {
                return Err(());
            }
            let period = F::new(a.bits);
            get(&period)?;
            if period.sign() <= 0
                || a.time.cmp(&period.scale(turns as i32)) < 0
                || a.time.cmp(&period.scale(turns as i32 + 1)) >= 0
            {
                return Err(());
            }
            let mut origin = vec![];
            for _ in 0..3 {
                let row = std::array::from_fn(|_| F::new(a.bits));
                for x in &row {
                    get(x)?
                }
                origin.push(row)
            }
            let mut last = [String::new(), String::new()];
            for x in &mut last {
                let value = it.next().ok_or(())?;
                if value.len() > 24 || (value != "—" && !F::new(a.bits).read(value, 10)) {
                    return Err(());
                }
                *x = value.into();
            }
            a.orbit = Some(Orbit {
                id,
                moving: moving == 1,
                turns,
                last,
                period,
                origin,
            });
        }
        if it.next().is_some() {
            return Err(());
        }
        a.base = None;
        a.measure();
        Ok(a)
    }
}
#[cfg(test)]
mod benchmark_many {
    use super::*;
    #[test]
    #[ignore]
    fn period_four() {
        std::thread::scope(|scope| {
            for k in [256, 512] {
                scope.spawn(move || {
                    let mut a = Lab::new();
                    a.open_orbit(4, k, false);
                    let mut h = a.high.take().unwrap();
                    let mut sc = Scratch { buf: vec![] };
                    let ctrl = Control::new();
                    let start = std::time::Instant::now();
                    for n in 1..100000 {
                        let o = h.integrate(&mut sc, &ctrl).unwrap();
                        if o.period_end {
                            println!("{} {} {:?} {:?}", k, n, h.status(), start.elapsed());
                            return;
                        }
                    }
                    panic!()
                });
            }
        });
    }
}
#[cfg(test)]
mod custom {
    use super::*;
    fn step(l: &mut Lab) {
        l.prep();
        let o = l
            .high
            .as_mut()
            .unwrap()
            .integrate(&mut Scratch { buf: vec![] }, &Control::new())
            .unwrap();
        l.apply_high(o)
    }
    #[test]
    fn custom_resume() {
        for mode in [3, 4] {
            for periodic in [false, true] {
                let mut l = Lab::new();
                l.world.periodic = periodic;
                l.world.rate = 0.;
                l.select_precision(mode);
                l.points = vec![[300., 320.], [720., 312.], [600., 480.], [1000., 150.]];
                l.toggle();
                step(&mut l);
                let mut r = Lab::decode(l.encode().unwrap()).unwrap();
                assert_eq!(r.high.as_ref().unwrap().bits, bits(mode));
                step(&mut l);
                step(&mut r);
                assert_eq!(l.high.unwrap().store(), r.high.unwrap().store());
            }
            let mut l = Lab::new();
            l.open_orbit(4, bits(mode), true);
            step(&mut l);
            let mut r = Lab::decode(l.encode().unwrap()).unwrap();
            step(&mut l);
            step(&mut r);
            assert_eq!(l.high.unwrap().store(), r.high.unwrap().store());
        }
        let mut l = Lab::new();
        l.import_old(Session::read(include_str!("../第四组-512位.t3mp")).unwrap());
        step(&mut l);
        Lab::decode(l.encode().unwrap()).unwrap();
    }
    #[test]
    fn touch_wrap() {
        for strategy in 0..3 {
            for merge in [false, true] {
                for elastic in [false, true] {
                    let mut l = Lab::new();
                    l.world.periodic = true;
                    l.select_strategy(strategy);
                    l.world.merge = merge;
                    l.world.elastic = elastic;
                    l.select_precision(3);
                    l.world.spawn([5., 200.], [-1., 0.]);
                    l.world.spawn([1275., 200.], [1., 0.]);
                    l.mode = Mode::Pause;
                    l.world.focus = Some(l.world.balls[1].id);
                    step(&mut l);
                    assert_eq!(l.world.balls.len(), if merge { 1 } else { 2 });
                    if merge {
                        assert_eq!(l.world.balls[0].units, 2.);
                        assert_eq!(l.world.focus, Some(l.world.balls[0].id))
                    } else {
                        assert_eq!(l.world.balls[0].v[0] > 0., elastic)
                    }
                }
            }
        }
    }
}
#[test]
fn injected_resume() {
    let mut l = Lab::new();
    l.world.periodic = false;
    l.world.rate = 8.;
    l.world.speed = 120.;
    l.select_precision(3);
    l.toggle();
    l.prep();
    let mut sc = Scratch { buf: vec![] };
    for _ in 0..12 {
        let o = l
            .high
            .as_mut()
            .unwrap()
            .integrate(&mut sc, &Control::new())
            .unwrap();
        l.apply_high(o);
        if l.world.balls.len() >= 4 {
            break;
        }
    }
    assert!(l.world.balls.len() >= 4);
    let before = l.high.as_ref().unwrap().body[0].p[0].clone();
    l.select_precision(4);
    assert_eq!(l.high.as_ref().unwrap().body[0].p[0].cmp(&before), 0);
    let mut r = Lab::decode(l.encode().unwrap()).unwrap();
    for a in [&mut r, &mut l] {
        let o = a
            .high
            .as_mut()
            .unwrap()
            .integrate(&mut Scratch { buf: vec![] }, &Control::new())
            .unwrap();
        a.apply_high(o)
    }
    assert_eq!(r.high.unwrap().store(), l.high.unwrap().store());
}
#[test]
fn curved_history() {
    for mode in 1..=4 {
        let mut l = Lab::new();
        l.folded = true;
        l.select_precision(mode);
        let w = &mut l.world;
        w.periodic = true;
        w.merge = false;
        w.elastic = false;
        w.mass = 1.;
        w.rate = 0.;
        let r = if mode < 3 { 18. } else { 60. };
        let v = (G / (4. * r)).sqrt();
        w.spawn([r, 360.], [0., v]);
        w.spawn([W - r, 360.], [0., -v]);
        l.range = EXTENDED;
        l.trail = EXTENDED;
        l.zoom = 8.;
        l.mode = Mode::Pause;
        if mode < 3 {
            for _ in 0..if mode == 1 { 120180 } else { 3600 } {
                l.world.step()
            }
        } else {
            l.prep();
            let mut sc = Scratch { buf: vec![] };
            while l.world.ticks < 15 * 120 {
                let out = l
                    .high
                    .as_mut()
                    .unwrap()
                    .integrate(&mut sc, &Control::new())
                    .unwrap();
                l.apply_high(out);
            }
        }
        let q = &l.world.balls[0].older;
        let now = l.world.ticks as f64 * DT + l.world.partial;
        let mut out = Vec::new();
        crate::plot_history(&mut out, q, now - 1000., 0.07 / 8.);
        assert!(q.len() > 400);
        if mode == 1 {
            assert!(now - q[0].0 >= 1000.);
            assert!(q.len() > 118000)
        }
        let mut worst = 0f64;
        let mut seg = 0;
        for &(t, p) in q {
            while seg + 2 < out.len() && t > out[seg + 1].0 {
                seg += 1
            }
            let (ta, a) = out[seg];
            let (tb, b) = out[seg + 1];
            for j in 0..2 {
                worst = worst.max((p[j] - a[j] - (b[j] - a[j]) * (t - ta) / (tb - ta)).abs() * 8.);
                assert!((b[j] - a[j]).abs() < r / 2.)
            }
        }
        assert!(worst < 0.070001);
        let n = q.len();
        let data = l.encode().unwrap();
        println!(
            "mode {mode} t={now} old={n} plot={} max_px={worst} bytes={}",
            out.len(),
            data.len()
        );
        let restored = Lab::decode(data).unwrap();
        assert!(restored.folded);
        assert_eq!(restored.world.balls[0].older, l.world.balls[0].older);
    }
}

#[cfg(test)]
mod strategies {
    use super::*;
    fn scene(mode: usize, count: usize) -> Lab {
        let mut l = Lab::new();
        l.select_precision(mode);
        let w = &mut l.world;
        w.area = 4;
        w.rate = 0.;
        w.mass = 1.;
        w.periodic = false;
        w.merge = false;
        w.elastic = false;
        l.points = vec![[380., 400.], [398., 400.]];
        for i in 2..count {
            l.points
                .push([1200. + (i % 6) as f64 * 530., 350. + (i / 6) as f64 * 480.]);
        }
        w.start(&l.points, 0.);
        for (i, b) in w.balls.iter_mut().enumerate() {
            b.launch = None;
            b.v = if i == 0 {
                [0., 58.]
            } else if i == 1 {
                [0., -58.]
            } else {
                [i as f64, 15.]
            };
        }
        l.mode = Mode::Pause;
        l.prep();
        l
    }
    #[test]
    fn modes_save_switch() {
        for mode in [3, 4] {
            let mut l = scene(mode, 7);
            let initial = l.high.as_ref().unwrap().store();
            for s in [1, 2, 0] {
                l.select_strategy(s);
                let bytes = l.encode().unwrap();
                let r = Lab::decode(bytes).unwrap();
                assert_eq!(r.world.strategy, s);
                let h = r.high.unwrap();
                assert_eq!(h.strategy, s);
                assert_eq!(initial, h.store());
            }
        }
    }
    #[test]
    fn compare_pair_orders() {
        for mode in [3, 4] {
            let mut l = scene(mode, 20);
            let mut runs = vec![];
            let common = F::num(bits(mode), 1).split(8);
            for s in 0..3 {
                l.select_strategy(s);
                let hi = l.high.as_ref().unwrap();
                let mut sc = Scratch { buf: vec![] };
                let dt = F::num(hi.bits, 1).split(8);
                let start = Instant::now();
                let n = hi.polynomial(&dt, &mut sc, &Control::new()).unwrap();
                println!(
                    "PAIR bits={} mode={} time_ms={:.2} h={}",
                    hi.bits,
                    s,
                    start.elapsed().as_secs_f64() * 1000.,
                    dt.screen()
                );
                shorter(&common, &dt);
                runs.push((n, sc.buf));
            }
            for s in [1, 2] {
                let mut max = 0f64;
                for i in 0..40 {
                    for vel in [false, true] {
                        let eval = |j: usize| poly(&runs[j].1[i..], 40, runs[j].0, &common, vel);
                        let d = eval(0).minus(&eval(s)).absval().screen();
                        assert!(d.is_finite());
                        max = max.max(d);
                    }
                }
                println!("DELTA bits={} mode={} max={:e}", bits(mode), s, max);
                assert!(max < if mode == 3 { 1e-25 } else { 1e-50 });
            }
        }
    }
    #[test]
    fn remote_reuse_and_resume() {
        for mode in [3, 4] {
            for s in [1, 2] {
                let mut l = scene(mode, 9);
                l.select_strategy(s);
                let h = l.high.as_mut().unwrap();
                h.body.drain(..2);
                h.periodic = true;
                h.elastic = true;
                let mut sc = Scratch { buf: vec![] };
                let ctrl = Control::new();
                let n = h
                    .polynomial(&F::num(h.bits, 1).split(8), &mut sc, &ctrl)
                    .unwrap();
                assert!(n < if mode == 3 { 72 } else { 128 });
                let mut reference = h.clone();
                reference.strategy = 0;
                for _ in 0..4 {
                    reference.integrate(&mut sc, &ctrl).unwrap();
                    h.integrate(&mut sc, &ctrl).unwrap();
                }
                assert_eq!(h.time.screen(), reference.time.screen());
                for (a, b) in h.body.iter().zip(reference.body.iter()) {
                    for j in 0..2 {
                        assert!(a.p[j].minus(&b.p[j]).absval().screen() < 1e-24);
                        assert!(a.v[j].minus(&b.v[j]).absval().screen() < 1e-24);
                    }
                }
            }
        }
    }
    #[test]
    fn small_auto_matches_global() {
        for mode in [3, 4] {
            let mut l = scene(mode, 3);
            let mut out = vec![];
            for s in [0, 2] {
                l.select_strategy(s);
                let mut h = l.high.clone().unwrap();
                let mut sc = Scratch { buf: vec![] };
                for _ in 0..3 {
                    h.integrate(&mut sc, &Control::new()).unwrap();
                }
                out.push(h.store());
            }
            assert_eq!(out[0], out[1]);
        }
    }
}
#[test]
fn distributed_archives() {
    let mut count = 0;
    for group in std::fs::read_dir("../orbits").unwrap().flatten() {
        if !group.path().is_dir() {
            continue;
        }
        for file in std::fs::read_dir(group.path()).unwrap().flatten() {
            if !file.path().extension().is_some_and(|e| e == "tidal") {
                continue;
            }
            let data = std::fs::read(file.path()).unwrap();
            let mut l = Lab::decode(data).unwrap_or_else(|_| panic!("{:?}", file.path()));
            assert_eq!(l.world.precision, 4);
            assert_eq!(l.world.balls.len(), 3);
            let mut other = Lab::decode(l.encode().unwrap()).unwrap();
            for lab in [&mut l, &mut other] {
                lab.prep();
                let h = lab.high.as_mut().unwrap();
                h.integrate(&mut Scratch { buf: vec![] }, &Control::new())
                    .unwrap();
            }
            assert_eq!(l.high.unwrap().store(), other.high.unwrap().store());
            count += 1;
        }
    }
    assert_eq!(count, 120);
}
