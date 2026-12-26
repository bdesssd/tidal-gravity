use std::{collections::VecDeque, f64::consts::TAU};
pub const MAX_TRAIL: usize = 300;
pub const LONG_LIMIT: usize = 10;
pub const EXTENDED: usize = 30000;
// One extra sampling interval brackets the oldest visible point for clipping.
pub const TRAIL_BUFFER: f64 = (MAX_TRAIL + 1) as f64 / 30.;
pub const W: f64 = 1280.;
pub const H: f64 = 720.;
pub const DT: f64 = 1. / 120.;
pub const LIMIT: usize = 400;
pub type V = [f64; 2];
fn next_id() -> u64 {
    use std::sync::atomic::{AtomicU64, Ordering};
    static NEXT: AtomicU64 = AtomicU64::new(1);
    NEXT.fetch_add(1, Ordering::Relaxed)
}
pub struct Ball {
    pub launch: Option<(u64, f64)>,
    carry: State,
    pub id: u64,
    pub p: V,
    pub units: f64,

    exact: Option<(f64, f64)>,

    pub radius: f64,
    pub spin: f64,
    pub v: V,
    pub older: VecDeque<(f64, V)>,
    pub trail: VecDeque<(f64, V)>,
}
pub fn relative(g: f64, m: f64) -> f64 {
    if g > 0. { m.max(g) / g } else { 1. + m.max(0.) }
}
pub fn size_of_ball(units: f64) -> f64 {
    5.5 * units.cbrt()
}
impl Ball {
    pub fn mass_at(&self, g: f64) -> f64 {
        match self.exact {
            Some((base, value)) if base == g => value,
            _ => self.units * g,
        }
    }
    pub fn assign(&mut self, g: f64, m: f64) {
        let m = m.max(g);
        self.units = relative(g, m);
        self.radius = size_of_ball(self.units);
        self.exact = Some((g, m));
    }

    fn new(p: V, v: V) -> Self {
        Self {
            p,
            id: next_id(),
            launch: None,
            carry: [0.; 4],
            units: 1.,

            exact: None,

            radius: 5.5,
            spin: 0.,
            v,
            older: VecDeque::new(),
            trail: VecDeque::with_capacity(MAX_TRAIL),
        }
    }
}
include!("local.rs");
include!("precision.rs");
pub struct World {
    pub strategy: usize,
    pub precision: usize,
    pub area: usize,
    table: [Vec<State>; 6],
    reference: Option<(f64, [f64; 5])>,
    serial: u64,
    field: Option<Field>,
    pub local: u64,
    pub links: u64,
    pub full: u64,
    pub balls: Vec<Ball>,
    pub periodic: bool,
    pub merge: bool,
    pub focus: Option<u64>,
    pub elastic: bool,
    passing: std::collections::BTreeSet<(u64, u64)>,
    pub mass: f64,
    pub rate: f64,
    pub speed: f64,
    pub ticks: u64,
    seed: u64,
    credit: [f64; 4],
    buf: Vec<State>,
    k: [Vec<State>; 7],
    pub partial: f64,
    next: f64,
    started: bool,
    pub attempts: u64,
    pub min_h: f64,
}
impl World {
    pub fn dims(&self) -> V {
        [W * self.area as f64, H * self.area as f64]
    }
    pub fn distance_vec(&self, a: V, b: V) -> V {
        delta_in(a, b, self.periodic, self.dims())
    }
    pub fn new(seed: u64) -> Self {
        Self {
            balls: vec![],
            serial: 1,
            strategy: 0,
            precision: 0,
            area: 1,
            table: Default::default(),
            reference: None,
            periodic: true,
            merge: true,
            focus: None,
            elastic: true,
            passing: Default::default(),
            mass: 1.,
            rate: 8.,
            speed: 155.,
            ticks: 0,
            seed,
            credit: [0.; 4],
            buf: vec![],
            k: Default::default(),
            partial: 0.,
            next: DT,
            started: false,
            field: None,
            local: 0,
            links: 0,
            full: 0,
            attempts: 0,
            min_h: DT,
        }
    }
    pub fn rand(&mut self) -> f64 {
        self.seed = self
            .seed
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (self.seed >> 11) as f64 / (1u64 << 53) as f64
    }

