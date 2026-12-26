#![allow(dead_code)]
mod baseline;
mod physics;
use std::time::Instant;
macro_rules! experiment {
    ($name:ident,$engine:ident) => {
        mod $name {
            use super::$engine::*;
            fn setup(w: &mut World, e: f64, t: f64, u: f64) {
                let a = 20f64;
                let k = (a.powi(3) / (2. * G)).sqrt();
                let mut h = -3f64;
                for _ in 0..16 {
                    h -= (k * (e * h.sinh() - h) + t) / (k * (e * h.cosh() - 1.));
                }
                let q = (e * e - 1.).sqrt();
                let f = a / 2. / (k * (e * h.cosh() - 1.));
                w.periodic = false;
                w.elastic = false;
                w.merge = false;
                w.mass = 1.;
                w.rate = 0.;
                w.start(&[[0.; 2]; 2], 0.);
                for (b, d) in w.balls.iter_mut().zip([1., -1.]) {
                    b.p = [
                        640. + d * a / 2. * (e - h.cosh()),
                        360. - u * t + d * a / 2. * q * h.sinh(),
                    ];
                    b.v = [-d * f * h.sinh(), u + d * f * q * h.cosh()];
                }
            }
            pub fn scene(n: usize) -> World {
                let mut w = World::new(2);
                setup(&mut w, 1.06, if n == 2 { 0.85 } else { 0.05 }, 32.);
                if n == 100 {
                    let mut ext = World::new(4);
                    ext.start(&[[0.; 2]; 98], 0.);
                    for (i, mut b) in ext.balls.drain(..).enumerate() {
                        b.p = [
                            40. + (i % 7) as f64 * 60. + 840. * (i / 49) as f64,
                            60. + ((i / 7) % 7) as f64 * 100.,
                        ];
                        w.balls.push(b);
                    }
                }
                w
            }
            pub fn step(w: &mut World) {
                while !w.attempt().unwrap() {}
            }
            pub fn run() -> (u128, Vec<[f64; 4]>, World) {
                let mut w = scene(100);
                let mut path = Vec::with_capacity(1200);
                let t = super::Instant::now();
                for _ in 0..12 {
                    step(&mut w);
                    for b in &w.balls {
                        path.push([b.p[0], b.p[1], b.v[0], b.v[1]])
                    }
                }
                (t.elapsed().as_nanos(), path, w)
            }
        }
    };
}
experiment!(old, baseline);
experiment!(new, physics);
fn main() {
    let mut a = old::scene(2);
    let mut b = new::scene(2);
    for _ in 0..144 {
        old::step(&mut a);
        new::step(&mut b)
    }
    let mut s = String::new();
    for i in 0..2 {
        for (j, p) in a.balls[i].trail.iter().enumerate() {
            s += &format!("0 {i} {} {} {}\n", j as f64 / 30., p[0] - 640., p[1] - 360.);
        }
        for (t, p) in &b.balls[i].trail {
            s += &format!("1 {i} {t} {} {}\n", p[0] - 640., p[1] - 360.);
        }
    }
    std::fs::write("trails.txt", s).unwrap();
    let mut times = [Vec::new(), Vec::new()];
    for i in 0..31 {
        let (x, p, o) = old::run();
        let (y, q, w) = new::run();
        times[0].push(x);
        times[1].push(y);
        if i == 0 {
            println!(
                "old attempts {} stages {} min_h {} new attempts {} local {} full stages {} local links {} min_h {}",
                o.attempts, o.full, o.min_h, w.attempts, w.local, w.full, w.links, w.min_h
            );
            for k in [0, 2] {
                for pair in [true, false] {
                    let mut max: f64 = 0.;
                    for (j, (a, b)) in p.iter().zip(&q).enumerate() {
                        if (j % 100 < 2) == pair {
                            max = max.max((a[k] - b[k]).hypot(a[k + 1] - b[k + 1]));
                        }
                    }
                    println!("k={k} pair={pair} max={max:e}");
                    assert!(max < 1e-4)
                }
            }
            assert!(w.local > 0);
        }
    }
    for t in &mut times {
        t.sort();
        println!("median {:.4} ms", t[15] as f64 / 1e6)
    }
    for mode in 0..5 {
        let mut w = new::scene(100);
        match mode {
            0 => w.periodic = true,
            1 => w.elastic = true,
            2 => w.merge = true,
            3 => w.balls[3].p = [70., 60.],
            _ => w.balls[3].v = [700., 0.],
        }
        for _ in 0..9 {
            new::step(&mut w);
        }
        println!("fallback {mode} local {}", w.local);
        assert_eq!(w.local, 0);
    }

    let mut w = new::scene(100);
    w.balls[3].p = [42., 60.];
    let fault = (0..10000).find_map(|_| w.attempt().err());
    println!("singular {:?}", fault);
    assert_eq!(fault, Some(physics::Fault::Exhausted));
    assert_eq!(w.local, 0);
}
