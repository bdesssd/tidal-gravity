// Drift with continuous time-of-impact tests. Each substep uses the same effective G as the escape test.
impl Ball {
    pub fn radius(&self) -> f64 {
        5. * self.m.cbrt()
    }
    fn move_by(&mut self, dt: f64) {
        self.x += self.u * dt;
        self.y += self.v * dt;
    }
}
fn impact(a: &Ball, b: &Ball, left: f64) -> Option<f64> {
    let dx = b.x - a.x;
    let dy = b.y - a.y;
    let vx = b.u - a.u;
    let vy = b.v - a.v;
    let dot = dx * vx + dy * vy;
    let gap = dx * dx + dy * dy - (a.radius() + b.radius()).powi(2);
    if gap < -1e-8 {
        return Some(0.);
    }
    if dot >= 0. {
        return None;
    }
    let disc = dot * dot - gap * (vx * vx + vy * vy);
    if disc < 0. {
        return None;
    }
    let t = gap.max(0.) / (-dot + disc.sqrt());
    (t <= left).then_some(t)
}
#[cfg(test)]
pub fn dynamics(balls: &mut Vec<Ball>, old: &mut Vec<Ball>, elastic: bool, merge: bool) {
    advance_physics(balls, old, elastic, merge, 1.)
}
pub fn advance_physics(
    balls: &mut Vec<Ball>,
    old: &mut Vec<Ball>,
    elastic: bool,
    merge: bool,
    gravity: f64,
) {
    let gm = G * gravity;
    // Keep original samples on the global time axis. Entries before "end"
    // are padding only and never participate in emission or interpolation.
    if !elastic && !merge {
        mechanical(balls, DT, gm)
    } else {
        let mut remaining = DT;
        while remaining > 1e-15 {
            let h = safe_step(balls, remaining, gm);
            remaining -= h;
            kick(balls, h * 0.5, gm);
            let mut left = h;
            let mut skip = [[false; LIMIT]; LIMIT];
            for _ in 0..512 {
                let mut first = None;
                let mut when = left;
                for j in 1..balls.len() {
                    for i in 0..j {
                        if skip[i][j] {
                            continue;
                        }
                        if let Some(t) = impact(&balls[i], &balls[j], when) {
                            when = t;
                            first = Some((i, j));
                        }
                    }
                }
                let Some((i, j)) = first else { break };
                if when > 0. {
                    for b in balls.iter_mut() {
                        b.move_by(when)
                    }
                    left -= when;
                }
                let (l, r) = balls.split_at_mut(j);
                let a = &mut l[i];
                let b = &mut r[0];
                let x = b.x - a.x;
                let y = b.y - a.y;
                let d = x.hypot(y);
                let (nx, ny) = if d > 1e-12 { (x / d, y / d) } else { (1., 0.) };
                let u = b.u - a.u;
                let v = b.v - a.v;
                let dot = (nx * u + ny * v).min(0.);
                let m = a.m + b.m;
                let ra = a.m / m;
                let rb = b.m / m;
                let radius = a.radius() + b.radius();
                let impulse = -(if merge { 1.6 } else { 2. }) * dot;
                let after = (u + impulse * nx).powi(2) + (v + impulse * ny).powi(2);
                if merge && after < 2. * gm * m / radius {
                    // Child is a fresh emitter. Its first sample belongs to the next grid point.
                    let mut child = Ball::new(
                        Vec2::ZERO,
                        Vec2::ZERO,
                        m,
                        if a.m >= b.m { a.phase } else { b.phase },
                    );
                    child.path.clear();
                    child.merged = true;
                    child.tracked = a.tracked || b.tracked;
                    child.x = ra * a.x + rb * b.x;
                    child.y = ra * a.y + rb * b.y;
                    child.u = ra * a.u + rb * b.u;
                    child.v = ra * a.v + rb * b.v;
                    old.push(std::mem::replace(&mut balls[i], child));
                    old.push(balls.remove(j));
                    skip = [[false; LIMIT]; LIMIT];
                    continue;
                }
                if !elastic {
                    skip[i][j] = true;
                    continue;
                }
                let shift = (radius - d).max(0.) + 1e-7;
                a.x -= nx * shift * rb;
                a.y -= ny * shift * rb;
                b.x += nx * shift * ra;
                b.y += ny * shift * ra;
                a.u -= nx * impulse * rb;
                a.v -= ny * impulse * rb;
                b.u += nx * impulse * ra;
                b.v += ny * impulse * ra;
            }
            for b in balls.iter_mut() {
                b.move_by(left)
            }
            kick(balls, h * 0.5, gm);
        }
    }
    for b in balls.iter_mut() {
        b.sample()
    }
    old.retain_mut(|b| {
        if b.path.len() <= b.end + 1 {
            return false;
        }
        b.sample();
        b.end += 1;
        b.path.len() > b.end + 1
    });
}