    pub fn set_global(&mut self, g: f64) {
        if g != self.mass {
            for b in &mut self.balls {
                b.exact = None;
            }
            self.mass = g;
            self.reference = None;
        }
    }
    fn has_gravity(&self) -> bool {
        self.mass > 0. || self.balls.iter().any(|b| b.mass_at(0.) > 0.)
    }
    pub fn remove_ball(&mut self, id: u64) -> bool {
        let Some(i) = self.balls.iter().position(|b| b.id == id) else {
            return false;
        };
        self.balls.remove(i);
        self.reference = None;
        self.passing.retain(|&(a, b)| a != id && b != id);
        self.buf.clear();
        for stage in &mut self.k {
            stage.clear()
        }
        if self.focus == Some(id) {
            self.focus = None;
        }
        true
    }
    #[cfg(test)]
    pub fn vacant(&self, p: V, layout: Option<&[V]>) -> bool {
        let clear = |q: V, r: f64| {
            let d = self.distance_vec(p, q);
            dot(d, d) > (r + 5.5001).powi(2)
        };
        match layout {
            Some(points) => points.iter().all(|&q| clear(q, 5.5)),
            None => self.balls.iter().all(|b| clear(b.p, b.radius)),
        }
    }
    pub fn add_at(&mut self, p: V, speed: f64) {
        let a = self.rand() * TAU;
        self.spawn(p, [speed * a.cos(), speed * a.sin()]);
        if self.precision >= 3 {
            self.balls.last_mut().unwrap().launch = Some((self.seed, speed));
        }
    }
    pub fn start(&mut self, points: &[V], speed: f64) {
        self.start_configured(points, speed, &[])
    }
    pub fn start_configured(
        &mut self,
        points: &[V],
        speed: f64,
        params: &[Option<(f64, f64, f64)>],
    ) {
        self.focus = None;
        self.balls.clear();
        self.reference = None;
        self.passing.clear();
        self.ticks = 0;
        self.partial = 0.;
        self.next = DT;
        self.started = false;
        self.attempts = 0;
        self.min_h = DT;
        for (i, &p) in points.iter().enumerate() {
            let config = params.get(i).copied().flatten();
            self.add_at(p, config.map_or(speed, |c| c.1));
            if let Some((mass, _, base)) = config {
                self.balls.last_mut().unwrap().assign(base, mass);
            }
        }
        for k in 0..4 {
            self.credit[k] = self.rand()
        }
    }
    fn emit(&mut self, side: usize) {
        let [width, height] = self.dims();
        let a = (self.rand() - 0.5) * 2.3;
        let b = self.rand();
        let (u, v) = (self.speed * a.cos(), self.speed * a.sin());
        let (p, v) = match side {
            0 => ([0., height * b], [u, v]),
            1 => ([width, height * b], [-u, v]),
            2 => ([width * b, 0.], [v, u]),
            _ => ([width * b, height], [v, -u]),
        };
        self.spawn(p, v);
    }
    fn spawn(&mut self, p: V, v: V) {
        self.reference = None;
        let mut b = Ball::new(p, v);
        b.id = self.serial;
        self.serial += 1;
        self.balls.push(b);
        if self.balls.len() == LONG_LIMIT + 1 {
            for x in &mut self.balls {
                x.older = VecDeque::new()
            }
        }
    }

