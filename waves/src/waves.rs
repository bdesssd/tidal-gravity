use super::*;
use std::collections::VecDeque;
pub const DT: f64 = 0.002;
pub const LIMIT: usize = 24;
const RETAIN: usize = 3001;
pub const G: f64 = 1200000.;
include!("contact.rs");
#[derive(Clone, Debug, PartialEq)]
pub struct Ball {
    pub tracked: bool,
    pub merged: bool,
    pub end: usize,
    pub x: f64,
    pub y: f64,
    pub u: f64,
    pub v: f64,
    pub m: f64,
    pub phase: f64,
    pub path: VecDeque<[f32; 2]>,
}
impl Ball {
    #[cfg(test)]
    pub fn outside_world(&self) -> bool {
        self.outside(1.)
    }
    pub fn outside(&self, area: f64) -> bool {
        const MARGIN: f64 = 240.;
        self.x.abs() > 240. * area + MARGIN || self.y.abs() > 144. * area + MARGIN
    }
    pub fn new(p: Vec2, v: Vec2, m: f64, phase: f64) -> Self {
        Self {
            tracked: false,
            merged: false,
            end: 0,
            x: p.x as f64,
            y: p.y as f64,
            u: v.x as f64,
            v: v.y as f64,
            m,
            phase,
            path: VecDeque::from([[p.x, p.y]]),
        }
    }
    pub fn pos(&self) -> Vec2 {
        vec2(self.x as f32, self.y as f32)
    }
    fn sample(&mut self) {
        if self.path.len() >= RETAIN {
            self.path.pop_back();
        }
        self.path.push_front([self.x as f32, self.y as f32]);
    }
    pub fn at(&self, age: f64) -> Vec2 {
        let f = age / DT;
        let i = (f.floor() as usize).min(self.path.len() - 1);
        let a = self.path[i];
        let b = self.path[(i + 1).min(self.path.len() - 1)];
        vec2(a[0], a[1]) + vec2(b[0] - a[0], b[1] - a[1]) * f.fract() as f32
    }
}
fn kick(b: &mut [Ball], h: f64, gm: f64) {
    if gm == 0. {
        return;
    }
    for i in 1..b.len() {
        let (left, right) = b.split_at_mut(i);
        let a = &mut right[0];
        for z in left {
            let dx = z.x - a.x;
            let dy = z.y - a.y;
            let r = (dx * dx + dy * dy).max(16.);
            let f = h * gm / (r * r.sqrt());
            a.u += dx * f * z.m;
            a.v += dy * f * z.m;
            z.u -= dx * f * a.m;
            z.v -= dy * f * a.m;
        }
    }
}
// The source sampling clock remains DT. Subdivide only the mechanical drift.
fn safe_step(b: &[Ball], left: f64, gm: f64) -> f64 {
    if gm == 0. || b.len() < 2 {
        return left;
    }
    let mut max_rate2 = 0f64;
    let mut tides = [0.; LIMIT];
    for (i, a) in b.iter().enumerate() {
        for (j, z) in b[..i].iter().enumerate() {
            let r2 = ((a.x - z.x).powi(2) + (a.y - z.y).powi(2)).max(16.);
            let speed2 = (a.u - z.u).powi(2) + (a.v - z.v).powi(2);
            let tidal = gm * (a.m + z.m) / (r2 * r2.sqrt());
            tides[i] += tidal;
            tides[j] += tidal;
            max_rate2 = max_rate2.max(tides[i]).max(tides[j]);
            max_rate2 = max_rate2.max(speed2 / r2);
        }
    }
    left.min((0.006 / max_rate2.sqrt()).max(DT / 1024.))
}
fn mechanical(b: &mut [Ball], dt: f64, gm: f64) {
    let mut left = dt.abs();
    while left > 1e-15 {
        let h = safe_step(b, left, gm).copysign(dt);
        kick(b, h * 0.5, gm);
        for a in &mut *b {
            a.move_by(h)
        }
        kick(b, h * 0.5, gm);
        left -= h.abs();
    }
}
#[cfg(test)]
pub fn step(b: &mut [Ball], h: f64) {
    mechanical(b, h, G);
    if h > 0. {
        for a in b {
            a.sample()
        }
    }
}
#[cfg(test)]
pub fn demo() -> Vec<Ball> {
    demo_scaled(1.)
}
pub fn demo_scaled(gravity: f64) -> Vec<Ball> {
    let mut b: Vec<_> = [-1., 1.]
        .into_iter()
        .map(|s| {
            Ball::new(
                vec2(s * 144., 0.),
                vec2(0., s * 32.27486),
                1.,
                if s > 0. { 0. } else { 180. },
            )
        })
        .collect();
    let mut old = b.clone();
    for _ in 1..RETAIN {
        mechanical(&mut old, -DT, G * gravity);
        for (a, z) in b.iter_mut().zip(&old) {
            a.path.push_back([z.x as f32, z.y as f32]);
        }
    }
    b
}
// Split time into intervals. An interval whose emission centers are all subsonic
// has nested circles, so one binary search suffices. Other intervals use bounding
// rectangles to reject empty ranges, then solve the linear-motion quadratic.
struct Node {
    lo: usize,
    hi: usize,
    min: [f32; 2],
    max: [f32; 2],
    nested: bool,
    kids: Option<Box<[Node; 2]>>,
}
impl Node {
    fn make(p: &VecDeque<[f32; 2]>, lo: usize, hi: usize, c: f32) -> Self {
        let (min, max, nested, kids) = if hi - lo <= 12 {
            let (mut min, mut max, mut nested) = (p[lo], p[lo], true);
            for i in lo + 1..=hi {
                let mut r = 0.;
                for k in 0..2 {
                    min[k] = min[k].min(p[i][k]);
                    max[k] = max[k].max(p[i][k]);
                    r += (p[i][k] - p[i - 1][k]).powi(2)
                }
                nested &= r < c * c
            }
            (min, max, nested, None)
        } else {
            let m = (lo + hi) / 2;
            let a = Self::make(p, lo, m, c);
            let b = Self::make(p, m, hi, c);
            let min = std::array::from_fn(|i| a.min[i].min(b.min[i]));
            let max = std::array::from_fn(|i| a.max[i].max(b.max[i]));
            let nested = a.nested && b.nested;
            (
                min,
                max,
                nested,
                if nested { None } else { Some(Box::new([a, b])) },
            )
        };
        Self {
            min,
            max,
            nested,
            kids,
            lo,
            hi,
        }
    }
    fn solve(&self, s: &Source, x: f32, y: f32, out: &mut [f32; 3]) {
        let p = &s.b.path;
        let c = s.c;
        let res = |i: usize| {
            let [a, b] = p[i];
            (x - a).powi(2) + (y - b).powi(2) - (i as f32 * c).powi(2)
        };
        let (mut l, mut h) = (self.lo, self.hi);
        if self.nested {
            if res(h) > 0. || (l != 0 && res(l) <= 0.) {
                return;
            }
            while h - l > 1 {
                let m = (l + h) / 2;
                if res(m) > 0. { l = m } else { h = m }
            }
            let distance = |i: usize| {
                let [a, b] = p[i];
                ((x - a).powi(2) + (y - b).powi(2)).sqrt() - i as f32 * c
            };
            let a = distance(l);
            let z = distance(h);
            s.add(l as f32 + (a / (a - z).max(1e-9)).clamp(0., 1.), out);
            return;
        }
        let (mut near, mut far) = (0., 0.);
        for (k, v) in [x, y].into_iter().enumerate() {
            near += (v - v.clamp(self.min[k], self.max[k])).powi(2);
            far += (v - self.min[k]).abs().max((v - self.max[k]).abs()).powi(2)
        }
        if near > (c * h as f32).powi(2) || far < (c * l as f32).powi(2) {
            return;
        }
        if let Some(k) = &self.kids {
            for a in k.iter() {
                a.solve(s, x, y, out)
            }
            return;
        }
        for i in l..h {
            let [a, b] = p[i];
            let u = p[i + 1][0] - a;
            let v = p[i + 1][1] - b;
            let aa = u * u + v * v - c * c;
            let bb = (a - x) * u + (b - y) * v - c * c * i as f32;
            let cc = res(i);
            let disc = bb * bb - aa * cc;
            if disc < 0. {
                continue;
            }
            let q = -bb - disc.sqrt().copysign(bb);
            for t in [q / aa, if disc > 0. { cc / q } else { f32::NAN }] {
                if t > 0. && t <= 1. {
                    s.add(i as f32 + t, out)
                }
            }
        }
    }
}
// Map the reference radius of 410 to half of our 480-unit viewport.
pub fn decay_at(distance: f32, enabled: bool) -> f32 {
    if !enabled {
        return 1.;
    }
    let r = distance * 410. / 240.;
    (-r / 250.).exp() / (1. + r / 50.).sqrt()
}
struct Source<'a> {
    decay: bool,
    b: &'a Ball,
    c: f32,
    angle: f32,
    rate: f32,
    tree: Node,
}
impl Source<'_> {
    fn add(&self, t: f32, out: &mut [f32; 3]) {
        let (s, c) = (self.angle - self.rate * t).sin_cos();
        let weight = decay_at(t * self.c, self.decay);
        out[0] += weight * c;
        out[1] += weight * s;
        out[2] += 1.;
    }
}
#[cfg(test)]
pub fn field(
    balls: &[Ball],
    speed: f64,
    freq: f64,
    time: f64,
    nx: usize,
    ny: usize,
) -> Vec<[f32; 3]> {
    sample(balls, speed, freq, time, nx, ny, false, None)
}
#[cfg(test)]
pub fn sample(
    balls: &[Ball],
    speed: f64,
    freq: f64,
    time: f64,
    nx: usize,
    ny: usize,
    decay: bool,
    cut: Option<(Vec2, Vec2)>,
) -> Vec<[f32; 3]> {
    grid(
        balls,
        &[],
        Vec2::ZERO,
        speed,
        freq,
        time,
        nx,
        ny,
        decay,
        cut,
    )
}
#[cfg(test)]
pub fn grid(
    balls: &[Ball],
    retired: &[Ball],
    camera: Vec2,
    speed: f64,
    freq: f64,
    time: f64,
    nx: usize,
    ny: usize,
    decay: bool,
    cut: Option<(Vec2, Vec2)>,
) -> Vec<[f32; 3]> {
    grid_in(
        1., balls, retired, camera, speed, freq, time, nx, ny, decay, cut,
    )
}
pub fn grid_in(
    span: f32,
    balls: &[Ball],
    retired: &[Ball],
    camera: Vec2,
    speed: f64,
    freq: f64,
    time: f64,
    nx: usize,
    ny: usize,
    decay: bool,
    cut: Option<(Vec2, Vec2)>,
) -> Vec<[f32; 3]> {
    let c = (speed * DT) as f32;
    let src: Vec<_> = balls
        .iter()
        .chain(retired)
        .filter(|b| b.path.len() > b.end + 1)
        .map(|b| Source {
            decay,
            b,
            c,
            angle: ((time * freq + b.phase / 360.).fract() * std::f64::consts::TAU) as f32,
            rate: (freq * DT * std::f64::consts::TAU) as f32,
            tree: Node::make(&b.path, b.end, b.path.len() - 1, c),
        })
        .collect();
    let mut data = vec![[0.; 3]; nx * ny];
    let parts = if src.len() >= 4 { 4 } else { 2 };
    let rows = ny.div_ceil(parts);
    std::thread::scope(|scope| {
        for (k, slice) in data.chunks_mut(rows * nx).enumerate() {
            let sources = &src;
            scope.spawn(move || {
                for (i, z) in slice.iter_mut().enumerate() {
                    let x = ((i % nx) as f32 * 480. / (nx - 1) as f32 - 240.) * span;
                    let (x, y) = if let Some((origin, axis)) = cut {
                        let a = origin + x * axis;
                        (a.x, a.y)
                    } else {
                        (
                            x,
                            ((k * rows + i / nx) as f32 * 288. / (ny - 1) as f32 - 144.) * span,
                        )
                    };
                    let (x, y) = if cut.is_none() {
                        (x + camera.x, y + camera.y)
                    } else {
                        (x, y)
                    };
                    for s in sources {
                        s.tree.solve(s, x, y, z)
                    }
                }
            });
        }
    });
    data
}
