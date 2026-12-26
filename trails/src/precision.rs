// Gragg's smoothed modified midpoint on even meshes. Extrapolate
// increments (not absolute coordinates) in squared substep size.
impl World {
    fn extrapolate(&mut self, h: f64) -> Result<f64, Fault> {
        let dims = self.dims();
        let n = self.balls.len();
        let levels = if self.precision == 1 { 4 } else { 6 };
        let tol = if levels == 4 { 2e-10 } else { 2e-13 };
        let [base, first, prev, cur, rhs, sum, correction] = &mut self.k;
        for (x, b) in base.iter_mut().zip(&self.balls) {
            *x = [b.p[0], b.p[1], b.v[0], b.v[1]]
        }
        self.full += 1;
        if !derivative_in(dims, &self.balls, base, first, self.periodic, self.mass, h)? {
            return Ok(1e12);
        }
        let mut error = 0f64;
        for i in 0..levels {
            let steps = 2 * (i + 1);
            let dt = h / steps as f64;
            prev.fill([0.; 4]);
            for (c, f) in cur.iter_mut().zip(first.iter()) {
                *c = f.map(|v| v * dt)
            }
            let row = &mut self.table[i];
            row.resize(n, [0.; 4]);
            for j in 1..=steps {
                for q in 0..n {
                    for d in 0..4 {
                        self.buf[q][d] = base[q][d] + cur[q][d];
                    }
                }
                self.full += 1;
                match derivative_in(
                    dims,
                    &self.balls,
                    &self.buf,
                    rhs,
                    self.periodic,
                    self.mass,
                    0.,
                ) {
                    Ok(true) => {}
                    _ => return Ok(1e12),
                }
                if j < steps {
                    for q in 0..n {
                        for d in 0..4 {
                            prev[q][d] += 2. * dt * rhs[q][d];
                        }
                    }
                    std::mem::swap(prev, cur);
                } else {
                    for q in 0..n {
                        for d in 0..4 {
                            row[q][d] = 0.5 * (prev[q][d] + cur[q][d] + dt * rhs[q][d]);
                        }
                    }
                }
            }
            // table[j] represents the extrapolation for meshes j through i.
            for j in (0..i).rev() {
                let factor = 1. / (((i + 1) as f64 / (j + 1) as f64).powi(2) - 1.);
                let (lo, hi) = self.table.split_at_mut(j + 1);
                for q in 0..n {
                    for d in 0..4 {
                        let b = hi[0][q][d];
                        let diff = (b - lo[j][q][d]) * factor;
                        lo[j][q][d] = b + diff;
                        if i + 1 == levels && j == 0 {
                            let scale = if d < 2 {
                                1. + b.abs()
                            } else {
                                10. + base[q][d].abs().max(b.abs())
                            };
                            if !diff.is_finite() {
                                return Err(Fault::Invalid);
                            }
                            error = error.max(diff.abs() / (tol * scale));
                        }
                    }
                }
            }
        }
        for q in 0..n {
            for d in 0..4 {
                let y = self.table[0][q][d] + self.balls[q].carry[d];
                let a = base[q][d];
                let t = a + y;
                if !t.is_finite() {
                    return Err(Fault::Invalid);
                }
                sum[q][d] = t;
                correction[q][d] = if a.abs() >= y.abs() {
                    (a - t) + y
                } else {
                    (y - t) + a
                };
            }
        }
        self.buf.copy_from_slice(sum);
        Ok(error)
    }
    fn totals(&self) -> Option<[f64; 5]> {
        let (mut k, mut u, mut px, mut py, mut scale) = (0., 0., 0., 0., 0.);
        for (i, a) in self.balls.iter().enumerate() {
            let m = a.mass_at(self.mass);
            k += 0.5 * m * dot(a.v, a.v);
            px += m * a.v[0];
            py += m * a.v[1];
            scale += m * a.v[0].hypot(a.v[1]);
            for b in &self.balls[..i] {
                let d = self.distance_vec(a.p, b.p);
                let pair = G * m * b.mass_at(self.mass);
                if pair > 0. {
                    u += pair / d[0].hypot(d[1]);
                }
            }
        }
        (k + u > 0. && (k + u).is_finite()).then_some([
            k - u,
            px,
            py,
            k + u,
            scale.max(
                (2. * u * self.balls.iter().map(|b| b.mass_at(self.mass)).sum::<f64>()).sqrt(),
            ),
        ])
    }
    pub fn monitor(&mut self) -> Option<(f64, f64, f64)> {
        let time = self.ticks as f64 * DT + self.partial;
        let now = self.totals()?;
        let (t, s) = *self.reference.get_or_insert((time, now));
        Some((
            (now[0] - s[0]).abs() / s[3],
            (now[1] - s[1]).hypot(now[2] - s[2]) / s[4],
            time - t,
        ))
    }
}
#[cfg(test)]
#[test]
fn precision_benchmark() {
    for mode in 0..3 {
        let mut w = World::new(1);
        w.precision = mode;
        w.periodic = false;
        w.rate = 0.;
        w.merge = false;
        w.elastic = false;
        w.start(&[[545., 360.], [735., 360.]], 0.);
        let omega = (2. * G / 1e6).sqrt();
        let e = 0.9f64;
        let v = 50. * omega * ((1. - e) / (1. + e)).sqrt();
        w.balls[0].v[1] = v;
        w.balls[1].v[1] = -v;
        w.monitor();
        let start = std::time::Instant::now();
        let mut peak = 0f64;
        let mut energy = 0f64;
        let mut momentum = 0f64;
        for i in 1..=120000 {
            w.step();
            if i == 1 {
                assert_eq!(w.full, [7, 21, 43][mode]);
            }
            if i % 12 == 0 {
                let m = i as f64 * DT * omega;
                let mut u = m;
                for _ in 0..12 {
                    u -= (u + e * u.sin() - m) / (1. + e * u.cos());
                }
                let err = (w.balls[0].p[0] - 640. + 50. * (u.cos() + e))
                    .hypot(w.balls[0].p[1] - 360. - 50. * (1. - e * e).sqrt() * u.sin());
                peak = peak.max(err);
                let (a, b, _) = w.monitor().unwrap();
                energy = energy.max(a);
                momentum = momentum.max(b);
            }
        }
        println!("orbit mode={mode} elapsed={:?} peak={peak:e} energy={energy:e} momentum={momentum:e} calls={} min_h={:e}",start.elapsed(),w.full,w.min_h);
        assert!(peak < [0.5, 0.001, 0.00001][mode]);
        w.start(&[[600., 359.], [680., 361.]], 0.);
        w.balls[0].v[0] = 2000.;
        w.balls[1].v[0] = -2000.;
        w.monitor();
        for _ in 0..6 {
            w.step();
        }
        let err = w.monitor().unwrap().0;
        println!("encounter mode={mode} drift={err:e} min_h={:e}", w.min_h);
        assert!(err < 1e-6 && w.min_h < 0.001);
    }
}
#[cfg(test)]
#[test]
fn precision_events() {
    for mode in 0..3 {
        for merge in [true, false] {
            let mut w = World::new(11);
            w.precision = mode;
            w.merge = merge;
            w.start(&[[490., 300.], [510., 300.]], 0.);
            w.balls[0].v[0] = 15.;
            w.balls[1].v[0] = -15.;
            w.monitor();
            for _ in 0..30 {
                w.step();
                if w.reference.is_none() {
                    break;
                }
            }
            assert!(w.reference.is_none());
            assert_eq!(w.balls.len(), if merge { 1 } else { 2 });
            if !merge {
                assert!(w.balls[0].v[0] < 0.);
                w.monitor();
                w.set_global(2.);
                assert!(w.reference.is_none());
                w.monitor();
                w.add_at([600., 300.], 1.);
                assert!(w.reference.is_none());
                w.monitor();
                w.remove_ball(w.balls[0].id);
                assert!(w.reference.is_none());
            }
        }
    }
}

#[cfg(test)]
#[test]
fn area_forces() {
    for mode in 0..3 {
        for n in [1, 2, 4] {
            let mut w = World::new(7);
            w.area = n;
            w.precision = mode;
            w.rate = 0.;
            let [x, y] = w.dims();
            w.start(&[[10., 34.], [x - 10., 34.]], 0.);
            w.step();
            assert!((w.balls[0].v[0] + 3.23).abs() < 0.01);
            w.start(&[[x - 0.1, 34.]], 0.);
            w.balls[0].v[0] = 24.;
            w.step();
            assert!((w.balls[0].p[0] - 0.1).abs() < 1e-8);
            w.periodic = false;
            w.start(&[[x + 429., y + 429.]], 0.);
            w.step();
            assert_eq!(w.balls.len(), 1);
            w.balls[0].v[0] = 200.;
            w.step();
            assert!(w.balls.is_empty());
            for side in 0..4 {
                w.emit(side);
            }
            assert_eq!(w.balls[1].p[0], x);
            assert_eq!(w.balls[3].p[1], y);
        }
    }
}