    // One attempt per call. Only accepted states enter the displayed trajectory.
    pub fn attempt(&mut self) -> Result<bool, Fault> {
        if self.precision >= 3 {
            return Err(Fault::Invalid);
        }
        if !self.started {
            if !self.periodic && self.rate > 0. {
                for s in 0..4 {
                    self.credit[s] += self.rate * DT / 4.;
                    if self.credit[s] >= 1. {
                        self.credit[s] -= 1.;
                        if self.balls.len() < LIMIT {
                            self.emit(s)
                        }
                    }
                }
            }
            self.started = true;
            if self.precision == 0 && self.local_tick() {
                return Ok(true);
            }
        }
        self.contacts()?;
        let dims = self.dims();
        let left = DT - self.partial;
        let h = self.next.min(left);
        let n = self.balls.len();
        self.buf.resize(n, [0.; 4]);
        for k in &mut self.k {
            k.resize(n, [0.; 4]);
        }
        self.attempts += 1;
        let factor = if self.precision == 0 {
            let mut err: f64 = 0.;
            for stage in 0..7 {
                for (i, b) in self.balls.iter().enumerate() {
                    let mut a = [0.; 4];
                    for (j, &c) in A[stage].iter().enumerate() {
                        for (x, y) in a.iter_mut().zip(self.k[j][i]) {
                            *x += h * c * y;
                        }
                    }
                    for (x, y) in a.iter_mut().zip([b.p[0], b.p[1], b.v[0], b.v[1]]) {
                        *x += y;
                    }
                    if !a.iter().all(|x| x.is_finite()) {
                        return Err(Fault::Invalid);
                    }
                    self.buf[i] = a;
                }
                let result = if let Some(f) = &self.field {
                    self.links += (2 * n - 3) as u64;
                    f.apply(
                        &self.buf,
                        &mut self.k[stage],
                        self.partial + h * [0., 0.2, 0.3, 0.8, 8. / 9., 1., 1.][stage],
                        if stage == 0 { h } else { 0. },
                    )
                } else {
                    self.full += 1;
                    derivative_in(
                        dims,
                        &self.balls,
                        &self.buf,
                        &mut self.k[stage],
                        self.periodic,
                        self.mass,
                        if stage == 0 { h } else { 0. },
                    )
                };
                match result {
                    Ok(true) => {}
                    Ok(false) => return self.reject(h, 0.4),
                    Err(Fault::Collision) if stage > 0 => return self.reject(h, 0.25),
                    Err(e) => return Err(e),
                }
            }
            for (i, b) in self.balls.iter().enumerate() {
                let mut delta = [0.; 4];
                for (j, c) in E.iter().enumerate() {
                    for (x, y) in delta.iter_mut().zip(self.k[j][i]) {
                        *x += c * y;
                    }
                }
                for (j, d) in delta.into_iter().enumerate() {
                    let scale = if j < 2 {
                        1e-7
                    } else {
                        1e-6 + 1e-8 * b.v[j - 2].abs().max(self.buf[i][j].abs())
                    };
                    let e = (h * d / scale).abs();
                    if !e.is_finite() {
                        return Err(Fault::Invalid);
                    }
                    err = err.max(e);
                }
            }
            let factor = (0.9 * err.powf(-0.2)).clamp(0.15, 5.);
            if err > 1. {
                return self.reject(h, factor);
            }
            factor
        } else {
            let err = self.extrapolate(h)?;
            let f = (0.85
                * err.powf(if self.precision == 1 {
                    -1. / 7.
                } else {
                    -1. / 11.
                }))
            .clamp(0.15, 4.);
            if err > 1. {
                return self.reject(h, f);
            }
            f
        };
        let fraction = if self.elastic || (self.merge && self.has_gravity()) {
            self.impact()
        } else {
            1.
        };
        if fraction < 1. - 1e-8 {
            if h <= MIN_H {
                return Err(Fault::Exhausted);
            }
            return self.reject(h, fraction);
        }
        let keep = self.balls.len() <= LONG_LIMIT;
        for ((b, a), c) in self.balls.iter_mut().zip(&self.buf).zip(&self.k[6]) {
            b.carry = if self.precision > 0 { *c } else { [0.; 4] };
            b.record(
                self.ticks as f64 * DT + self.partial,
                b.p,
                keep,
                self.precision > 0,
            );
            b.p = [a[0], a[1]];
            b.v = [a[2], a[3]];
        }
        self.min_h = self.min_h.min(h);
        self.next = (h * factor).clamp(MIN_H, DT);
        if h < left {
            self.partial += h;
            return Ok(false);
        }
        self.partial = DT;
        self.contacts()?;
        if self.periodic {
            for b in &mut self.balls {
                for (axis, len) in dims.into_iter().enumerate() {
                    let offset = (b.p[axis] / len).floor() * len;
                    if offset != 0. {
                        b.p[axis] -= offset;
                        for v in b.trail.iter_mut().chain(&mut b.older) {
                            v.1[axis] -= offset;
                        }
                    }
                }
            }
        } else {
            self.balls.retain(|b| {
                (-430.0..=(dims[0] + 430.)).contains(&b.p[0])
                    && (-430.0..=(dims[1] + 430.)).contains(&b.p[1])
            });
        }
        if n != self.balls.len() {
            self.reference = None;
        }
        self.ticks += 1;
        self.partial = 0.;
        self.started = false;
        Ok(true)
    }
    fn reject(&mut self, h: f64, f: f64) -> Result<bool, Fault> {
        if h <= MIN_H {
            return Err(Fault::Exhausted);
        }
        self.next = (h * f).max(MIN_H);
        Ok(false)
    }
    #[cfg(test)]
    pub fn step(&mut self) {
        for _ in 0..100000 {
            if self.attempt().unwrap() {
                return;
            }
        }
        panic!("too many attempts")
    }
}
type State = [f64; 4];
pub const G: f64 = 155000.;
const MIN_H: f64 = 1e-13;
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Fault {
    Crowded,
    Collision,
    Exhausted,
    Invalid,
}

