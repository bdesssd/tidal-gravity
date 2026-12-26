#![windows_subsystem = "windows"]
use eframe::egui::*;
use std::time::Instant;
const MINT: Color32 = Color32::from_rgb(98, 229, 218);
const PEACH: Color32 = Color32::from_rgb(255, 154, 113);
const WHITE: Color32 = Color32::from_rgb(241, 247, 255);
const DIM: Color32 = Color32::from_rgb(161, 179, 202);
const INK: Color32 = Color32::from_rgb(6, 12, 22);
const PANEL: Color32 = Color32::from_rgb(14, 22, 35);
fn label(s: impl Into<String>, n: f32, c: Color32) -> RichText {
    RichText::new(s).size(n).color(c)
}
fn button(ui: &mut Ui, s: &str, on: bool, w: f32) -> bool {
    ui.add_sized(
        [w, 36.],
        Button::new(label(s, 15., if on { MINT } else { WHITE }))
            .fill(if on {
                Color32::from_rgb(18, 59, 65)
            } else {
                Color32::from_rgb(29, 42, 59)
            })
            .stroke(Stroke::new(
                1f32,
                if on {
                    Color32::from_rgb(45, 126, 132)
                } else {
                    Color32::from_rgb(44, 60, 80)
                },
            ))
            .corner_radius(8),
    )
    .clicked()
}
mod waves;
use waves::*;
const GOLD: Color32 = Color32::from_rgb(255, 201, 95);
mod surface;
struct Wave {
    area: f32,
    zoom: f32,
    pan: Vec2,
    cut_pan: f32,
    panning: bool,
    gravity: f64,
    retired: Vec<Ball>,
    elastic: bool,
    merge: bool,
    camera: Vec2,
    picking: bool,
    suppress: bool,
    side: bool,
    decay: bool,
    balls: Vec<Ball>,
    layout: Vec<Ball>,
    edit: bool,
    run: bool,
    interfere: bool,
    alt: bool,
    phase: f64,
    m: f64,
    speed: f64,
    angle: f64,
    random: bool,
    c: f64,
    f: f64,
    tick: u64,
    frac: f64,
    playback: f64,
    last: Instant,
    seed: u64,
    drag: Option<(Vec2, Pos2)>,
    message: &'static str,
}
impl Wave {
    fn new() -> Self {
        Self {
            area: 1.,
            zoom: 1.,
            pan: Vec2::ZERO,
            cut_pan: 0.,
            panning: false,
            balls: vec![],
            gravity: 1.,
            retired: vec![],
            elastic: false,
            merge: false,
            camera: Vec2::ZERO,
            picking: false,
            suppress: false,
            layout: vec![],
            edit: true,
            run: false,
            interfere: true,
            side: false,
            decay: true,
            alt: false,
            phase: 0.,
            m: 1.,
            speed: 32.,
            angle: 0.,
            random: true,
            c: 200.,
            f: 3.1,
            tick: 0,
            frac: 0.,
            playback: 1.,
            last: Instant::now(),
            seed: 472139,
            drag: None,
            message: "",
        }
    }
    fn reset(&mut self) {
        self.retired.clear();
        self.balls = self.layout.clone();
        self.camera = Vec2::ZERO;
        self.zoom_at(1., Vec2::ZERO);
        self.panning = false;
        self.picking = false;
        self.edit = true;
        self.run = false;
        self.tick = 0;
        self.frac = 0.;
        self.drag = None;
        self.message = "";
    }
    fn toggle(&mut self) {
        if self.edit && self.balls.is_empty() {
            return;
        }
        self.edit = false;
        self.run = !self.run;
        self.last = Instant::now()
    }
    fn demo(&mut self) {
        self.layout = demo_scaled(self.gravity);
        self.reset();
        self.alt = true;
        self.c = 200.;
        self.f = 3.1;
        self.toggle()
    }
    fn time(&self) -> f64 {
        self.tick as f64 * DT
    }
    fn advance(&mut self, dt: f64) {
        if self.run {
            self.frac += dt.min(0.1) * 0.8 * self.playback;
            while self.frac + 1e-12 >= DT {
                advance_physics(
                    &mut self.balls,
                    &mut self.retired,
                    self.elastic,
                    self.merge,
                    self.gravity,
                );
                // Current position already belongs to this tick. Retired sources
                // start aging on the next tick, never in the camera's frame.
                for i in (0..self.balls.len()).rev() {
                    if self.balls[i].outside(self.area as f64) {
                        let mut b = self.balls.remove(i);
                        if b.tracked {
                            self.picking = false;
                            b.tracked = false;
                        }
                        self.retired.push(b);
                        if self.message == "已达 24 颗上限" {
                            self.message = "";
                        }
                    }
                }
                if self.balls.is_empty() {
                    self.picking = false;
                }
                self.tick += 1;
                self.frac -= DT;
            }
        }
    }
    fn add(&mut self, p: Vec2, d: Vec2) {
        if self.balls.len() >= LIMIT {
            self.message = "已达 24 颗上限";
            return;
        }
        if self
            .balls
            .iter()
            .any(|b| (b.pos() - p).length() < (b.radius() + 5. * self.m.cbrt()) as f32)
        {
            self.message = "请在空位放球";
            return;
        }
        self.seed = self.seed.wrapping_mul(6364136223846793005).wrapping_add(1);
        let angle = if d.length() > 2. {
            d.angle()
        } else if self.random {
            self.seed as f32 / u64::MAX as f32 * std::f32::consts::TAU
        } else {
            self.angle.to_radians() as f32
        };
        let phase = self.phase
            + if self.alt && self.balls.len() % 2 == 1 {
                180.
            } else {
                0.
            };
        let b = Ball::new(p, Vec2::angled(angle) * self.speed as f32, self.m, phase);
        if self.edit {
            self.layout.push(b.clone())
        }
        self.balls.push(b);
        self.message = "";
    }
    fn phases(&mut self, alt: bool) {
        self.alt = alt;
        for list in [&mut self.balls, &mut self.layout] {
            for (i, b) in list.iter_mut().enumerate() {
                b.phase = if alt && i % 2 == 1 { 180. } else { 0. }
            }
        }
        self.phase = 0.;
    }
    fn center(&self) -> Vec2 {
        self.camera + self.pan
    }
    fn span(&self) -> f32 {
        self.area / self.zoom
    }
    fn zoom_at(&mut self, z: f32, anchor: Vec2) {
        let next = z.clamp(1., 8.);
        let offset = anchor * (1. / self.zoom - 1. / next);
        let limit = vec2(240., 144.) * self.area * (1. - 1. / next);
        if self.side {
            self.cut_pan += offset.x;
        } else {
            self.pan += offset;
        }
        self.pan = self.pan.clamp(-limit, limit);
        self.cut_pan = self.cut_pan.clamp(-limit.x, limit.x);
        self.zoom = next;
    }
    fn region(&mut self, n: f32) {
        if !self.edit || self.area == n {
            return;
        }
        let f = n / self.area;
        for b in &mut self.layout {
            b.x *= f as f64;
            b.y *= f as f64;
            b.path.clear();
            b.path.push_front([b.x as f32, b.y as f32]);
        }
        self.area = n;
        self.reset();
    }
    fn draw_field(&self, p: &Painter, r: Rect, s: f32) {
        if !self.interfere {
            for b in self.balls.iter().chain(&self.retired) {
                let tau = self.time() * self.f + b.phase / 360.;
                let max = (b.path.len() - 1) as f64 * DT;
                for j in 0..=(max * self.f * 4.) as usize + 1 {
                    let k = (tau * 4.).floor() as i64 - j as i64;
                    let age = (tau - k as f64 / 4.) / self.f;
                    if age > max {
                        break;
                    }
                    if age < b.end as f64 * DT {
                        continue;
                    }
                    let at = r.center() + (b.at(age) - self.center()) * s;
                    let rad = (self.c * age) as f32 * s;
                    if rad > at.distance(r.center()) + r.size().length() * 0.5 {
                        continue;
                    }
                    let (color, width) = match k.rem_euclid(4) {
                        0 => (MINT, 1.2f32),
                        2 => (PEACH, 1.2),
                        _ => (WHITE.gamma_multiply(0.67), 0.9),
                    };
                    let fade = decay_at(rad / s, self.decay).sqrt();
                    p.circle_stroke(at, rad, Stroke::new(width, color.gamma_multiply(fade)));
                }
            }
            return;
        }
        let (nx, ny) = if self.balls.len() <= 6 {
            (241, 145)
        } else {
            (161, 97)
        };
        let data = grid_in(
            self.span(),
            &self.balls,
            &self.retired,
            self.center(),
            self.c,
            self.f,
            self.time(),
            nx,
            ny,
            self.decay,
            None,
        );
        let spacing = r.width() / (nx - 1) as f32;
        for y in 0..ny - 1 {
            for x in 0..nx - 1 {
                let i = y * nx + x;
                let a = [data[i], data[i + 1], data[i + 1 + nx], data[i + nx]];
                if a.iter().all(|v| v[2] == 0.) {
                    continue;
                }
                let xy = [vec2(0., 0.), vec2(1., 0.), vec2(1., 1.), vec2(0., 1.)];
                for k in 0..2 {
                    let mut prev: Option<(Pos2, f32)> = None;
                    for m in 0..4 {
                        let n = (m + 1) % 4;
                        if (a[m][k] < 0.) == (a[n][k] < 0.) || a[m][2] == 0. || a[n][2] == 0. {
                            continue;
                        }
                        let t = a[m][k] / (a[m][k] - a[n][k]);
                        let at = r.min
                            + (vec2(x as f32, y as f32) + xy[m] + (xy[n] - xy[m]) * t) * spacing;
                        let v = (a[m][1 - k] * (1. - t) + a[n][1 - k] * t)
                            / (a[m][2] * (1. - t) + a[n][2] * t).sqrt().max(1.);
                        if let Some((old, z)) = prev.take() {
                            let amp = (v + z) * 0.5;
                            let opacity =
                                amp.abs().min(1.).powf(0.66) * if k == 0 { 0.76 } else { 1. };
                            if opacity > 0.045 {
                                let col = if k == 0 {
                                    WHITE
                                } else if amp > 0. {
                                    MINT
                                } else {
                                    PEACH
                                };
                                p.line_segment(
                                    [old, at],
                                    Stroke::new(
                                        if k == 0 { 0.9f32 } else { 1.24f32 },
                                        col.gamma_multiply(opacity),
                                    ),
                                );
                            }
                        } else {
                            prev = Some((at, v))
                        }
                    }
                }
            }
        }
    }
    fn canvas(&mut self, ui: &mut Ui, space: Vec2) {
        let w = space.x.min(space.y / 0.6);
        let base = w / (480. * self.area);
        let (area, _) = ui.allocate_exact_size(space, Sense::hover());
        let r = Rect::from_center_size(area.center(), vec2(w, w * 0.6));
        #[cfg(test)]
        ui.ctx()
            .data_mut(|d| d.insert_temp(Id::new("wave_view"), r));
        let section = self.side && (!self.balls.is_empty() || !self.retired.is_empty());
        let (pos, dy, down, pressed, delta) = ui.input(|i| {
            (
                i.pointer.hover_pos(),
                i.raw_scroll_delta.y,
                i.pointer.secondary_down(),
                i.pointer.secondary_pressed(),
                i.pointer.delta(),
            )
        });
        if let Some(x) = pos.filter(|x| r.contains(*x)) {
            if pressed {
                self.panning = true;
                self.drag = None;
            }
            if dy != 0. && self.drag.is_none() {
                self.zoom_at(
                    self.zoom * (dy * 0.005).clamp(-1., 1.).exp(),
                    (x - r.center()) / base,
                );
                ui.ctx().request_repaint();
            }
        }
        let s = base * self.zoom;
        if !down {
            self.panning = false;
        }
        if self.panning && !pressed {
            if section {
                self.cut_pan -= delta.x / s;
            } else {
                self.pan -= delta / s;
            }
            self.zoom_at(self.zoom, Vec2::ZERO);
        }
        if self.picking && !self.side && !self.panning {
            self.drag = None;
            if ui.input(|i| i.pointer.primary_pressed()) {
                if let Some(pt) = ui
                    .input(|i| i.pointer.interact_pos())
                    .filter(|p| r.contains(*p))
                {
                    self.pick((pt - r.center()) / s);
                }
            }
        }
        if section {
            self.drag = None;
            self.draw_section(ui.painter().with_clip_rect(r), r);
            return;
        }
        let res = ui
            .interact(r, Id::new("plot"), Sense::click_and_drag())
            .on_hover_cursor(CursorIcon::Crosshair);
        let p = ui.painter().with_clip_rect(r);
        p.rect_filled(r, 10., INK);
        if let Some(pos) = ui.input(|i| i.pointer.interact_pos()) {
            if !self.picking
                && !self.panning
                && !self.suppress
                && res.hovered()
                && ui.input(|i| i.pointer.primary_pressed())
            {
                self.drag = Some(((pos - r.center()) / s + self.center(), pos))
            }
            if let Some((from, press)) = self.drag {
                let at = r.center() + (from - self.center()) * s;
                if press.distance(pos) > 4. {
                    p.arrow(at, pos - press, Stroke::new(1.6f32, MINT));
                }
                if ui.input(|i| i.pointer.primary_released()) {
                    self.add(
                        from,
                        if pos.distance(press) > 4. {
                            pos - press
                        } else {
                            Vec2::ZERO
                        },
                    );
                    self.drag = None
                }
            }
        }
        if !ui.input(|i| i.pointer.primary_down()) {
            self.drag = None
        }
        if self.balls.is_empty() && self.retired.is_empty() {
            for i in -10..=10 {
                for j in -6..=6 {
                    p.circle_filled(
                        r.center() + (vec2(i as f32, j as f32) * 22. * self.area - self.pan) * s,
                        1.,
                        Color32::from_rgb(27, 44, 59),
                    );
                }
            }
            let m = r.center();
            for rad in [16., 27.] {
                p.circle_stroke(
                    m - vec2(0., 40.),
                    rad,
                    Stroke::new(1f32, Color32::from_rgb(41, 109, 119)),
                );
            }
            p.circle_filled(m - vec2(0., 40.), 6., MINT);
            p.text(
                m + vec2(0., 15.),
                Align2::CENTER_CENTER,
                "点击画布，放下第一颗球",
                FontId::proportional(20.),
                WHITE,
            );
            p.text(
                m + vec2(0., 51.),
                Align2::CENTER_CENTER,
                "拖动指定方向，或载入双球示例",
                FontId::proportional(14.),
                DIM,
            );
        } else {
            self.draw_field(&p, r, s);
            for b in &self.balls {
                let at = r.center() + (b.pos() - self.center()) * s;
                if self.edit {
                    let d = vec2(b.u as f32, b.v as f32);
                    if d.length() > 0. {
                        p.arrow(
                            at,
                            d.normalized() * d.length().sqrt() * 4.,
                            Stroke::new(1.3f32, MINT),
                        );
                    }
                }
                if b.tracked {
                    p.circle_stroke(at, b.radius() as f32 * s + 5., Stroke::new(1.6f32, MINT));
                }
                p.circle_filled(
                    at,
                    b.radius() as f32 * s,
                    if b.merged { GOLD } else { WHITE },
                );
                p.circle_stroke(at, b.radius() as f32 * s, Stroke::new(1.2 * s, INK));
            }
        }
        p.rect_stroke(
            r,
            10.,
            Stroke::new(1f32, Color32::from_rgb(40, 56, 73)),
            StrokeKind::Inside,
        );
    }
    fn pick(&mut self, pos: Vec2) {
        self.suppress = true;
        let mut best = None;
        let mut dist = f32::MAX;
        for (i, b) in self.balls.iter().enumerate() {
            let v = b.pos() - self.center();
            let d = (pos - v).length();
            if d < dist && d < b.radius() as f32 + 5. {
                dist = d;
                best = Some(i)
            }
        }
        if let Some(i) = best {
            for (j, b) in self.balls.iter_mut().enumerate() {
                b.tracked = i == j;
            }
            self.picking = false;
            self.pan = Vec2::ZERO;
            self.cut_pan = 0.;
            self.message = "";
        }
    }
    fn follow(&mut self, dt: f32) -> bool {
        let goal = self
            .balls
            .iter()
            .find(|b| b.tracked)
            .map_or(Vec2::ZERO, |b| b.pos());
        let d = goal - self.camera;
        if d.length() < 0.03 {
            self.camera = goal;
            return false;
        }
        self.camera += d * (1. - (-dt.min(0.1) * (5. + d.length() / 30.).min(24.)).exp());
        true
    }
    fn panel(&mut self, ui: &mut Ui) {
        ui.label(label(
            format!(
                "模拟区域   {:.0} × {:.0}",
                480. * self.area,
                288. * self.area
            ),
            14.,
            WHITE,
        ));
        ui.add_enabled_ui(self.edit, |ui| {
            ui.horizontal(|ui| {
                for n in [1., 2., 4.] {
                    if button(ui, &format!("{n}×"), self.area == n, 62.) {
                        self.region(n);
                    }
                }
            });
        });
        ui.label(label("开场后锁定   /   右键拖动平移", 13., DIM));

        ui.horizontal(|ui| {
            if button(
                ui,
                if self.picking {
                    "取消选择"
                } else {
                    "选择跟随"
                },
                self.picking,
                99.,
            ) {
                self.picking = !self.picking;
                if self.picking && self.side {
                    self.side = false;
                }
                self.drag = None;
                self.message = "";
            }
            if button(ui, "固定视角", false, 99.) {
                self.picking = false;
                self.pan = Vec2::ZERO;
                self.cut_pan = 0.;
                for b in &mut self.balls {
                    b.tracked = false
                }
                self.message = "";
            }
        });
        ui.horizontal(|ui| {
            let _a = ui.checkbox(&mut self.elastic, label("弹性碰撞", 14., MINT));
            let _b = ui.checkbox(&mut self.merge, label("允许合球", 14., MINT));
            #[cfg(test)]
            ui.ctx().data_mut(|d| {
                d.insert_temp(Id::new("elastic"), _a.rect);
                d.insert_temp(Id::new("merge"), _b.rect);
            });
        });
        ui.separator();

        ui.spacing_mut().slider_width = ui.available_width() - 4.;
        ui.horizontal(|ui| {
            ui.label(label("全局引力", 15., WHITE));
            let _input = ui
                .add_sized(
                    [83., 24.],
                    DragValue::new(&mut self.gravity)
                        .speed(0.00001)
                        .range(0.0..=100.)
                        .fixed_decimals(5)
                        .update_while_editing(false),
                )
                .on_hover_text("点击数字输入倍数，回车确认");
            let _reset = ui
                .add_sized([42., 24.], Button::new(label("1×", 13., MINT)))
                .on_hover_text("恢复原引力");
            if _reset.clicked() {
                self.gravity = 1.;
            }
            #[cfg(test)]
            ui.ctx().data_mut(|d| {
                d.insert_temp(Id::new("gin"), _input.rect);
                d.insert_temp(Id::new("greset"), _reset.rect);
            });
        });
        if !self.gravity.is_finite() {
            self.gravity = 1.;
        }
        let mut position = if self.gravity < 0.001 {
            self.gravity * 1000.
        } else {
            self.gravity.log10() + 4.
        };
        let _slide = ui.add(
            Slider::new(&mut position, 0.0..=6.)
                .show_value(false)
                .smart_aim(false),
        );
        if _slide.changed() {
            let value = if position < 1. {
                position * 0.001
            } else {
                10f64.powf(position - 4.)
            };
            self.gravity = (value * 100000.).round() / 100000.;
        }
        #[cfg(test)]
        ui.ctx()
            .data_mut(|d| d.insert_temp(Id::new("gslide"), _slide.rect));
        ui.label(label("0 – 100 倍  ·  点击数值输入", 12., DIM));
        ui.separator();
        ui.horizontal(|ui| {
            ui.label(label("波场", 17., WHITE));
            ui.add_space(22.);
            let toggle = ui.checkbox(&mut self.interfere, label("波纹干涉", 15., MINT));
            ui.ctx()
                .data_mut(|d| d.insert_temp(Id::new("toggle"), toggle.rect));
        });
        let check = ui.checkbox(&mut self.decay, label("距离衰减", 15., MINT));
        ui.ctx()
            .data_mut(|d| d.insert_temp(Id::new("decay"), check.rect));
        ui.separator();
        ui.label(label("新球参数", 17., WHITE));
        ui.add_space(4.);
        slider(ui, "质量", &mut self.m, 0.1..=4., 0.1);
        slider(ui, "初速度", &mut self.speed, 0.0..=160., 1.);
        ui.checkbox(&mut self.random, label("随机方向", 14., DIM));
        if !self.random {
            slider(ui, "方向 °", &mut self.angle, 0.0..=360., 1.)
        }
        slider(ui, "初相位 °", &mut self.phase, 0.0..=360., 5.);
        ui.label(label(
            if self.alt {
                "偶数球额外偏移 180°"
            } else {
                "按当前初相位放球"
            },
            12.,
            DIM,
        ));
        ui.add_space(8.);
        ui.separator();
        ui.add_space(8.);
        ui.add_space(6.);
        ui.horizontal(|ui| {
            if button(ui, "同相", !self.alt, 95.) {
                self.phases(false)
            }
            if button(ui, "交替反相", self.alt, 100.) {
                self.phases(true)
            }
        });
        ui.add_space(6.);
        slider(ui, "波速", &mut self.c, 100.0..=400., 1.);
        slider(ui, "频率 Hz", &mut self.f, 0.5..=5., 0.1);
        ui.label(label(
            if self.interfere {
                "相位叠加，抵消处淡出"
            } else {
                "各自传播，交叉时互不影响"
            },
            13.,
            DIM,
        ));
    }
}
fn slider(ui: &mut Ui, name: &str, x: &mut f64, range: std::ops::RangeInclusive<f64>, inc: f64) {
    ui.horizontal(|ui| {
        ui.label(label(name, 14., DIM));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.label(label(format!("{:.1}", x), 14., WHITE));
        });
    });
    ui.add(Slider::new(x, range).step_by(inc).show_value(false));
    ui.add_space(4.);
}
impl eframe::App for Wave {
    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        self.draw(ctx)
    }
}
impl Wave {
    fn draw(&mut self, ctx: &Context) {
        let zoom = (ctx.screen_rect().width() * ctx.zoom_factor() / 980.).clamp(0.65, 1.);
        if (ctx.zoom_factor() - zoom).abs() > 0.01 {
            ctx.set_zoom_factor(zoom)
        }
        let now = Instant::now();
        self.suppress = false;
        let elapsed = (now - self.last).as_secs_f64();
        self.advance(elapsed);
        if self.follow(elapsed as f32) {
            ctx.request_repaint()
        }
        self.last = now;
        if !ctx.wants_keyboard_input() && ctx.input(|i| i.key_pressed(Key::Space)) {
            self.toggle()
        }
        CentralPanel::default()
            .frame(Frame::new().inner_margin(20).fill(PANEL))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    let (mark, _) = ui.allocate_exact_size(vec2(34., 38.), Sense::hover());
                    for rad in [6., 13.] {
                        ui.painter()
                            .circle_stroke(mark.center(), rad, Stroke::new(1.4f32, MINT));
                    }
                    ui.painter().circle_filled(mark.center(), 2., WHITE);
                    ui.label(label("潮汐 · 波纹", 23., WHITE));
                    ui.add_space(12.);
                    for (side, t) in [(false, "二维波纹"), (true, "侧视剖面")] {
                        if button(ui, t, self.side == side, 90.) {
                            self.side = side;
                            if side {
                                self.picking = false;
                            }
                            self.message = ""
                        }
                    }
                    if button(ui, "−", false, 32.) {
                        self.zoom_at(self.zoom / 1.25, Vec2::ZERO);
                    }
                    ui.label(label(format!("{:.2}×", self.zoom), 14., MINT));
                    if button(ui, "+", false, 32.) {
                        self.zoom_at(self.zoom * 1.25, Vec2::ZERO);
                    }
                    if button(ui, "全景", false, 54.) {
                        self.zoom_at(1., Vec2::ZERO);
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(label(
                            format!("{} 颗    {:.2} 秒", self.balls.len(), self.time()),
                            15.,
                            WHITE,
                        ));
                        if ui.available_width() < 290. {
                            return;
                        }
                        ui.add_space(22.);
                        if self.side {
                            ui.label(label("虚线为平衡面", 14., DIM));
                            return;
                        }
                        for (s, c) in [("波谷", PEACH), ("平衡位置", WHITE), ("波峰", MINT)]
                        {
                            ui.label(label(s, 14., DIM));
                            let (a, _) = ui.allocate_exact_size(vec2(23., 10.), Sense::hover());
                            ui.painter().line_segment(
                                [a.left_center(), a.right_center()],
                                Stroke::new(2f32, c),
                            );
                            ui.add_space(9.);
                        }
                    });
                });
                ui.add_space(12.);
                let a = ui.available_size();
                ui.horizontal_top(|ui| {
                    let w = a.x - 266.;
                    ui.allocate_ui_with_layout(vec2(w, a.y), Layout::top_down(Align::Min), |ui| {
                        self.canvas(ui, vec2(w, a.y - 84.));
                        ui.add_space(10.);
                        ui.horizontal(|ui| {
                            if button(
                                ui,
                                if self.edit {
                                    "开始模拟"
                                } else if self.run {
                                    "暂停"
                                } else {
                                    "继续"
                                },
                                true,
                                100.,
                            ) {
                                self.toggle()
                            }
                            ui.scope(|ui| {
                                ui.spacing_mut().slider_width = 128.;
                                ui.label(label(format!("速度 {:.2}×", self.playback), 14., MINT));
                                let _s = ui.add(
                                    Slider::new(&mut self.playback, 0.25..=4.)
                                        .show_value(false)
                                        .smart_aim(false),
                                );
                                #[cfg(test)]
                                ui.ctx()
                                    .data_mut(|d| d.insert_temp(Id::new("speed"), _s.rect));
                            });
                            if button(ui, "还原布局", false, 94.) {
                                self.reset()
                            }
                            if button(ui, "撤销", false, 68.) {
                                if self.edit {
                                    self.layout.pop();
                                    self.reset()
                                } else {
                                    self.message = "还原布局后可撤销布点"
                                }
                            }
                            if button(ui, "清空", false, 68.) {
                                self.layout.clear();
                                self.reset()
                            }
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if button(ui, "双球示例", false, 105.) {
                                    self.demo()
                                }
                            });
                        });
                        ui.add_space(5.);
                        ui.label(label(
                            if self.picking {
                                "点击要跟随的小球，选球不会加球"
                            } else if !self.message.is_empty() {
                                self.message
                            } else if self.side
                                && (!self.balls.is_empty() || !self.retired.is_empty())
                            {
                                "切回二维波纹可继续布点   /   空格暂停或继续"
                            } else if self.edit {
                                "点击放球  /  拖动指定方向  /  空格开始"
                            } else {
                                "点击或拖动添加新球  /  空格暂停或继续"
                            },
                            13.,
                            DIM,
                        ));
                    });
                    ui.add_space(8.);
                    Frame::new()
                        .fill(Color32::from_rgb(21, 32, 48))
                        .corner_radius(12)
                        .inner_margin(16)
                        .show(ui, |ui| {
                            ui.set_width(211.);
                            ui.with_layout(Layout::top_down(Align::Min), |ui| {
                                ScrollArea::vertical()
                                    .auto_shrink([false, false])
                                    .show(ui, |ui| self.panel(ui));
                            });
                        });
                });
            });
        if self.run {
            ctx.request_repaint()
        }
    }
}

