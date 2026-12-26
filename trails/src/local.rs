impl Ball {
    fn record(&mut self,t:f64,p:V,keep:bool,dense:bool){
        let q = &mut self.trail;
        while q
            .front()
            .is_some_and(|a| t - a.0 > TRAIL_BUFFER + 1e-9)
        {
            let (time,point)=q.pop_front().unwrap();
if keep{
let old=&mut self.older;
// Once outside the fine window, cap sampling at 12.5 Hz and simplify straight spans.
if dense {old.push_back((time,point));}else if old.back().is_none_or(|v|time-v.0>=0.08){
if old.len()>1{
let (s,a)=old[old.len()-2];let (u,b)=old[old.len()-1];
if time-s<=0.34 && (0..2).all(|k|(a[k]+(point[k]-a[k])*(u-s)/(time-s)-b[k]).abs()<0.1){old.pop_back();}
}
old.push_back((time,point));
}
while old.get(1).is_some_and(|x|x.0<t-1000.){old.pop_front();}
}
        }
        if !dense && q.len() >= 2 {
            let (s, a) = q[q.len() - 2];
            let (u, b) = q[q.len() - 1];
            // Preserve close turns and bound the temporal gap even on straight paths.
            if t - s <= 1. / 30. + 1e-10
                && (0..2).all(|i| (a[i] + (p[i] - a[i]) * (u - s) / (t - s) - b[i]).abs() < 0.002)
            {
                q.pop_back();
            }
        }
        q.push_back((t, p))
    }
}
struct Field {
    pair: [usize; 2],
    m: Vec<f64>,
    start: Vec<State>,
    end: Vec<State>,
    origin: Vec<V>,
}
impl Field {
    fn sample(&self, x: &[Ball], links: &mut u64) -> Vec<State> {
        let mut y = vec![[0.; 4]; x.len()];
        for i in 1..x.len() {
            if self.pair.contains(&i) {
                continue;
            }
            for j in 0..i {
                if self.pair.contains(&j) {
                    continue;
                }
                *links += 1;
                let d = x[j].p[0] - x[i].p[0];
                let e = x[j].p[1] - x[i].p[1];
                let u = x[j].v[0] - x[i].v[0];
                let v = x[j].v[1] - x[i].v[1];
                let r = d * d + e * e;
                let f = G / (r * r.sqrt());
                let k = 3. * (d * u + e * v) / r;
                for (l, b) in [d, e, u - k * d, v - k * e].into_iter().enumerate() {
                    y[i][l] += f * self.m[j] * b;
                    y[j][l] -= f * self.m[i] * b;
                }
            }
        }
        y
    }
    fn accel(&self, i: usize, t: f64, k: usize) -> f64 {
        let s = t / DT;
        let z = 1. - s;
        z * z * ((1. + 2. * s) * self.start[i][k] + t * self.start[i][k + 2])
            + s * s * ((1. + 2. * z) * self.end[i][k] - z * DT * self.end[i][k + 2])
    }
    fn valid(&self, x: &[Ball], t: f64, links: &mut u64) -> bool {
        self.sample(x, links)
            .iter()
            .enumerate()
            .all(|(i, a)| (0..2).all(|k| (a[k] - self.accel(i, t, k)).abs() * DT < 1e-7))
    }
    fn apply(&self, x: &[State], y: &mut [State], t: f64, h: f64) -> Result<bool, Fault> {
        for (i, a) in x.iter().enumerate() {
            if !self.pair.contains(&i)
                && (0..2).any(|k| (a[k] - self.origin[i][k]).abs() > 3. || a[k + 2].abs() > 360.)
            {
                return Err(Fault::Invalid);
            }
            y[i] = [a[2], a[3], self.accel(i, t, 0), self.accel(i, t, 1)];
        }
        for i in self.pair {
            for j in 0..x.len() {
                if i == j || (i == self.pair[1] && j == self.pair[0]) {
                    continue;
                }
                let d = x[j][0] - x[i][0];
                let e = x[j][1] - x[i][1];
                let r = d * d + e * e;
                if r == 0. || (!self.pair.contains(&j) && r < 2500.) {
                    return Err(Fault::Invalid);
                }
                let f = G / (r * r.sqrt());
                if h > 0.
                    && (((x[j][2] - x[i][2]).powi(2) + (x[j][3] - x[i][3]).powi(2)) * h * h
                        > 0.0625 * r
                        || f * h * h * (self.m[i] + self.m[j]) > 0.04)
                {
                    return Ok(false);
                }
                for (k, w) in [d, e].into_iter().enumerate() {
                    y[i][k + 2] += f * self.m[j] * w;
                    y[j][k + 2] -= f * self.m[i] * w;
                }
            }
        }
        Ok(true)
    }
}
impl World {
    fn local_tick(&mut self) -> bool {
        let n = self.balls.len();
        if self.periodic
            || self.merge
            || self.elastic
            || !(12..=160).contains(&n)
            || self.field.is_some()
        {
            return false;
        }
        let mut pair = None;
        for (i, b) in self.balls.iter().enumerate() {
            for (j, a) in self.balls[..i].iter().enumerate() {
                let r = (a.p[0] - b.p[0]).powi(2) + (a.p[1] - b.p[1]).powi(2);
                if r < 32. * 32. {
                    if pair.is_some() || r > 144. {
                        return false;
                    }
                    pair = Some([i, j]);
                }
            }
        }
        let Some(pair) = pair else { return false };
        let mut w = Self::new(1);
        w.area=self.area;w.started=true;
        w.periodic = false;
        w.elastic = false;
        w.merge = false;
        w.mass = self.mass;
        w.next = self.next;
        w.ticks = self.ticks;
        w.balls = self
            .balls
            .iter()
            .map(|b| Ball {
                id: b.id,launch:None,carry:[0.;4],
                p: b.p,
                v: b.v,
                units: b.units,
                exact: b.exact,
                radius: b.radius,
                spin: b.spin,
                older:VecDeque::new(),trail: VecDeque::new(),
            })
            .collect();
        let mut f = Field {
            pair,
            m: self.balls.iter().map(|b| b.mass_at(self.mass)).collect(),
            origin: self.balls.iter().map(|b| b.p).collect(),
            start: vec![],
            end: vec![],
        };
        f.start = f.sample(&w.balls, &mut self.links);
        f.end = f.start.clone();
        let x: Vec<_> = w
            .balls
            .iter()
            .map(|b| [b.p[0], b.p[1], b.v[0], b.v[1]])
            .collect();
        let mut a = vec![[0.; 4]; n];
        self.links += (2 * n - 3) as u64;
        if f.apply(&x, &mut a, 0., 0.).is_err() {
            return false;
        }
        for (i, b) in w.balls.iter_mut().enumerate() {
            for k in 0..2 {
                b.p[k] += DT * (b.v[k] + 0.5 * DT * a[i][k + 2]);
                b.v[k] += DT * a[i][k + 2];
            }
        }
        f.end = f.sample(&w.balls, &mut self.links);
        for (b, o) in w.balls.iter_mut().zip(&self.balls) {
            b.p = o.p;
            b.v = o.v; b.carry=[0.;4];
        }
        w.field = Some(f);
        // Nothing reaches live state until the midpoint and endpoint pass direct-sum checks.
        let mut mid = false;
        for _ in 0..192 {
            if !mid {
                w.next = w.next.min(DT * 0.5 - w.partial);
            }
            let result = w.attempt();
            self.links += w.links;
            w.links = 0;
            match result {
                Err(_) => return false,
                Ok(false) => {
                    if !mid && w.partial >= DT * 0.5 - 1e-14 {
                        if !w
                            .field
                            .as_ref()
                            .unwrap()
                            .valid(&w.balls, w.partial, &mut self.links)
                        {
                            return false;
                        }
                        mid = true;
                    }
                }
                Ok(true) => {
                    if !mid
                        || w.balls.len() != n
                        || !w
                            .field
                            .as_ref()
                            .unwrap()
                            .valid(&w.balls, DT, &mut self.links)
                    {
                        return false;
                    }
                    self.attempts += w.attempts;
                    self.local += w.attempts;
                    self.min_h = self.min_h.min(w.min_h);
                    self.next = w.next;
                    for (b, o) in self.balls.iter_mut().zip(w.balls) {
                        for (t, p) in o.trail {
                            b.record(t,p,false,false)
                        }
                        b.p = o.p;
                        b.v = o.v; b.carry=[0.;4];
                    }
                    self.started = false;
                    self.ticks += 1;
                    return true;
                }
            }
        }
        false
    }
}