// Dormand-Prince 5(4). Seventh stage is the fifth-order endpoint.
const A: [&[f64]; 7] = [
    &[],
    &[1. / 5.],
    &[3. / 40., 9. / 40.],
    &[44. / 45., -56. / 15., 32. / 9.],
    &[
        19372. / 6561.,
        -25360. / 2187.,
        64448. / 6561.,
        -212. / 729.,
    ],
    &[
        9017. / 3168.,
        -355. / 33.,
        46732. / 5247.,
        49. / 176.,
        -5103. / 18656.,
    ],
    &[
        35. / 384.,
        0.,
        500. / 1113.,
        125. / 192.,
        -2187. / 6784.,
        11. / 84.,
    ],
];
const E: [f64; 7] = [
    71. / 57600.,
    0.,
    -71. / 16695.,
    71. / 1920.,
    -17253. / 339200.,
    22. / 525.,
    -1. / 40.,
];
#[cfg(test)]
fn derivative(
    balls: &[Ball],
    points: &[State],
    out: &mut [State],
    periodic: bool,
    mass: f64,
    h: f64,
) -> Result<bool, Fault> {
    derivative_in([W, H], balls, points, out, periodic, mass, h)
}
fn derivative_in(
    [width, height]: V,
    balls: &[Ball],
    points: &[State],
    out: &mut [State],
    periodic: bool,
    mass: f64,
    h: f64,
) -> Result<bool, Fault> {
    for (a, q) in out.iter_mut().zip(points) {
        *a = [q[2], q[3], 0., 0.]
    }

    if mass == 0. && balls.iter().all(|b| b.mass_at(mass) == 0.) {
        return Ok(true);
    }
    let gm = G;
    for i in 1..points.len() {
        let [x, y, u, v] = points[i];
        let mi = balls[i].mass_at(mass);
        let (before, after) = out.split_at_mut(i);
        let mut ax = 0.;
        let mut ay = 0.;
        for ((q, a), other) in points[..i].iter().zip(before).zip(balls) {
            let mj = other.mass_at(mass);
            if mi + mj == 0. {
                continue;
            }
            let mut dx = q[0] - x;
            let mut dy = q[1] - y;
            if periodic {
                if dx.abs() > width * 0.5 {
                    dx -= if dx.abs() < 1.5 * width {
                        width.copysign(dx)
                    } else {
                        width * (dx / width).round()
                    }
                }
                if dy.abs() > height * 0.5 {
                    dy -= if dy.abs() < 1.5 * height {
                        height.copysign(dy)
                    } else {
                        height * (dy / height).round()
                    }
                }
            }
            let z = dx * dx + dy * dy;
            if z == 0. {
                return Err(Fault::Collision);
            }
            let f = gm / (z * z.sqrt());
            if h > 0. {
                let du = q[2] - u;
                let dv = q[3] - v;
                if (du * du + dv * dv) * h * h > 0.0625 * z || f * h * h * (mi + mj) > 0.04 {
                    return Ok(false);
                }
            }
            let fx = f * dx;
            let fy = f * dy;
            ax += fx * mj;
            ay += fy * mj;
            a[2] -= fx * mi;
            a[3] -= fy * mi;
        }
        after[0][2] += ax;
        after[0][3] += ay;
    }
    Ok(true)
}