fn flag(name: &str) -> bool {
    std::env::args().any(|a| a == name)
}
fn main() {
    if flag("--font-license") {
        println!("{}", include_str!("../assets/OFL.txt"));
        return;
    }
    let software = flag("--software");
    let ready = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let mark = ready.clone();
    let result = std::panic::catch_unwind(move || run(software, mark).map_err(|e| e.to_string()));
    if matches!(result, Ok(Ok(()))) {
        return;
    }
    if cfg!(windows) && !software && !ready.load(std::sync::atomic::Ordering::Acquire) {
        if let Ok(path) = std::env::current_exe() {
            if std::process::Command::new(path)
                .args(std::env::args_os().skip(1))
                .arg("--software")
                .spawn()
                .is_ok()
            {
                return;
            }
        }
    }
    eprintln!("Tidal graphics error: {result:?}");
    std::process::exit(1)
}
fn run(software: bool, ready: std::sync::Arc<std::sync::atomic::AtomicBool>) -> eframe::Result {
    let mut config = eframe::egui_wgpu::WgpuConfiguration::default();
    if let eframe::egui_wgpu::WgpuSetup::CreateNew(setup) = &mut config.wgpu_setup {
        setup.instance_descriptor.backends = if cfg!(windows) {
            wgpu::Backends::DX12
        } else {
            wgpu::Backends::METAL
        };
        if cfg!(windows) {
            setup.native_adapter_selector = Some(std::sync::Arc::new(move |adapters, surface| {
                adapters
                    .iter()
                    .filter(|a| surface.is_none_or(|s| a.is_surface_supported(s)))
                    .filter(|a| !software || a.get_info().device_type == wgpu::DeviceType::Cpu)
                    .min_by_key(|a| match a.get_info().device_type {
                        wgpu::DeviceType::DiscreteGpu => 0,
                        wgpu::DeviceType::IntegratedGpu => 1,
                        wgpu::DeviceType::Cpu => 3,
                        _ => 2,
                    })
                    .cloned()
                    .ok_or_else(|| "No compatible DX12 adapter".into())
            }));
        }
    }

    let options = eframe::NativeOptions {
        wgpu_options: config,
        viewport: ViewportBuilder::default()
            .with_inner_size(if flag("--compact") {
                [720., 460.]
            } else {
                [1250., 766.]
            })
            .with_min_inner_size([760., 500.]),
        ..Default::default()
    };
    eframe::run_native(
        "潮汐 · 波纹",
        options,
        Box::new(move |cc| {
            let mut fonts = FontDefinitions::default();

            fonts.font_data.insert(
                "tidal-cn".into(),
                FontData::from_static(include_bytes!("../assets/TidalHan.ttf")).into(),
            );
            fonts
                .families
                .get_mut(&FontFamily::Proportional)
                .unwrap()
                .push("tidal-cn".into());
            cc.egui_ctx.set_fonts(fonts);
            if let Some(rs) = &cc.wgpu_render_state {
                let info = rs.adapter.get_info();
                let title = format!(
                    "潮汐 · 波纹自由缩放版   |   {:?} · {}",
                    info.backend, info.name
                );
                cc.egui_ctx.send_viewport_cmd(ViewportCommand::Title(title));
            }
            ready.store(true, std::sync::atomic::Ordering::Release);

            let mut style = (*cc.egui_ctx.style()).clone();
            style.visuals = Visuals::dark();
            style.visuals.selection.bg_fill = MINT;
            style.spacing.item_spacing = vec2(8., 6.);
            cc.egui_ctx.set_style(style);
            let mut w = Wave::new();
            if flag("--demo") {
                w.demo()
            }
            if flag("--rings") {
                w.interfere = false
            }
            if flag("--side") {
                w.side = true
            }
            if flag("--uniform") {
                w.decay = false
            }
            Ok(Box::new(w))
        }),
    )
}
#[cfg(test)]
mod tests;