#[cfg(test)]
mod accuracy {
    use super::*;
    #[test]
    fn inverse_square() {
        for d in [0.01, 1., 10., 1000.] {
            let mut a = [[0.; 4]; 2];
            derivative(
                &[Ball::new([0.; 2], [0.; 2]), Ball::new([0.; 2], [0.; 2])],
                &[[0.; 4], [d, 0., 0., 0.]],
                &mut a,
                false,
                1.,
                0.,
            )
            .unwrap();
            assert!((a[0][2] * d * d / G - 1.).abs() < 1e-14);
            assert_eq!(a[1][2], -a[0][2]);
        }
    }
    #[test]
    fn analytic() {
        let mut w = World::new(1);
        w.periodic = false;
        w.rate = 0.;
        w.start(&[[590., 360.], [690., 360.]], 0.);
        let omega = (2. * G / 1000000.).sqrt();
        w.balls[0].v[1] = 50. * omega;
        w.balls[1].v[1] = -50. * omega;
        let mut max = 0f64;
        for i in 1..=14400 {
            w.step();
            let angle = i as f64 * DT * omega;
            let [x, y] = w.balls[0].p;
            max = max.max((x - 640. + 50. * angle.cos()).hypot(y - 360. - 50. * angle.sin()));
        }
        println!("120s max position error {max:e}");
        assert!(max < 1e-5);
    }
    #[test]
    fn flyby() {
        let mut w = World::new(1);
        w.periodic = false;
        w.rate = 0.;
        w.start(&[[600., 350.], [680., 370.]], 0.);
        w.balls[0].v[0] = 2000.;
        w.balls[1].v[0] = -2000.;
        let energy = |w: &World| {
            let a = &w.balls[0];
            let b = &w.balls[1];
            a.v[0].powi(2) + a.v[1].powi(2) - G / (a.p[0] - b.p[0]).hypot(a.p[1] - b.p[1])
        };
        let e = energy(&w);
        for _ in 0..6 {
            w.step()
        }
        let drift = (energy(&w) / e - 1.).abs();
        println!(
            "flyby attempts {} min {:e} rel energy {:e}",
            w.attempts, w.min_h, drift
        );
        assert!(w.min_h < 0.002 && drift < 1e-7);
    }
    #[test]
    fn bench() {
        for n in [48, 100] {
            for periodic in [false, true] {
                let mut w = World::new(714);
                w.periodic = periodic;
                w.rate = 0.;
                let pts: Vec<V> = (0..n)
                    .map(|_| [60. + 1160. * w.rand(), 45. + 630. * w.rand()])
                    .collect();
                w.start(&pts, 80.);
                let now = std::time::Instant::now();
                let mut result = Ok(false);
                while w.ticks < 120 {
                    result = w.attempt();
                    if result.is_err() {
                        break;
                    }
                }
                println!(
                    "{n} periodic={periodic} ticks={} wall={:.4} attempts={} min={:e} {:?}",
                    w.ticks,
                    now.elapsed().as_secs_f64(),
                    w.attempts,
                    w.min_h,
                    result
                );
                assert!(result.is_ok());
                assert_eq!(w.ticks, 120);
            }
        }
    }
}
const RESTITUTION: f64 = 0.6;
const EPS: f64 = 1e-6;
#[cfg(test)]
pub fn delta(a: V, b: V, periodic: bool) -> V {
    delta_in(a, b, periodic, [W, H])
}
fn delta_in(a: V, b: V, periodic: bool, dims: V) -> V {
    let mut d = [b[0] - a[0], b[1] - a[1]];
    if periodic {
        for (x, l) in d.iter_mut().zip(dims) {
            if x.abs() > l / 2. {
                *x -= l * (*x / l).round();
            }
        }
    }
    d
}
fn dot(a: V, b: V) -> f64 {
    a[0] * b[0] + a[1] * b[1]
}
impl World {
    // Locate the first intersection of a swept pair with its contact circle.
    // A shortened trial is re-integrated, never linearly committed.
    fn impact(&self) -> f64 {
        let mut first = 1f64;
        for i in 1..self.balls.len() {
            let a = &self.balls[i];
            let end = self.buf[i];
            for (b, q) in self.balls[..i].iter().zip(&self.buf) {
                let r = a.radius + b.radius;
                let x = delta_in(
                    a.p,
                    b.p,
                    self.periodic,
                    [W * self.area as f64, H * self.area as f64],
                );
                let v = [
                    (q[0] - b.p[0]) - (end[0] - a.p[0]),
                    (q[1] - b.p[1]) - (end[1] - a.p[1]),
                ];
                if x[0].abs() > r + v[0].abs() || x[1].abs() > r + v[1].abs() {
                    continue;
                }
                let c = dot(x, x) - r * r;
                let d = -dot(x, v);
                if c <= 0. || d <= 0. || (!self.elastic && dot(x, x) <= (r + EPS) * (r + EPS)) {
                    continue;
                }
                let disc = d * d - dot(v, v) * c;
                if disc >= 0. {
                    let t = c / (d + disc.sqrt());
                    first = first.min(t);
                }
            }
        }
        first
    }
    fn contacts(&mut self) -> Result<(), Fault> {
        if !self.elastic && (!self.merge || !self.has_gravity()) {
            self.passing.clear();
            return Ok(());
        }
        if self.elastic {
            self.passing.clear();
        }
        for _ in 0..64 {
            let mut active = std::collections::BTreeSet::new();
            let mut changed = false;
            let mut i = 1;
            while i < self.balls.len() {
                let mut merged = false;
                for j in 0..i {
                    let (left, right) = self.balls.split_at_mut(i);
                    let a = &mut left[j];
                    let b = &mut right[0];
                    let x = delta_in(
                        a.p,
                        b.p,
                        self.periodic,
                        [W * self.area as f64, H * self.area as f64],
                    );
                    let r = a.radius + b.radius;
                    let rr = dot(x, x);
                    if rr > (r + EPS) * (r + EPS) {
                        continue;
                    }
                    if !self.elastic && self.passing.contains(&(a.id, b.id)) {
                        active.insert((a.id, b.id));
                        continue;
                    }
                    let d = rr.sqrt();
                    let v = [b.v[0] - a.v[0], b.v[1] - a.v[1]];
                    let speed = dot(v, v).sqrt();
                    let n = if d > 0. {
                        [x[0] / d, x[1] / d]
                    } else if speed > 0. {
                        [-v[0] / speed, -v[1] / speed]
                    } else {
                        [1., 0.]
                    };
                    let vn = dot(n, v);
                    let m = a.units + b.units;
                    let ma = a.mass_at(self.mass);
                    let mb = b.mass_at(self.mass);
                    let total = ma + mb;
                    let (fa, fb) = if total > 0. {
                        (ma / total, mb / total)
                    } else {
                        (a.units / m, b.units / m)
                    };
                    let restitution = if self.merge { RESTITUTION } else { 1. };
                    let impulse = -(1. + restitution) * vn.min(0.);
                    let after = [v[0] + impulse * n[0], v[1] + impulse * n[1]];
                    if self.merge && dot(after, after) < 2. * G * total / r {
                        a.carry = [0.; 4];
                        a.spin += b.spin + fa * mb * (x[0] * v[1] - x[1] * v[0]);
                        for k in 0..2 {
                            a.p[k] += fb * x[k];
                            a.v[k] += fb * v[k];
                        }
                        let tracked = self.focus == Some(a.id) || self.focus == Some(b.id);
                        a.id = self.serial;
                        self.serial += 1;
                        if tracked {
                            self.focus = Some(a.id)
                        }
                        a.units = m;
                        a.exact = Some((self.mass, total));
                        a.radius = size_of_ball(m);
                        a.trail.clear();
                        a.older = VecDeque::new();
                        self.balls.remove(i);
                        self.reference = None;
                        merged = true;
                        changed = true;
                        break;
                    }
                    if !self.elastic {
                        active.insert((a.id, b.id));
                        continue;
                    }
                    if vn >= 0. && d >= r - EPS {
                        continue;
                    }
                    // A tiny clearance for nearly resting elastic contacts avoids repeated zero-time events.
                    let clearance = if !self.merge && vn.abs() < 2. {
                        0.002
                    } else {
                        4. * EPS
                    };
                    self.reference = None;
                    a.carry = [0.; 4];
                    b.carry = [0.; 4];
                    let gap = r + clearance - d;
                    for k in 0..2 {
                        a.p[k] -= gap * fb * n[k];
                        b.p[k] += gap * fa * n[k];
                        a.v[k] -= impulse * fb * n[k];
                        b.v[k] += impulse * fa * n[k];
                    }
                    changed = true;
                }
                if !merged {
                    i += 1;
                }
            }
            self.passing = active;
            if !changed {
                return Ok(());
            }
        }
        Err(Fault::Crowded)
    }
}

#[cfg(test)]
mod collisions {
    use super::*;
    fn pair() -> World {
        let mut w = World::new(72);
        w.periodic = false;
        w.rate = 0.;
        w.start(&[[600., 350.], [611., 350.]], 0.);
        w
    }
    #[test]
    fn threshold_and_grazing() {
        for (u, v, count) in [(390., 0., 1), (400., 0., 2), (60., 260., 2)] {
            let mut w = pair();
            w.balls[0].v = [u, v];
            w.contacts().unwrap();
            assert_eq!(w.balls.len(), count);
            if count == 2 {
                assert!((w.balls[1].v[0] - w.balls[0].v[0] - u * RESTITUTION).abs() < 1e-8);
                assert_eq!(w.balls[0].v[1], v);
                let before = w.balls[0].v;
                w.contacts().unwrap();
                assert_eq!(before, w.balls[0].v);
            }
        }
        let mut w = pair();
        w.mass = 2.;
        w.balls[0].v[0] = 400.;
        w.contacts().unwrap();
        assert_eq!(w.balls.len(), 1);
    }
    #[test]
    fn mass_spin_and_reset() {
        let mut w = pair();
        w.balls[0].v = [30., 10.];
        w.balls[1].v = [10., 30.];
        w.contacts().unwrap();
        let a = &w.balls[0];
        assert_eq!(a.units, 2.);
        assert_eq!(a.p, [605.5, 350.]);
        assert_eq!(a.v, [20., 20.]);
        assert_eq!(a.spin, 110.);
        let r = a.radius;
        w.balls
            .push(Ball::new([605.5 + r + 5.5, 350.], [-10., -10.]));
        w.contacts().unwrap();
        let a = &w.balls[0];
        assert_eq!(a.units, 3.);
        assert_eq!(a.v, [10., 10.]);
        assert!((a.p[0] - 605.5 - (r + 5.5) / 3.).abs() < 1e-10);
        assert!((a.spin - (110. - 20. * (r + 5.5))).abs() < 1e-8);
        w.start(&[[100., 100.], [110., 100.]], 0.);
        assert!(
            w.balls
                .iter()
                .all(|b| b.units == 1. && b.spin == 0. && b.radius == 5.5)
        );
    }
    #[test]
    fn seam() {
        for k in 0..2 {
            let mut w = World::new(10);
            let mut a = [[50.; 2]; 2];
            a[0][k] = 2.;
            a[1][k] = [W, H][k] - 2.;
            w.start(&a, 0.);
            w.step();
            assert_eq!(w.balls.len(), 1);
            assert!(w.balls[0].p[k].abs() < 1e-8);
            w.start(&a, 0.);
            w.periodic = false;
            w.rate = 0.;
            w.step();
            assert_eq!(w.balls.len(), 2);
        }
    }
    #[test]
    fn swept() {
        for periodic in [false, true] {
            let mut w = pair();
            w.periodic = periodic;
            w.mass = 0.;
            w.balls[0].p[0] = if periodic { W - 40. } else { 600. };
            w.balls[1].p[0] = if periodic { 40. } else { 680. };
            w.balls[0].v[0] = 12000.;
            w.balls[1].v[0] = -12000.;
            w.step();
            assert_eq!(w.balls.len(), 2);
            assert!((w.balls[0].v[0] + 7200.).abs() < 1e-7);
            assert!((delta(w.balls[0].p, w.balls[1].p, periodic)[0] - 89.6).abs() < 1e-4);
        }
    }
    #[test]
    fn weighted_force() {
        let mut w = pair();
        w.balls[0].units = 3.;
        let mut out = [[0.; 4]; 2];
        derivative(
            &w.balls,
            &[[0.; 4], [100., 0., 0., 0.]],
            &mut out,
            false,
            2.,
            0.,
        )
        .unwrap();
        assert_eq!(out[0][2], 31.);
        assert_eq!(out[1][2], -93.);
    }
    #[test]
    fn sustained() {
        for periodic in [true, false] {
            let mut w = World::new(313);
            w.periodic = periodic;
            w.rate = 8.;
            let pts: Vec<_> = (0..72).map(|_| [W * w.rand(), H * w.rand()]).collect();
            w.start(&pts, 80.);
            let now = std::time::Instant::now();
            for _ in 0..14400 {
                w.step();
                for b in &w.balls {
                    assert!(b.p.iter().chain(&b.v).all(|x| x.is_finite()));
                }
                if periodic {
                    assert_eq!(w.balls.iter().map(|b| b.units).sum::<f64>(), 72.);
                }
            }
            println!(
                "120s periodic={periodic} balls={} wall={:.3}",
                w.balls.len(),
                now.elapsed().as_secs_f64()
            );
        }
    }
}

#[test]
fn switch_contact() {
    let mut w = World::new(3);
    assert!(w.merge);
    w.merge = false;
    w.start(&[[100., 100.], [111., 100.]], 0.);
    w.balls[0].v[0] = 10.;
    w.balls[1].v[0] = -10.;
    w.contacts().unwrap();
    assert_eq!(w.balls.len(), 2);
    assert_eq!(w.balls[0].v[0], -10.);
    assert_eq!(w.balls[1].v[0], 10.);
    for _ in 0..60 {
        w.step();
        assert_eq!(w.balls.len(), 2);
        assert!(w.balls[1].p[0] - w.balls[0].p[0] >= 11. - EPS);
    }
    w.merge = true;
    for _ in 0..30 {
        w.step()
    }
    assert_eq!(w.balls.len(), 1);
    w.merge = false;
    w.step();
    assert_eq!(w.balls[0].units, 2.);
    assert_eq!(w.ticks, 91);
    w.start(&[[0., 100.], [W - 11., 100.]], 0.);
    for _ in 0..120 {
        w.step();
        assert_eq!(w.balls.len(), 2);
    }
}
#[cfg(test)]
mod modes {
    use super::*;
    fn setup(merge: bool, elastic: bool) -> World {
        let mut w = World::new(54);
        w.start(&[[500., 300.], [511., 300.]], 0.);
        w.merge = merge;
        w.elastic = elastic;
        w
    }
    #[test]
    fn four_combinations() {
        for merge in [true, false] {
            for elastic in [true, false] {
                for speed in [50., 500.] {
                    let mut w = setup(merge, elastic);
                    w.balls[0].v[0] = speed;
                    w.contacts().unwrap();
                    if merge && speed == 50. {
                        assert_eq!(w.balls.len(), 1);
                        assert_eq!(w.balls[0].units, 2.);
                        continue;
                    }
                    assert_eq!(w.balls.len(), 2);
                    if elastic {
                        assert!(
                            (w.balls[1].v[0]
                                - w.balls[0].v[0]
                                - speed * if merge { 0.6 } else { 1. })
                            .abs()
                                < 1e-8
                        )
                    } else {
                        assert_eq!(w.balls[0].v[0], speed);
                        assert_eq!(w.balls[1].p, [511., 300.]);
                    }
                }
            }
        }
    }
    #[test]
    fn pass_without_impulse() {
        for merge in [true, false] {
            for periodic in [true, false] {
                let mut w = setup(merge, false);
                w.periodic = periodic;
                w.rate = 0.;
                let offset = if periodic { W - 30. } else { 550. };
                w.balls[0].p = [offset, 300.];
                w.balls[1].p = [(offset + 60.) % W, 305.];
                w.balls[0].v[0] = 1000.;
                w.balls[1].v[0] = -1000.;
                let mut inside = false;
                for _ in 0..8 {
                    w.step();
                    assert_eq!(w.balls.len(), 2);
                    let d = delta(w.balls[0].p, w.balls[1].p, periodic);
                    inside |= dot(d, d) < 121.;
                }
                assert!(inside);
                assert!(w.balls[0].v[0] > 900.);
                assert!(w.balls[0].v[1] > 0.);
                assert!(w.passing.is_empty());
                assert!(w.attempts < 1000);
            }
        }
    }
    #[test]
    fn switch_keeps_mass() {
        let mut w = setup(true, false);
        w.step();
        assert_eq!(w.balls.len(), 1);
        for (m, e) in [(false, false), (false, true), (true, true), (true, false)] {
            w.merge = m;
            w.elastic = e;
            w.step();
            assert_eq!(w.balls[0].units, 2.);
        }
        assert_eq!(w.ticks, 5);
    }
    #[test]
    fn newton_singularity_and_free_pass() {
        let mut w = setup(false, false);
        w.balls[0].p = w.balls[1].p;
        assert_eq!(w.attempt(), Err(Fault::Collision));
        assert_eq!(w.ticks, 0);
        w.mass = 0.;
        w.balls[0].v = [120., 0.];
        w.step();
        assert_eq!(w.balls.len(), 2);
        assert!((w.balls[0].p[0] - 512.).abs() < 1e-8);
    }
}
#[test]
fn deletion_between_attempts() {
    let mut w = World::new(16);
    w.elastic = false;
    w.merge = true;
    w.start(&[[300., 200.], [310., 202.], [700., 300.]], 0.);
    w.balls[0].v[0] = 8000.;
    assert_eq!(w.attempt(), Ok(false));
    assert!(!w.passing.is_empty());
    let t = w.partial;
    let id = w.balls[0].id;
    assert!(w.remove_ball(id));
    assert!(w.passing.is_empty() && w.buf.is_empty() && w.k.iter().all(Vec::is_empty));
    assert_eq!(w.partial, t);
    w.step();
    assert_eq!(w.ticks, 1);
    assert_eq!(w.balls.len(), 2);
    w.periodic = false;
    w.rate = 8.;
    while !w.balls.is_empty() {
        w.remove_ball(w.balls[0].id);
    }
    for _ in 0..120 {
        w.step()
    }
    assert!(!w.balls.is_empty());
}
#[test]
fn physical_custom_mass() {
    let mut w = World::new(1);
    w.set_global(2.);
    w.start_configured(
        &[[300., 320.], [311., 320.]],
        0.,
        &[Some((5., 0., 2.)), Some((3., 0., 2.))],
    );
    let mut out = [[0.; 4]; 2];
    derivative(
        &w.balls,
        &[[0.; 4], [100., 0., 0., 0.]],
        &mut out,
        false,
        w.mass,
        0.,
    )
    .unwrap();
    assert_eq!((out[0][2], out[1][2]), (46.5, -77.5));
    w.balls[0].v = [8., 0.];
    w.balls[1].v = [0., 8.];
    w.contacts().unwrap();
    let a = &w.balls[0];
    assert_eq!(a.mass_at(w.mass), 8.);
    assert_eq!(a.p, [304.125, 320.]);
    assert_eq!(a.v, [5., 3.]);
    w.set_global(4.);
    assert_eq!(w.balls[0].mass_at(w.mass), 16.);
    w.emit(0);
    assert_eq!(w.balls[1].mass_at(w.mass), 4.);
    w.merge = false;
    w.balls[0].p = [300., 300.];
    w.balls[1].p = [300. + w.balls[0].radius + 5.5, 300.];
    w.balls[0].v = [10., 0.];
    w.balls[1].v = [0., 0.];
    w.contacts().unwrap();
    assert!((w.balls[0].v[0] - 6.).abs() < 1e-9);
    assert!((w.balls[1].v[0] - 16.).abs() < 1e-9);
}
#[test]
fn five_equivalent() {
    let mut w = World::new(3);
    w.set_global(2.);
    w.start(&[[230., 210.]; 5], 0.);
    w.contacts().unwrap();
    assert_eq!(w.balls.len(), 1);
    let merged = &w.balls[0];
    let mut added = Ball::new(merged.p, merged.v);
    added.assign(2., 10.);
    assert_eq!(
        (merged.units, merged.radius, merged.mass_at(2.)),
        (added.units, added.radius, added.mass_at(2.))
    );
    w.balls.push(added);
    w.contacts().unwrap();
    assert_eq!(w.balls[0].units, 10.);
    assert_eq!(w.balls[0].radius, size_of_ball(10.));
    assert_eq!(w.balls[0].mass_at(2.), 20.);
}

#[path = "archive.rs"]
mod archive;
#[path = "many.rs"]
pub mod many;
