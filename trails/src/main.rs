#![windows_subsystem = "windows"]
#[allow(dead_code)]
mod engine;
mod mp;
mod physics;
#[allow(dead_code)]
mod session;
use eframe::egui::*;
use engine::*;
use physics::*;
use std::time::{Instant, SystemTime, UNIX_EPOCH};
const BG: Color32 = Color32::from_rgb(12, 17, 25);
const PANEL: Color32 = Color32::from_rgb(21, 29, 41);
const LINE: Color32 = Color32::from_rgb(42, 56, 73);
const DIM: Color32 = Color32::from_rgb(150, 171, 191);
const ICE: Color32 = Color32::from_rgb(229, 241, 249);
const MINT: Color32 = Color32::from_rgb(103, 231, 208);
const DARK: Color32 = Color32::from_rgb(6, 11, 19);
fn large_switch(ui: &mut Ui, key: &str, title: &str, value: &mut bool, danger: bool) -> Response {
    let (rect, mut response) =
        ui.allocate_exact_size(vec2(ui.available_width(), 48.), Sense::click());
    if response.clicked() {
        *value = !*value;
        response.mark_changed();
    }
    response
        .widget_info(|| WidgetInfo::selected(WidgetType::Checkbox, ui.is_enabled(), *value, title));
    #[cfg(test)]
    ui.ctx().data_mut(|d| d.insert_temp(Id::new(key), rect));
    let _ = key;
    let on = *value;
    let accent = if danger {
        Color32::from_rgb(255, 139, 112)
    } else {
        MINT
    };
    let fill = match (on, danger) {
        (true, true) => Color32::from_rgb(101, 42, 40),
        (true, false) => Color32::from_rgb(20, 62, 65),
        _ => Color32::from_rgb(29, 40, 55),
    };
    let hover = response.hovered() || response.has_focus();
    let border = if hover {
        ICE
    } else if on {
        accent
    } else {
        Color32::from_rgb(63, 78, 99)
    };
    let p = ui.painter();
    p.rect(
        rect,
        9.,
        if response.is_pointer_button_down_on() {
            PANEL
        } else if hover {
            fill.gamma_multiply(1.22)
        } else {
            fill
        },
        Stroke::new(1f32, border),
        StrokeKind::Inside,
    );
    let y = rect.center().y;
    p.text(
        pos2(rect.left() + 15., y),
        Align2::LEFT_CENTER,
        title,
        FontId::proportional(16.),
        if danger {
            if on { Color32::WHITE } else { accent }
        } else {
            ICE
        },
    );
    p.text(
        pos2(rect.right() - 67., y),
        Align2::RIGHT_CENTER,
        if on { "开" } else { "关" },
        FontId::proportional(15.),
        if on { accent } else { DIM },
    );
    let track = Rect::from_center_size(pos2(rect.right() - 34., y), vec2(40., 22.));
    p.rect_filled(
        track,
        11.,
        if on {
            accent
        } else {
            Color32::from_rgb(72, 88, 109)
        },
    );
    p.circle_filled(
        track.center() + vec2(if on { 9. } else { -9. }, 0.),
        8.,
        if on { DARK } else { ICE },
    );
    response.on_hover_cursor(CursorIcon::PointingHand)
}
fn gold(units: f64) -> bool {
    units > 1.
}
fn text(t: impl Into<String>, size: f32, c: Color32) -> RichText {
    RichText::new(t).color(c).size(size)
}
#[derive(PartialEq, Eq, Clone, Copy)]
enum Mode {
    Edit,
    Run,
    Pause,
}
#[derive(Clone, Copy, PartialEq, Debug)]
enum Hit {
    Point(usize, V),
    Ball(u64),
}
struct Lab {
    high: Option<many::High>,
    job: Option<many::Job>,
    catalog: usize,
    moving: bool,
    once: bool,
    library: bool,
    library_bits: i32,

    zoom: f64,
    pan: V,
    folded: bool,
    wide: bool,
    hold: bool,
    deleting: bool,
    pressed: Option<Hit>,
    visible: Vec<(Pos2, f32, Hit)>,
    world: World,
    points: Vec<V>,
    speed: f64,
    mode: Mode,
    last: Instant,
    lag: f64,
    click_add: bool,
    wheel_areas: [Rect; 2],
    wheel_rest: [f32; 2],
    custom_mass: f64,
    custom_speed: f64,
    params: Vec<Option<(f64, f64, f64)>>,
    offset: V,
    selecting: bool,
    chosen: Option<usize>,
    notice: Option<(Instant, &'static str)>,
    fault: Option<Fault>,
    trail: usize,
    range: usize,
    playback: f64,
}
impl Lab {
    fn new() -> Self {
        Self {
            hold: false,
            high: None,
            job: None,
            catalog: 4,
            moving: false,
            once: true,
            library: false,
            library_bits: 512,

            zoom: 1.,
            pan: [0.; 2],
            folded: false,
            wide: false,
            world: World::new(
                SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .unwrap()
                    .as_nanos() as u64,
            ),
            points: vec![],
            speed: 80.,
            mode: Mode::Edit,
            last: Instant::now(),
            lag: 0.,
            click_add: false,
            wheel_areas: [Rect::NOTHING; 2],
            wheel_rest: [0.; 2],
            custom_mass: 1.,
            custom_speed: 80.,
            params: vec![],
            deleting: false,
            pressed: None,
            visible: Vec::new(),
            offset: [0.; 2],
            selecting: false,
            chosen: None,
            notice: None,
            fault: None,
            trail: 17,
            range: MAX_TRAIL,
            playback: 1.,
        }
    }
    fn toggle(&mut self) {
        self.job = None;
        self.hold = false;
        self.fault = None;
        self.mode = match self.mode {
            Mode::Edit => {
                if self.points.is_empty() && (self.world.periodic || self.world.rate == 0.) {
                    return;
                }
                self.world
                    .start_configured(&self.points, self.speed, &self.params);
                if self.world.precision < 3 {
                    self.world.monitor();
                }
                self.world.focus = self
                    .chosen
                    .take()
                    .and_then(|i| self.world.balls.get(i))
                    .map(|b| b.id);
                self.lag = 0.;
                Mode::Run
            }
            Mode::Pause => Mode::Run,
            Mode::Run => Mode::Pause,
        };
        self.last = Instant::now()
    }

    fn erase(&mut self, hit: Hit) -> bool {
        match hit {
            Hit::Point(i, pos) if self.mode == Mode::Edit && self.points.get(i) == Some(&pos) => {
                self.points.remove(i);
                if i < self.params.len() {
                    self.params.remove(i);
                }
                self.chosen = self.chosen.and_then(|k| {
                    if k == i {
                        None
                    } else {
                        Some(if k > i { k - 1 } else { k })
                    }
                });
                true
            }
            Hit::Ball(id) if self.mode != Mode::Edit => {
                if self.world.focus == Some(id) {
                    self.hold = false;
                }
                self.world.remove_ball(id)
            }
            _ => false,
        }
    }
    fn home(&mut self) {
        self.hold = false;
        self.world.focus = None;
        self.chosen = None;
        self.selecting = false;
    }
    fn pick(&mut self, pos: V, s: f32) {
        let mut best = f64::INFINITY;
        let mut hit = None;
        let mut check = |i: usize, p: V, r: f64| {
            let d = self.world.distance_vec(pos, p);
            let l = d[0].hypot(d[1]);
            if l < best && l <= r + 7. / s as f64 {
                best = l;
                hit = Some(i)
            }
        };
        if self.mode == Mode::Edit {
            for (i, &p) in self.points.iter().enumerate() {
                check(i, p, size_of_ball(self.point_units(i)))
            }
        } else {
            for (i, b) in self.world.balls.iter().enumerate() {
                check(i, b.p, b.radius)
            }
        }
        if let Some(i) = hit {
            self.pan = [0.; 2];
            if self.mode == Mode::Edit {
                self.chosen = Some(i)
            } else {
                self.hold = false;
                self.world.focus = Some(self.world.balls[i].id)
            }
            self.selecting = false;
            self.notice = None;
        }
    }
    fn camera(&mut self, seconds: f64) -> bool {
        let focus = self
            .world
            .focus
            .and_then(|id| self.world.balls.iter().find(|b| b.id == id));
        let goal = if let Some(b) = focus {
            [
                b.p[0] - self.world.dims()[0] / 2.,
                b.p[1] - self.world.dims()[1] / 2.,
            ]
        } else {
            self.world.focus = None;
            [0.; 2]
        };
        let d = self.world.distance_vec(self.offset, goal);
        let distance = d[0].hypot(d[1]);
        if distance < 0.04 {
            self.offset = goal;
            return false;
        }
        let gain = 1. - (-seconds.min(0.1) * (2.3 + (distance / 115.).powi(2).min(6.))).exp();
        for k in 0..2 {
            self.offset[k] += gain * d[k]
        }
        if self.world.periodic {
            self.offset = self.world.distance_vec([0.; 2], self.offset)
        }
        true
    }
    fn unproject(&self, pos: V) -> V {
        let mut p = [pos[0] + self.offset[0], pos[1] + self.offset[1]];
        if self.world.periodic {
            p = [
                p[0].rem_euclid(self.world.dims()[0]),
                p[1].rem_euclid(self.world.dims()[1]),
            ]
        }
        p
    }
    fn allowed(&self, p: V) -> bool {
        self.world.periodic
            || ((-430.0..=(self.world.dims()[0] + 430.)).contains(&p[0])
                && (-430.0..=(self.world.dims()[1] + 430.)).contains(&p[1]))
    }

    fn point_units(&self, i: usize) -> f64 {
        self.params
            .get(i)
            .copied()
            .flatten()
            .map_or(1., |(m, _, g)| relative(g, m))
    }
    fn vacant(&self, p: V, r: f64) -> bool {
        let clear = |q, radius: f64| {
            let d = self.world.distance_vec(p, q);
            d[0].hypot(d[1]) > radius + r + 0.0001
        };
        if self.mode == Mode::Edit {
            self.points
                .iter()
                .enumerate()
                .all(|(i, &q)| clear(q, size_of_ball(self.point_units(i))))
        } else {
            self.world.balls.iter().all(|b| clear(b.p, b.radius))
        }
    }
    fn place(&mut self, pos: V) -> Option<&'static str> {
        if self.at_cap() {
            return Some("多倍精度最多 80 球，自动入射已限额");
        }
        self.custom_mass = self.custom_mass.clamp(self.world.mass, 100.);
        let radius = if self.click_add {
            size_of_ball(relative(self.world.mass, self.custom_mass))
        } else {
            5.5
        };
        let edit = self.mode == Mode::Edit;
        let msg = if !self.allowed(pos) {
            Some("此处超出开放空间，请返回固定视角")
        } else if (if edit {
            self.points.len()
        } else {
            self.world.balls.len()
        }) >= LIMIT
        {
            Some("已达 400 颗上限，无法加球")
        } else if !self.vacant(pos, radius) {
            Some("此处已有球，请换个位置")
        } else if edit {
            self.params.resize(self.points.len(), None);
            self.params.push(self.click_add.then_some((
                self.custom_mass,
                self.custom_speed,
                self.world.mass,
            )));
            self.points.push(pos);
            None
        } else {
            if self.click_add {
                self.world.add_at(pos, self.custom_speed);
                self.world
                    .balls
                    .last_mut()
                    .unwrap()
                    .assign(self.world.mass, self.custom_mass);
            } else {
                self.world.add_at(pos, self.speed);
            }
            Some("已在此处加入 1 颗球")
        };
        msg
    }
    fn at_cap(&self) -> bool {
        self.world.precision >= 3
            && (if self.mode == Mode::Edit {
                self.points.len()
            } else {
                self.world.balls.len()
            }) >= many::CAP
    }
    fn random_ball(&mut self) -> Result<(), &'static str> {
        if self.at_cap() {
            return Err("多倍精度最多 80 球，自动入射已限额");
        }
        let edit = self.mode == Mode::Edit;
        if (if edit {
            self.points.len()
        } else {
            self.world.balls.len()
        }) >= LIMIT
        {
            return Err("已达 400 颗上限，无法加球");
        }
        for _ in 0..1024 {
            let p = [
                5.5 + (self.world.dims()[0] - 11.) * self.world.rand(),
                5.5 + (self.world.dims()[1] - 11.) * self.world.rand(),
            ];
            let p = self.unproject(p);
            if self.allowed(p) && self.vacant(p, 5.5) {
                if edit {
                    self.points.push(p)
                } else {
                    self.world.add_at(p, self.speed)
                }
                return Ok(());
            }
        }
        Err("未找到可用空位，请清理后重试")
    }
    fn restore(&mut self) {
        self.high = None;
        self.job = None;
        self.home();
        self.offset = [0.; 2];
        self.notice = None;
        self.fault = None;
        self.lag = 0.;
        self.mode = Mode::Edit;
        self.world.start(&[], 0.);
    }
    fn example(&mut self) {
        self.restore();
        self.params.clear();
        self.points.clear();
        if self.world.precision >= 3 {
            for [x, y] in [
                [0.32, 0.45],
                [0.48, 0.26],
                [0.53, 0.55],
                [0.62, 0.39],
                [0.45, 0.68],
            ] {
                self.points
                    .push([x * self.world.dims()[0], y * self.world.dims()[1]])
            }
            return;
        }
        for i in 0..72 {
            // Jittered cells keep the demonstration from starting in a tight binary.
            self.points.push([
                (i % 12) as f64 * self.world.dims()[0] / 12. + 25. + 56. * self.world.rand(),
                (i / 12) as f64 * self.world.dims()[1] / 6. + 26. + 68. * self.world.rand(),
            ]);
        }
    }
    fn limit_trails(&mut self) -> bool {
        let limited = if self.mode == Mode::Edit {
            self.points.len()
        } else {
            self.world.balls.len()
        } > LONG_LIMIT;
        if limited {
            self.trail = self.trail.min(MAX_TRAIL);
            self.range = MAX_TRAIL;
        }
        limited
    }
    fn tick(&mut self) {
        let now = Instant::now();
        self.advance((now - self.last).as_secs_f64());
        self.last = now;
    }
    fn advance(&mut self, seconds: f64) {
        if self.world.precision >= 3 {
            self.advance_high(seconds);
            for _ in 0..3 {
                if self.mode != Mode::Run || self.lag <= 0. {
                    break;
                }
                let t = self.lag;
                self.advance_high(0.);
                if self.lag == t {
                    break;
                }
            }
            return;
        }
        if self.mode == Mode::Run {
            self.lag += seconds * self.playback;
            let start = Instant::now();
            while self.lag + 1e-12 >= DT {
                match self.world.attempt() {
                    Ok(true) => self.lag -= DT,
                    Ok(false) => {}
                    Err(e) => {
                        self.fault = Some(e);
                        self.mode = Mode::Pause;
                        break;
                    }
                }
                if !cfg!(test) && start.elapsed().as_millis() >= 9 {
                    break;
                }
            }
        }
    }
    fn panel(&mut self, ui: &mut Ui) {
        let edit = self.mode == Mode::Edit;
        ui.spacing_mut().slider_width = ui.available_width() - 4.;
        ui.horizontal(|ui| {
            ui.label(text("引力计算", 15., ICE));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(text(
                    [
                        "DP 5(4)",
                        "8 阶外推",
                        "12 阶外推",
                        "最高 72 阶",
                        "最高 128 阶",
                    ][self.world.precision],
                    13.,
                    MINT,
                ));
            });
        });
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.;
            let width = (ui.available_width() - 8.) / 3.;
            for (i, title) in ["普通", "高精度", "极高精度"].into_iter().enumerate() {
                if action(ui, title, width, true, self.world.precision == i) {
                    self.select_precision(i);
                }
            }
        });
        ui.horizontal(|ui| {
            for (mode, title) in [(3, "256 位"), (4, "512 位")] {
                if action(ui, title, 111., true, self.world.precision == mode) {
                    self.select_precision(mode);
                }
            }
        });
        if self.world.precision >= 3 {
            for (s, label) in ["全局高精度", "局部自适应", "自动混合"]
                .into_iter()
                .enumerate()
            {
                if action(ui, label, 230., true, self.world.strategy == s) {
                    self.select_strategy(s);
                }
            }
            ui.label(text(
                [
                    "全体使用最高阶",
                    "近遇保留最高阶，远处按需降阶",
                    "小系统或密集近遇用全局计算",
                ][self.world.strategy],
                13.,
                DIM,
            ));
            if let Some((id, m, _, _, _)) = self.high.as_ref().and_then(|h| h.status()) {
                ui.checkbox(&mut self.once, text("周期结束暂停", 14., ICE));
                if action(ui, "重载本组初值", 230., true, false) {
                    self.open_orbit(id, if self.world.precision == 3 { 256 } else { 512 }, m);
                    return;
                }
            }
            ui.label(text("少量球优先   /   上限 80 颗", 13., DIM));
        } else if self.world.precision > 0 {
            ui.label(text("全体同步计算，极高档建议十球内", 13., DIM));
        }
        divider(ui);
        ui.horizontal(|ui| {
            ui.label(text("模拟区域", 14., ICE));
            ui.add_enabled_ui(edit, |ui| {
                ui.spacing_mut().item_spacing.x = 4.;
                for n in [1, 2, 4] {
                    if ui
                        .add_sized(
                            [46., 30.],
                            Button::new(text(
                                format!("{n}×"),
                                14.,
                                if self.world.area == n { BG } else { ICE },
                            ))
                            .fill(if self.world.area == n {
                                MINT
                            } else {
                                BG
                            }),
                        )
                        .clicked()
                    {
                        self.set_area(n);
                    }
                }
            });
        });
        let [width, height] = self.world.dims();
        ui.label(text(
            format!("{width} × {height}   ·   开始后锁定"),
            13.,
            DIM,
        ));
        large_switch(ui, "elastic", "弹性碰撞", &mut self.world.elastic, false);
        large_switch(ui, "merge", "允许合球", &mut self.world.merge, false);
        let del = large_switch(ui, "delete", "点击删球", &mut self.deleting, true)
            .on_hover_text("只删除点中的一颗球，空白处无操作");
        if del.changed() {
            self.pressed = None;
            self.notice = None;
            if self.deleting {
                self.selecting = false;
                self.click_add = false;
            }
        }
        ui.add_space(6.);
        ui.add_enabled_ui(edit, |ui| {
            let w = (ui.available_width() - 8.) / 2.;
            ui.horizontal(|ui| {
                for (on, title) in [(true, "循环连通"), (false, "开放空间")] {
                    let active = self.world.periodic == on;
                    if ui
                        .add_sized(
                            [w, 35.],
                            Button::new(text(title, 14., if active { MINT } else { DIM }))
                                .fill(if active {
                                    Color32::from_rgb(23, 59, 61)
                                } else {
                                    BG
                                })
                                .stroke(Stroke::new(1f32, if active { MINT } else { LINE })),
                        )
                        .clicked()
                    {
                        self.world.periodic = on
                    }
                }
            });
        });
        ui.add_space(4.);
        ui.label(text(
            if !edit {
                "还原布局后可更改边界和初速"
            } else if self.world.periodic {
                "左右、上下连通，跨边相互吸引"
            } else {
                "飞远后移除，四边独立补入"
            },
            12.,
            DIM,
        ));

        ui.horizontal(|ui| {
            let button = ui.add_sized(
                [111., 31.],
                Button::new(text(
                    if self.selecting {
                        "取消选择"
                    } else if self.world.focus.is_some() || self.chosen.is_some() {
                        "更换跟随"
                    } else {
                        "选择跟随"
                    },
                    14.,
                    MINT,
                )),
            );
            if button.clicked() {
                self.selecting = !self.selecting;
                if self.selecting {
                    self.deleting = false;
                    self.click_add = false;
                    self.pressed = None;
                }
                self.notice = None;
            }
            let fixed = ui.add_sized([111., 31.], Button::new(text("固定视角", 14., ICE)));
            if fixed.clicked() {
                self.home();
            }
            #[cfg(test)]
            ui.ctx().data_mut(|d| {
                d.insert_temp(Id::new("select"), button.rect);
                d.insert_temp(Id::new("fixed"), fixed.rect);
            });
        });
        divider(ui);
        ui.add_enabled_ui(edit, |ui| {
            slider(ui, "开场初速", &mut self.speed, 300., 1., "像素/秒");
        });
        ui.label(text("每颗球独立随机选择方向", 12., DIM));
        ui.add_space(5.);
        let mut global = self.world.mass;
        // Avoid silently rounding an imported value before the user touches it.
        let increment = if ((global * 20.).round() - global * 20.).abs() < 1e-8 {
            0.05
        } else {
            0.01
        };
        slider(ui, "全局质量", &mut global, 5., increment, "倍");
        let global = (global * 100.).round() / 100.;
        self.world.set_global(global);
        self.custom_mass = self.custom_mass.max(global);
        ui.label(text(
            match (self.world.merge, self.world.elastic) {
                (true, true) => "低速合并，高速耗散反弹",
                (true, false) => "符合条件合并，否则穿过",
                (false, true) => "只弹性反弹，不合并",
                (false, false) => "纯牛顿引力，允许穿过",
            },
            12.,
            DIM,
        ));
        divider(ui);
        let limited = self.limit_trails();
        let duration = if self.trail == 0 {
            "关闭".to_owned()
        } else {
            format!("{:.2} 秒", self.trail as f64 / 30.)
        };
        ui.horizontal(|ui| {
            ui.label(text("拖尾长度", 15., ICE));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(text(duration, 14., MINT));
            });
        });
        ui.horizontal(|ui| {
            for (end, name) in [(300, "10 秒"), (3000, "100 秒"), (30000, "1000 秒")] {
                let active = self.range == end;
                let option = ui.add_enabled(
                    !limited || end == MAX_TRAIL,
                    Button::new(text(name, 14., if active { MINT } else { ICE }))
                        .min_size(vec2(70., 29.))
                        .fill(if active {
                            Color32::from_rgb(20, 62, 65)
                        } else {
                            BG
                        }),
                );
                #[cfg(test)]
                ui.ctx()
                    .data_mut(|d| d.insert_temp(Id::new(name), option.rect));
                if option.clicked() {
                    self.range = end;
                    self.trail = end;
                }
            }
        });
        if limited {
            ui.label(text(
                "超过 10 颗，拖尾上限 10 秒",
                12.,
                Color32::from_rgb(255, 182, 129),
            ));
        } else {
            ui.label(text("点选时长后可拖动微调", 12., DIM));
        }
        let _control = ui.add(Slider::new(&mut self.trail, 0..=self.range).show_value(false));
        #[cfg(test)]
        ui.ctx()
            .data_mut(|d| d.insert_temp(Id::new("trail"), _control.rect));
        ui.add_space(5.);
        ui.horizontal(|ui| {
            ui.label(text("播放倍速", 15., ICE));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(text(format!("{:.2} 倍", self.playback), 14., MINT));
            });
        });
        let _control = ui.add(
            Slider::new(&mut self.playback, 0.25..=4.)
                .step_by(0.25)
                .show_value(false),
        );
        #[cfg(test)]
        ui.ctx()
            .data_mut(|d| d.insert_temp(Id::new("playback"), _control.rect));
        divider(ui);
        if !self.world.periodic {
            slider(ui, "入射密度", &mut self.world.rate, 40., 1., "颗/秒");
            ui.label(text("四边合计，设为 0 停止入射", 12., DIM));
            ui.add_space(5.);
            slider(ui, "入射速度", &mut self.world.speed, 400., 1., "像素/秒");
        } else {
            ui.label(text("四边入射", 15., ICE));
            ui.add_space(4.);
            ui.label(text("切换到开放空间，可单独调节入射密度和速度。", 13., DIM));
        }
    }
    fn set_area(&mut self, n: usize) {
        if self.mode != Mode::Edit || self.world.area == n || !matches!(n, 1 | 2 | 4) {
            return;
        }
        let f = n as f64 / self.world.area as f64;
        for p in &mut self.points {
            *p = p.map(|x| x * f);
        }
        self.world.area = n;
        self.zoom_at(1., [0.; 2]);
    }
    fn zoom_at(&mut self, z: f64, anchor: V) {
        let next = z.clamp(1., 8.);
        for (k, len) in [self.world.dims()[0], self.world.dims()[1]]
            .into_iter()
            .enumerate()
        {
            let max = len * 0.5 * (1. - 1. / next);
            self.pan[k] = (self.pan[k] + anchor[k] * (1. / self.zoom - 1. / next)).clamp(-max, max);
        }
        self.zoom = next;
    }
    fn toolbar(&mut self, ui: &mut Ui) {
        ui.spacing_mut().item_spacing.x = 4.;
        let button = |ui: &mut Ui, t: &str, w: f32| {
            ui.add_sized(
                [w, 32.],
                Button::new(text(t, 14., ICE))
                    .fill(PANEL)
                    .stroke(Stroke::new(1f32, LINE)),
            )
        };
        let can = true;
        if ui
            .add_enabled_ui(can, |ui| button(ui, "−", 29.))
            .inner
            .clicked()
        {
            self.zoom_at(self.zoom / 1.25, [0.; 2]);
        }
        ui.label(text(format!("{:.2}×", self.zoom), 14., MINT))
            .on_hover_text("在画布上滚轮缩放，拖动平移。运行时也可自由缩放和复原。");
        if button(ui, "+", 29.).clicked() {
            self.zoom_at(self.zoom * 1.25, [0.; 2]);
        }
        if ui
            .add_enabled_ui(can, |ui| button(ui, "复原", 48.))
            .inner
            .clicked()
        {
            self.zoom_at(1., [0.; 2]);
        }
        if ui
            .add_enabled_ui(can || !self.wide, |ui| {
                button(
                    ui,
                    if self.wide {
                        "显示设置"
                    } else {
                        "展开画布"
                    },
                    74.,
                )
            })
            .inner
            .clicked()
        {
            self.wide = !self.wide;
        }
    }
    fn canvas(&mut self, ui: &mut Ui, size: Vec2) {
        let (r, res) = ui.allocate_exact_size(size, Sense::click_and_drag());
        let mut rows = Vec::new();
        let err = if self.world.precision < 3 {
            self.world.monitor()
        } else {
            None
        };
        if !self.folded {
            let count = if self.mode == Mode::Edit {
                self.points.len()
            } else {
                self.world.balls.len()
            };
            let seconds = self.world.ticks / 120;
            rows.push(format!(
                "{}    {} 颗     {:02}:{:02}",
                match self.mode {
                    Mode::Run => "模拟中",
                    Mode::Pause => "已暂停",
                    Mode::Edit => "编辑布局",
                },
                count,
                seconds / 60,
                seconds % 60
            ));
            if let Some(h) = &self.high {
                rows.push(h.drift.clone());
                if let Some((id, m, turns, f, last)) = h.status() {
                    rows.push(format!(
                        "轨道 {id:02}   {}   {f:.4} 周",
                        if m { "整体平移" } else { "质心静止" }
                    ));
                    if turns > 0 {
                        rows.push(format!("位置 {}   速度 {}", last[0], last[1]))
                    }
                }
                if let Some(job) = &self.job {
                    rows.push(format!("后台积分    {}%", job.percent()))
                }
            } else if let Some((e, m, t)) = err {
                rows.push(format!("能量 {e:.1e}    动量 {m:.1e}"));
                rows.push(format!("距基准 {t:.2} 秒   ·   事件后重计"));
            }
        }
        let width = if self.folded { 92. } else { 240. };
        let boxr = Rect::from_min_size(
            r.right_top() + vec2(-width - 10., 10.),
            vec2(
                width,
                32. + rows.len() as f32 * 21. + if self.folded { 0. } else { 6. },
            ),
        );
        let head = Rect::from_min_size(boxr.min, vec2(width, 32.));
        #[cfg(test)]
        ui.ctx().data_mut(|d| d.insert_temp(Id::new("head"), head));
        let blocked = ui.input(|i| {
            i.pointer.hover_pos().is_some_and(|x| boxr.contains(x))
                || i.pointer.press_origin().is_some_and(|x| boxr.contains(x))
        });
        let hover = ui.rect_contains_pointer(head);
        let flip = hover
            && res.clicked()
            && ui.input(|i| i.pointer.press_origin().is_none_or(|x| head.contains(x)));
        if hover {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        let unit = r.width() / self.world.dims()[0] as f32;
        if !blocked && res.hovered() {
            let (scroll, pos) = ui.input(|i| (i.raw_scroll_delta.y, i.pointer.hover_pos()));
            if let Some(x) = pos.filter(|_| scroll != 0.) {
                let a = (x - r.center()) / unit;
                self.zoom_at(
                    self.zoom * (scroll as f64 * 0.005).clamp(-1., 1.).exp(),
                    [a.x as f64, a.y as f64],
                );
                ui.ctx().request_repaint();
            }
        }
        let s = unit * self.zoom as f32;
        if !blocked && res.dragged() {
            let d = res.drag_delta() / s;
            self.pan[0] -= d.x as f64;
            self.pan[1] -= d.y as f64;
            self.zoom_at(self.zoom, [0.; 2]);
            self.pressed = None;
        }
        let origin = r.center()
            - vec2(
                (self.world.dims()[0] * 0.5 + self.pan[0]) as f32,
                (self.world.dims()[1] * 0.5 + self.pan[1]) as f32,
            ) * s;
        #[cfg(test)]
        ui.ctx().data_mut(|d| d.insert_temp(Id::new("viewport"), r));

        let p = ui.painter_at(r);
        p.rect_filled(r, 12., DARK);
        let edit = self.mode == Mode::Edit;

        if self.deleting {
            // Hit-test the rendered frame at press time. A later release must never delete a replacement.
            let res = res.on_hover_cursor(CursorIcon::Crosshair);
            if ui.input(|i| i.pointer.primary_pressed()) {
                self.pressed = ui
                    .input(|i| i.pointer.press_origin())
                    .filter(|x| r.contains(*x) && !blocked)
                    .and_then(|x| {
                        self.visible
                            .iter()
                            .rev()
                            .find(|(c, rad, _)| x.distance(*c) <= *rad)
                            .map(|v| v.2)
                    });
            }
            if !blocked && res.clicked() {
                if let Some(hit) = self.pressed.take() {
                    if self.erase(hit) {
                        self.notice = None;
                        ui.ctx().request_repaint();
                    }
                }
            }
            if !ui.input(|i| i.pointer.primary_down()) {
                self.pressed = None;
            }
        } else if edit || self.click_add || self.selecting {
            let res = res.on_hover_cursor(CursorIcon::Crosshair);
            if !blocked && res.clicked() {
                if let Some(x) = res.interact_pointer_pos() {
                    let a = (x - origin) / s;
                    let pos = self.unproject([a.x as f64, a.y as f64]);
                    if self.selecting {
                        self.pick(pos, s);
                        ui.ctx().request_repaint();
                    } else {
                        let msg = self.place(pos);
                        self.notice = msg.map(|msg| (Instant::now(), msg));
                        ui.ctx()
                            .request_repaint_after(std::time::Duration::from_millis(1600));
                    }
                }
            }
        }
        self.visible.clear();
        if edit {
            for i in 1..32 {
                for j in 1..18 {
                    p.circle_filled(
                        origin + vec2(i as f32, j as f32) * 40. * s * self.world.area as f32,
                        0.9,
                        Color32::from_rgb(31, 45, 60),
                    );
                }
            }
            if self.points.is_empty() {
                let c = r.center();
                orbit(&p, c - vec2(0., 43.), 28.);
                p.text(
                    c + vec2(0., 16.),
                    Align2::CENTER_CENTER,
                    if self.deleting {
                        "已无小球，关闭删球后可放点"
                    } else {
                        "点击画布，放下第一颗球"
                    },
                    FontId::proportional(20.),
                    ICE,
                );
                p.text(
                    c + vec2(0., 50.),
                    Align2::CENTER_CENTER,
                    "放两颗就能看见引力，也可以载入示例",
                    FontId::proportional(14.),
                    DIM,
                );
            }
        }
        let map = |a: V| origin + vec2(a[0] as f32, a[1] as f32) * s;
        let project = |a: V| [a[0] - self.offset[0], a[1] - self.offset[1]];
        let marker = |a: V, r: f64| {
            p.circle_stroke(
                map(a),
                r as f32 * s + 5.,
                Stroke::new(1.4f32, Color32::from_rgb(255, 214, 121)),
            );
        };
        let draw = |a: V, units: f64| {
            let center = map(a);
            let radius = size_of_ball(units) as f32 * s;
            if gold(units) {
                p.circle_filled(center, radius, Color32::from_rgb(255, 193, 106));
                p.circle_filled(center, radius * 0.54, Color32::from_rgb(255, 230, 163));
            } else {
                p.circle_filled(center, radius, Color32::from_rgb(178, 255, 242));
            }
        };
        if edit {
            for (i, &pos) in self.points.iter().enumerate() {
                let units = self.point_units(i);
                let radius = size_of_ball(units);
                self.visible
                    .push((map(pos), radius as f32 * s, Hit::Point(i, pos)));
                draw(pos, units);
                if self.chosen == Some(i) {
                    marker(pos, radius)
                }
            }
        } else {
            let periodic = self.world.periodic;
            for b in &self.world.balls {
                let mut prev = b.p;
                let now = self.world.ticks as f64 * DT + self.world.partial;
                let mut last = 0;
                let mut previous_age = 0.;
                let mut dense = Vec::new();
                let old: Box<dyn Iterator<Item = &(f64, V)> + '_> =
                    if self.world.precision > 0 && self.trail > MAX_TRAIL {
                        plot_history(
                            &mut dense,
                            &b.older,
                            now - self.trail as f64 / 30.,
                            0.07 / (s * ui.ctx().pixels_per_point()) as f64,
                        );
                        Box::new(dense.iter().rev())
                    } else if self.trail > MAX_TRAIL {
                        Box::new(b.older.iter().rev())
                    } else {
                        Box::new(std::iter::empty())
                    };
                for &(time, mut pos) in b.trail.iter().rev().chain(old) {
                    let age = (now - time) * 30.;
                    if previous_age >= self.trail as f64 {
                        break;
                    }
                    if age > self.trail as f64 {
                        for i in 0..2 {
                            pos[i] = prev[i]
                                + (pos[i] - prev[i]) * (self.trail as f64 - previous_age)
                                    / (age - previous_age);
                        }
                    }
                    let middle = 0.5 * (previous_age + age.min(self.trail as f64));
                    previous_age = age;
                    let j = (age + 1e-8).floor() as usize;
                    let t = (1. - middle as f32 / self.trail as f32).max(0.);
                    let pure = self.world.precision > 0;
                    let col = if pure {
                        Color32::from_rgb(85, 221, 208)
                    } else {
                        Color32::from_rgba_unmultiplied(
                            85,
                            221,
                            208,
                            (202. * t.powf(1.45)).max(2.) as u8,
                        )
                    };
                    let margin = 22f64
                        .max((pos[0] - prev[0]).abs())
                        .max((pos[1] - prev[1]).abs());
                    copies(self.world.dims(), project(prev), periodic, margin, |a| {
                        let d = [pos[0] - prev[0], pos[1] - prev[1]];
                        let end = map([a[0] + d[0], a[1] + d[1]]);
                        p.line_segment([map(a), end], Stroke::new((1.9 * s).max(1.), col));
                        if !pure
                            && ((j <= MAX_TRAIL && j != last && j % 4 == 2)
                                || (j > MAX_TRAIL && j / 60 != last / 60))
                        {
                            let k = pos[0] as f32 * 0.04 + j as f32;
                            p.circle_filled(end + vec2(k.sin(), k.cos()) * (1. - t) * 8., 1., col);
                        }
                    });
                    last = j;
                    prev = pos;
                }
            }
            for b in &self.world.balls {
                copies(
                    self.world.dims(),
                    project(b.p),
                    periodic,
                    b.radius + 16.,
                    |a| {
                        self.visible
                            .push((map(a), b.radius as f32 * s, Hit::Ball(b.id)));
                        if self.world.focus == Some(b.id) {
                            marker(a, b.radius);
                        }
                        draw(a, b.units);
                    },
                )
            }
        }
        p.rect_filled(boxr, 8., Color32::from_rgba_unmultiplied(19, 30, 44, 244));
        p.rect_stroke(
            boxr,
            8.,
            Stroke::new(1f32, if hover { MINT } else { LINE }),
            StrokeKind::Inside,
        );
        p.text(
            head.left_center() + vec2(11., 0.),
            Align2::LEFT_CENTER,
            if self.folded {
                "参数  +"
            } else {
                "实时参数"
            },
            FontId::proportional(14.),
            MINT,
        );
        if !self.folded {
            p.text(
                head.right_center() - vec2(11., 0.),
                Align2::RIGHT_CENTER,
                "收起  −",
                FontId::proportional(13.),
                if hover { MINT } else { DIM },
            );
        }
        for (i, line) in rows.iter().enumerate() {
            let galley = p.layout_no_wrap(line.clone(), FontId::proportional(13.), ICE);
            let f = (13. * (width - 20.) / galley.size().x).min(13.);
            p.text(
                boxr.min + vec2(11., 41. + i as f32 * 21.),
                Align2::LEFT_CENTER,
                line,
                FontId::proportional(f),
                if i == 0 { ICE } else { DIM },
            );
        }
        if flip {
            self.folded = !self.folded;
            ui.ctx().request_repaint();
        }
        p.rect_stroke(r, 12., Stroke::new(1f32, LINE), StrokeKind::Inside);
    }
}
// Retain the actual integration nodes. For display only, a chord may replace a
// span iff its slope satisfies every interior sample's coordinate error bound.
fn plot_history(
    out: &mut Vec<(f64, V)>,
    q: &std::collections::VecDeque<(f64, V)>,
    cut: f64,
    eps: f64,
) {
    let start = q.partition_point(|p| p.0 < cut).saturating_sub(1);
    if start >= q.len() {
        return;
    }
    let mut from = q[start];
    let mut prev = from;
    out.push(from);
    let mut lo = [f64::NEG_INFINITY; 2];
    let mut hi = [f64::INFINITY; 2];
    for &pt in q.iter().skip(start + 1) {
        let dt = pt.0 - from.0;
        if dt <= 0.
            || dt > 0.25
            || (0..2).any(|k| {
                let d = pt.1[k] - from.1[k];
                d < lo[k] * dt || d > hi[k] * dt
            })
        {
            if out.last() != Some(&prev) {
                out.push(prev)
            }
            from = prev;
            lo = [f64::NEG_INFINITY; 2];
            hi = [f64::INFINITY; 2];
        }
        let dt = pt.0 - from.0;
        if dt > 0. {
            for k in 0..2 {
                let d = pt.1[k] - from.1[k];
                lo[k] = lo[k].max((d - eps) / dt);
                hi[k] = hi[k].min((d + eps) / dt);
            }
        } else {
            out.push(pt);
            from = pt;
        }
        prev = pt;
    }
    if out.last() != Some(&prev) {
        out.push(prev)
    }
}
fn copies([width, height]: V, pos: V, periodic: bool, m: f64, mut draw: impl FnMut(V)) {
    if !periodic {
        draw(pos);
        return;
    }
    let [x, y] = [pos[0].rem_euclid(width), pos[1].rem_euclid(height)];
    for a in [x, x - width, x + width] {
        if a < -m || a > width + m {
            continue;
        }
        for b in [y, y - height, y + height] {
            if b >= -m && b <= height + m {
                draw([a, b]);
            }
        }
    }
}
fn orbit(p: &Painter, c: Pos2, r: f32) {
    p.circle_stroke(c, r, Stroke::new(1f32, Color32::from_rgb(44, 104, 108)));
    p.circle_stroke(
        c,
        r * 0.61,
        Stroke::new(1f32, Color32::from_rgb(57, 135, 132)),
    );
    for (x, y) in [(0., 0.), (0.8, -0.6), (-0.49, 0.36)] {
        p.circle_filled(c + vec2(x, y) * r, r * 0.15, MINT);
    }
}
fn divider(ui: &mut Ui) {
    ui.add_space(3.);
    ui.separator();
    ui.add_space(3.);
}
fn slider(ui: &mut Ui, title: &str, v: &mut f64, max: f64, step: f64, unit: &str) {
    ui.horizontal(|ui| {
        ui.label(text(title, 15., ICE));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let num = if step < 1. {
                format!("{v:.2}")
            } else {
                format!("{v:.0}")
            };
            ui.label(text(format!("{num} {unit}"), 14., MINT));
        });
    });
    ui.add(Slider::new(v, 0.0..=max).step_by(step).show_value(false));
}
fn action(ui: &mut Ui, label: &str, w: f32, enabled: bool, primary: bool) -> bool {
    ui.add_enabled(
        enabled,
        Button::new(text(label, 15., if primary { BG } else { ICE }))
            .min_size(vec2(w, 39.))
            .fill(if primary { MINT } else { PANEL })
            .stroke(Stroke::new(1f32, if primary { MINT } else { LINE })),
    )
    .clicked()
}

fn launch_slider(
    ui: &mut Ui,
    label: &str,
    value: &mut f64,
    range: std::ops::RangeInclusive<f64>,
    step: f64,
) -> Rect {
    let width = ui.available_width();
    let group = ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 5.;
        ui.label(text(label, 14., ICE));
        let room = ui.available_width();
        ui.spacing_mut().slider_width = (room - 88.).max(60.);
        let rail = ui.add(
            Slider::new(value, range.clone())
                .show_value(false)
                .max_decimals(2)
                .smart_aim(false),
        );
        #[cfg(test)]
        ui.ctx()
            .data_mut(|d| d.insert_temp(Id::new(label), rail.rect));
        rail.on_hover_text("拖动调节，滚轮微调");
        ui.visuals_mut().override_text_color = Some(MINT);
        let number = ui.add_sized(
            [78., 21.],
            DragValue::new(value)
                .range(range)
                .speed(step)
                .fixed_decimals(2),
        );
        number.on_hover_text("点击输入数值，滚轮微调");
    });
    Rect::from_min_size(
        group.response.rect.min,
        vec2(width, group.response.rect.height()),
    )
}
impl eframe::App for Lab {
    fn raw_input_hook(&mut self, ctx: &Context, raw: &mut RawInput) {
        if !self.click_add {
            return;
        }
        let mut pos = ctx.pointer_hover_pos();
        raw.events.retain(|event| {
            match event {
                Event::PointerMoved(p) => pos = Some(*p),
                Event::PointerGone => pos = None,
                Event::MouseWheel {
                    unit,
                    delta,
                    modifiers,
                } if !modifiers.command && !modifiers.ctrl && delta.y != 0. => {
                    if let Some(i) = self
                        .wheel_areas
                        .iter()
                        .position(|r| pos.is_some_and(|p| r.contains(p)))
                    {
                        let movement = match unit {
                            MouseWheelUnit::Point => delta.y / 20.,
                            MouseWheelUnit::Line => delta.y,
                            MouseWheelUnit::Page => delta.y.signum(),
                        };
                        self.wheel_rest[i] += movement;
                        let steps = self.wheel_rest[i].trunc();
                        self.wheel_rest[i] -= steps;
                        let (v, min, max, step) = if i == 0 {
                            (&mut self.custom_mass, self.world.mass, 100., 0.01)
                        } else {
                            (&mut self.custom_speed, 0., 2000., 1.)
                        };
                        *v = (((*v + steps as f64 * step) * 100.).round() / 100.).clamp(min, max);
                        ctx.request_repaint();
                        return false;
                    }
                }
                _ => {}
            }
            true
        });
    }

    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        let size = ctx.screen_rect().size() * ctx.zoom_factor();
        let zoom = (size.x / 900.).min(size.y / 565.).clamp(0.55, 1.);
        if (ctx.zoom_factor() - zoom).abs() > 0.01 {
            ctx.set_zoom_factor(zoom);
        }
        self.draw(ctx);
    }
}
impl Lab {
    fn draw(&mut self, ctx: &Context) {
        if !ctx.wants_keyboard_input()
            && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Space))
        {
            self.toggle()
        }
        if ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::Z)) && self.mode == Mode::Edit {
            self.points.pop();
            self.params.truncate(self.points.len());
            if self.chosen == Some(self.points.len()) {
                self.chosen = None;
            }
        }
        if ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::R)) {
            self.restore()
        }
        let elapsed = self.last.elapsed().as_secs_f64();
        self.tick();
        if self.library {
            Modal::new(Id::new("lib")).show(ctx, |ui| {
                ui.set_width(352.);
                ui.label(text("自由落体三体轨道", 20., ICE));
                ui.add_space(8.);
                ui.horizontal(|ui| {
                    if action(ui, "上组", 75., true, false) {
                        self.catalog = (self.catalog + 48) % 50 + 1
                    }
                    ComboBox::from_id_salt("cat")
                        .width(167.)
                        .selected_text(format!(
                            "{:02}   /   H{:05}",
                            self.catalog,
                            source(self.catalog)
                        ))
                        .show_ui(ui, |ui| {
                            for i in 1..=50 {
                                ui.selectable_value(
                                    &mut self.catalog,
                                    i,
                                    format!("{i:02}   /   H{:05}", source(i)),
                                );
                            }
                        });
                    if action(ui, "下组", 75., true, false) {
                        self.catalog = self.catalog % 50 + 1
                    }
                });
                ui.horizontal(|ui| {
                    for k in [256, 512] {
                        if action(ui, &format!("{k} 位"), 166., true, self.library_bits == k) {
                            self.library_bits = k;
                        }
                    }
                });
                ui.horizontal(|ui| {
                    for (m, s) in [(false, "质心静止"), (true, "整体平移")] {
                        if action(ui, s, 166., true, m == self.moving) {
                            self.moving = m;
                        }
                    }
                });
                ui.label(text("按原始十进制数据重新布置，替换当前场景。", 14., DIM));
                ui.horizontal(|ui| {
                    if action(ui, "取消", 102., true, false) {
                        self.library = false;
                    }
                    if action(ui, "载入并暂停", 230., true, true) {
                        self.open_orbit(self.catalog, self.library_bits, self.moving);
                    }
                });
            });
        }
        self.limit_trails();
        if !self.hold && self.camera(elapsed) {
            ctx.request_repaint();
        }
        if self.mode == Mode::Run {
            ctx.request_repaint();
        }
        CentralPanel::default()
            .frame(Frame::new().fill(BG).inner_margin(20))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(vec2(37., 39.), Sense::hover());
                    orbit(ui.painter(), r.center(), 16.);
                    ui.label(text("潮汐", 25., ICE));
                    ui.add_space(4.);
                    if ui
                        .add_sized(
                            [98., 32.],
                            Button::new(text("三体库 · 50", 15., MINT)).fill(PANEL),
                        )
                        .clicked()
                    {
                        self.library = true;
                    }
                    ui.add_space(12.);
                    for (save, label) in [(true, "保存当前帧"), (false, "导入存档")] {
                        if ui
                            .add_sized(
                                [110., 32.],
                                Button::new(text(label, 15., if save { MINT } else { ICE }))
                                    .fill(PANEL)
                                    .stroke(Stroke::new(1f32, LINE)),
                            )
                            .clicked()
                        {
                            self.archive_dialog(save);
                            ctx.request_repaint();
                        }
                    }
                    ui.horizontal(|ui| self.toolbar(ui));
                });
                ui.add_space(13.);
                let avail = ui.available_size();
                ui.horizontal_top(|ui| {
                    let w = if self.wide { avail.x } else { avail.x - 296. };
                    ui.allocate_ui_with_layout(
                        vec2(w, avail.y),
                        Layout::top_down(Align::Min),
                        |ui| {
                            let cw = w.min((avail.y - 98.) * 16. / 9.);
                            let size = vec2(cw, cw * 9. / 16.);
                            let space = (avail.y - 98. - size.y).max(0.);
                            ui.add_space(space / 2.);
                            ui.horizontal(|ui| {
                                ui.add_space(((w - cw) / 2. - 8.).max(0.));
                                self.canvas(ui, size);
                            });
                            ui.add_space(10. + space / 2.);
                            let edit = self.mode == Mode::Edit;
                            ui.horizontal(|ui| {
                                let narrow = w < 690.;
                                ui.spacing_mut().item_spacing.x = if narrow { 3. } else { 5. };
                                ui.spacing_mut().button_padding.x = 3.;
                                let label = match self.mode {
                                    Mode::Edit => "开始模拟",
                                    Mode::Run => "暂停",
                                    Mode::Pause => "继续",
                                };
                                if action(
                                    ui,
                                    label,
                                    if narrow { 78. } else { 110. },
                                    !edit
                                        || !self.points.is_empty()
                                        || (!self.world.periodic && self.world.rate > 0.),
                                    true,
                                ) {
                                    self.toggle()
                                }
                                if action(
                                    ui,
                                    "还原布局",
                                    if narrow { 72. } else { 86. },
                                    !edit,
                                    false,
                                ) {
                                    self.restore()
                                }
                                if action(
                                    ui,
                                    "撤销放点",
                                    if narrow { 72. } else { 86. },
                                    edit && !self.points.is_empty(),
                                    false,
                                ) {
                                    self.points.pop();
                                    self.params.truncate(self.points.len());
                                    if self.chosen == Some(self.points.len()) {
                                        self.chosen = None;
                                    }
                                }
                                if action(ui, "清空", if narrow { 48. } else { 64. }, true, false)
                                {
                                    self.restore();
                                    self.params.clear();
                                    self.points.clear()
                                }
                                if action(
                                    ui,
                                    "载入示例",
                                    if narrow { 72. } else { 90. },
                                    edit,
                                    false,
                                ) {
                                    self.example()
                                }
                                if ui
                                    .add_sized(
                                        [if narrow { 80. } else { 100. }, 39.],
                                        Button::new(text("随机加球", 15., MINT))
                                            .fill(Color32::from_rgb(20, 57, 59))
                                            .stroke(Stroke::new(1f32, MINT)),
                                    )
                                    .clicked()
                                {
                                    let msg =
                                        self.random_ball().err().unwrap_or("已随机加入 1 颗普通球");
                                    self.notice = Some((Instant::now(), msg));
                                    ui.ctx().request_repaint_after(
                                        std::time::Duration::from_millis(1600),
                                    );
                                }
                                let button = ui.add_sized(
                                    [if narrow { 94. } else { 114. }, 39.],
                                    Button::new(text(
                                        if self.click_add {
                                            "点击加球  −"
                                        } else {
                                            "点击加球  +"
                                        },
                                        15.,
                                        if self.click_add { DARK } else { MINT },
                                    ))
                                    .fill(if self.click_add { MINT } else { PANEL })
                                    .stroke(Stroke::new(1f32, MINT)),
                                );
                                if button.clicked() {
                                    self.click_add = !self.click_add;
                                    self.deleting = false;
                                    self.selecting = false;
                                    self.pressed = None;
                                    self.notice = None;
                                }
                                #[cfg(test)]
                                ui.ctx()
                                    .data_mut(|d| d.insert_temp(Id::new("click_add"), button.rect));
                            });
                            if self.click_add {
                                ui.columns(2, |cols| {
                                    self.wheel_areas[0] = launch_slider(
                                        &mut cols[0],
                                        "初始质量",
                                        &mut self.custom_mass,
                                        self.world.mass..=100.,
                                        0.01,
                                    );
                                    self.wheel_areas[1] = launch_slider(
                                        &mut cols[1],
                                        "初始速度",
                                        &mut self.custom_speed,
                                        0.0..=2000.,
                                        1.,
                                    );
                                });
                            } else {
                                self.wheel_areas = [Rect::NOTHING; 2];
                                self.wheel_rest = [0.; 2];
                                ui.add_space(6.);
                            }
                            let range_hint = format!(
                                "质量下限 {:.2}  ·  速度单位 像素/秒  ·  滚轮微调，点击数值输入",
                                self.world.mass
                            );
                            let hint = if let Some((_, msg)) =
                                self.notice.filter(|(t, _)| t.elapsed().as_secs_f32() < 2.5)
                            {
                                ctx.request_repaint_after(std::time::Duration::from_secs(3));
                                msg
                            } else if self.selecting {
                                "请点击要跟随的小球，选球时不会加球"
                            } else if self.deleting && self.fault.is_none() {
                                "点击球体删除一颗，点击空白处不会加球"
                            } else if self.chosen.is_some() {
                                "已选中小球，开始模拟后跟随"
                            } else if let Some((_, msg)) = self
                                .notice
                                .filter(|(at, _)| at.elapsed().as_millis() < 1500)
                            {
                                msg
                            } else if let Some(e) = self.fault {
                                match e {
                                    Fault::Crowded => "接触过于密集，已暂停。请还原并拉开起点。",
                                    Fault::Collision => {
                                        "已暂停：点质量重合，引力无定义。请还原布局。"
                                    }
                                    Fault::Exhausted => {
                                        "已暂停：近遇所需步长过小。请还原布局或调低质量。"
                                    }
                                    Fault::Invalid => "已暂停：数值超出范围。请还原布局。",
                                }
                            } else if self.at_cap() {
                                "已达 80 颗，暂停自动补入"
                            } else if self.job.is_some() && !self.click_add {
                                "按计算能力推进，近遇时可能变慢"
                            } else if self.lag > 0.1 {
                                "计算跟不上设定倍速，已保留待算时间。可调低倍速。"
                            } else if edit && self.points.len() >= LIMIT {
                                "已达到 400 颗布局上限"
                            } else if self.click_add {
                                range_hint.as_str()
                            } else if edit {
                                "单击画布放点   /   载入示例会替换现有布局"
                            } else if self.world.balls.len() >= LIMIT {
                                "已达 400 颗上限，暂停补入"
                            } else if self.world.balls.is_empty() && self.world.rate == 0. {
                                "小球已飞远。可提高入射密度或还原布局。"
                            } else {
                                "质量可实时调整   /   还原布局后可重新放点，开始时方向重新随机"
                            };
                            ui.label(text(
                                hint,
                                13.,
                                if self.fault.is_some() {
                                    Color32::LIGHT_RED
                                } else {
                                    DIM
                                },
                            ));
                        },
                    );
                    if self.wide {
                        return;
                    }
                    ui.add_space(1.);
                    Frame::new()
                        .fill(PANEL)
                        .corner_radius(14.)
                        .inner_margin(18)
                        .show(ui, |ui| {
                            ui.set_width(240.);
                            ui.set_min_height(avail.y - 36.);
                            ScrollArea::vertical()
                                .stick_to_bottom(false)
                                .auto_shrink([false, false])
                                .show(ui, |ui| {
                                    ui.vertical(|ui| {
                                        ui.set_width(230.);
                                        self.panel(ui)
                                    });
                                });
                        });
                });
            });
    }
}

fn source(i: usize) -> usize {
    CATALOG
        .lines()
        .nth(i - 1)
        .unwrap()
        .split_whitespace()
        .nth(1)
        .unwrap()
        .parse()
        .unwrap()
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
                [1220., 730.]
            })
            .with_min_inner_size([640., 410.]),
        ..Default::default()
    };
    eframe::run_native(
        "潮汐 · 高精度三模式版",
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
                    "潮汐 · 高精度三模式版   |   {:?} · {}",
                    info.backend, info.name
                );
                cc.egui_ctx.send_viewport_cmd(ViewportCommand::Title(title));
            }
            ready.store(true, std::sync::atomic::Ordering::Release);

            let mut style = (*cc.egui_ctx.style()).clone();
            style.visuals = Visuals::dark();
            style.visuals.selection.bg_fill = MINT;
            style.visuals.widgets.inactive.bg_fill = LINE;
            style.visuals.widgets.inactive.fg_stroke.color = MINT;
            style.visuals.slider_trailing_fill = true;
            style.spacing.item_spacing = vec2(8., 6.);
            cc.egui_ctx.set_style(style);
            let mut lab = Lab::new();
            lab.world.precision = if flag("--256") { 3 } else { 4 };
            if flag("--orbit") {
                lab.open_orbit(4, if flag("--256") { 256 } else { 512 }, flag("--drift"));
                lab.toggle();
            }
            if flag("--library") {
                lab.library = true;
            }
            if std::env::args().any(|v| v == "--demo") {
                lab.world.periodic = false;
                lab.world.rate = 0.;
                lab.example();
                lab.toggle();
                if flag("--settings") {
                    lab.custom_mass = 5.;
                    lab.click_add = true;
                }
                if flag("--follow") {
                    lab.world.focus = Some(lab.world.balls[0].id);
                }
            }
            lab.folded = flag("--folded");
            Ok(Box::new(lab))
        }),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn edge_and_mass() {
        for axis in 0..2 {
            let mut w = World::new(11);
            let mut pair = [[1., 1.], [1., 1.]];
            pair[1][axis] = [W, H][axis] - 15.;
            w.start(&pair, 0.);
            w.step();
            assert!(w.balls[0].v[axis] < 0.);
            w.periodic = false;
            w.start(&pair, 0.);
            w.rate = 0.;
            w.step();
            assert!(w.balls[0].v[axis] > 0.);
            for torus in [true, false] {
                w.periodic = torus;
                w.mass = 0.;
                w.start(&pair, 0.);
                w.step();
                assert_eq!(w.balls[0].p, pair[0]);
                w.mass = 2.;
                w.step();
                assert_ne!(w.balls[0].v[axis], 0.);
            }
        }
    }
    #[test]
    fn random_launch() {
        let mut w = World::new(10);
        w.start(&[[20., 30.]; 100], 80.);
        let mut buckets = [0; 4];
        for b in w.balls {
            assert!((b.v[0].hypot(b.v[1]) - 80.).abs() < 1e-9);
            buckets[usize::from(b.v[0] > 0.) + 2 * usize::from(b.v[1] > 0.)] += 1;
        }
        assert!(buckets.iter().all(|&n| n > 10));
    }
    #[test]
    fn injection() {
        let mut w = World::new(20);
        w.periodic = false;
        w.mass = 0.;
        w.start(&[], 0.);
        w.rate = 12.;
        w.speed = 137.;
        for _ in 0..120 {
            w.step()
        }
        assert_eq!(w.balls.len(), 12);
        for b in &w.balls {
            assert!((b.v[0].hypot(b.v[1]) - 137.).abs() < 1e-9);
        }
        w.rate = 0.;
        for _ in 0..4000 {
            w.step()
        }
        assert!(w.balls.is_empty());
    }
    #[test]
    fn orbit() {
        let mut w = World::new(1);
        w.start(&[[590., 360.], [690., 360.]], 0.);
        let z: f64 = 10000.;
        let v = (50. * 155000. * 100. / (z * z.sqrt())).sqrt();
        w.balls[0].v[1] = v;
        w.balls[1].v[1] = -v;
        for _ in 0..14400 {
            w.step();
            let [x, y] = w.balls[0].p;
            assert!(((x - 640.).hypot(y - 360.) - 50.).abs() < 0.1);
        }
    }
    #[test]
    fn controls() {
        let mut lab = Lab::new();
        lab.toggle();
        assert!(lab.mode == Mode::Edit);
        lab.example();
        let points = lab.points.clone();
        lab.toggle();
        assert!(lab.mode == Mode::Run);
        lab.world.step();
        lab.toggle();
        lab.tick();
        assert_eq!(lab.world.ticks, 1);
        lab.toggle();
        assert!(lab.mode == Mode::Run);
        lab.restore();
        assert_eq!(points, lab.points);
        assert_eq!(lab.world.ticks, 0);
    }
}
#[test]
fn interface() {
    let ctx = Context::default();
    let mut lab = Lab::new();
    let frame = |lab: &mut Lab, events| {
        let raw = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1220., 730.))),
            events,
            ..Default::default()
        };
        let _ = ctx.run(raw, |c| lab.draw(c));
    };
    frame(&mut lab, vec![]);
    frame(&mut lab, vec![]);
    let click = |lab: &mut Lab, x, y| {
        let pos = pos2(x, y);
        frame(lab, vec![Event::PointerMoved(pos)]);
        for pressed in [true, false] {
            frame(
                lab,
                vec![
                    Event::PointerMoved(pos),
                    Event::PointerButton {
                        pos,
                        button: PointerButton::Primary,
                        pressed,
                        modifiers: Modifiers::NONE,
                    },
                ],
            );
        }
    };
    assert!(!lab.click_add);
    click(&mut lab, 300., 300.);
    click(&mut lab, 300., 300.);
    assert_eq!(lab.points.len(), 1);
    lab.speed = 123.;
    click(&mut lab, 71., 647.);
    click(&mut lab, 600., 350.);
    assert_eq!(lab.world.balls.len(), 1);
    let add = ctx
        .data(|d| d.get_temp::<Rect>(Id::new("click_add")).unwrap())
        .center();
    click(&mut lab, add.x, add.y);
    assert!(lab.click_add);
    click(&mut lab, 600., 350.);
    assert_eq!(lab.world.balls.len(), 2);
    assert!(lab.mode == Mode::Run);
    let b = lab.world.balls.last().unwrap();
    assert!((b.v[0].hypot(b.v[1]) - 80.).abs() < 1e-8);
    click(&mut lab, 71., 647.);
    click(&mut lab, 500., 250.);
    click(&mut lab, 500., 250.);
    assert_eq!(lab.world.balls.len(), 3);
    assert!(lab.mode == Mode::Pause);
    assert!(lab.notice.unwrap().1.contains("已有球"));
    let selector = ctx
        .data(|d| d.get_temp::<Rect>(Id::new("select")).unwrap())
        .center();
    let home = ctx
        .data(|d| d.get_temp::<Rect>(Id::new("fixed")).unwrap())
        .center();
    click(&mut lab, selector.x, selector.y);
    assert!(lab.selecting);
    click(&mut lab, 212., 509.);
    assert_eq!(lab.world.balls.len(), 3);
    assert!(lab.selecting);
    click(&mut lab, 500., 250.);
    assert_eq!(lab.world.focus, Some(lab.world.balls[2].id));
    assert!(!lab.selecting);
    click(&mut lab, home.x, home.y);
    assert!(lab.world.focus.is_none());

    assert!(!lab.click_add);
    click(&mut lab, 400., 400.);
    assert_eq!(lab.world.balls.len(), 3);
    click(&mut lab, 344., 647.);
    for expected in 1..=5 {
        click(&mut lab, 532., 647.);
        assert_eq!(lab.points.len(), expected);
        assert!(lab.mode == Mode::Edit);
    }
    click(&mut lab, 260., 646.);
    assert_eq!(lab.points.len(), 4);
    click(&mut lab, 344., 647.);
    click(&mut lab, 300., 300.);
    click(&mut lab, 390., 310.);
    assert_eq!(lab.points.len(), 2);
    click(&mut lab, 260., 646.);
    assert_eq!(lab.points.len(), 1);
    let row = ctx.data(|d| d.get_temp::<Rect>(Id::new("delete")).unwrap());
    click(&mut lab, 1110., row.bottom() + 28.);
    assert!(!lab.world.periodic);
    click(&mut lab, 445., 647.);
    assert_eq!(lab.points.len(), 72);
    click(&mut lab, 71., 647.);
    assert!(lab.mode == Mode::Run);
    lab.world.rate = 0.;
    frame(
        &mut lab,
        vec![
            Event::PointerMoved(pos2(1080., 360.)),
            Event::MouseWheel {
                unit: MouseWheelUnit::Point,
                delta: vec2(0., 480.),
                modifiers: Modifiers::NONE,
            },
        ],
    );
    for _ in 0..60 {
        lab.last = Instant::now();
        frame(&mut lab, vec![]);
    }
    let switch = ctx
        .data(|d| d.get_temp::<Rect>(Id::new("merge")).unwrap())
        .center();
    click(&mut lab, switch.x, switch.y);
    assert!(!lab.world.merge && lab.mode == Mode::Run);
    let effect = ctx
        .data(|d| d.get_temp::<Rect>(Id::new("elastic")).unwrap())
        .center();

    click(&mut lab, effect.x, effect.y);
    assert!(!lab.world.elastic && !lab.world.merge && lab.mode == Mode::Run);
    for expected in 73..=75 {
        lab.last = Instant::now();
        click(&mut lab, 532., 647.);
        assert_eq!(lab.world.balls.len(), expected);
        assert!(lab.mode == Mode::Run);
    }
    click(&mut lab, 71., 647.);
    click(&mut lab, switch.x, switch.y);
    assert!(lab.world.merge && !lab.world.elastic && lab.mode == Mode::Pause);

    click(&mut lab, effect.x, effect.y);
    assert!(lab.world.elastic && lab.world.merge && lab.mode == Mode::Pause);
    for expected in 76..=78 {
        click(&mut lab, 532., 647.);
        assert_eq!(lab.world.balls.len(), expected);
        assert!(lab.mode == Mode::Pause);
    }
    assert_eq!(lab.points.len(), 72);
    assert!(lab.mode == Mode::Pause);
    let rect = |key: &str| ctx.data(|d| d.get_temp::<Rect>(Id::new(key)).unwrap());
    frame(
        &mut lab,
        vec![
            Event::PointerMoved(pos2(1080., 480.)),
            Event::MouseWheel {
                unit: MouseWheelUnit::Point,
                delta: vec2(0., -200.),
                modifiers: Modifiers::NONE,
            },
        ],
    );
    for _ in 0..60 {
        frame(&mut lab, vec![]);
    }
    let t = rect("trail");
    let v = rect("playback");
    click(&mut lab, t.left() + 2., t.center().y);
    assert_eq!(lab.trail, 0);
    click(&mut lab, t.right() - 2., t.center().y);
    assert_eq!(lab.trail, MAX_TRAIL);
    click(&mut lab, v.right() - 2., v.center().y);
    assert_eq!(lab.playback, 4.);
    click(&mut lab, v.left() + 2., v.center().y);
    assert_eq!(lab.playback, 0.25);
    click(&mut lab, 180., 647.);
    assert!(lab.mode == Mode::Edit);
    click(&mut lab, 350., 647.);
    assert!(lab.points.is_empty());
}
#[test]
fn time_and_trails() {
    let mut reference = None;
    for (rate, frames) in [(1., 120), (0.25, 480), (4., 30)] {
        let mut lab = Lab::new();
        lab.world = World::new(134);
        assert_eq!((lab.playback, lab.trail), (1., 17));
        lab.world.periodic = false;
        lab.world.rate = 8.;
        lab.points = vec![[510., 320.], [660., 375.]];
        lab.playback = rate;
        lab.trail = if rate == 1. { 0 } else { MAX_TRAIL };
        lab.toggle();
        for _ in 0..frames {
            lab.advance(1. / 60.)
        }
        assert_eq!(lab.world.ticks, 240);
        assert_eq!(lab.world.balls.iter().map(|b| b.units).sum::<f64>(), 18.);
        assert!(lab.world.balls[0].trail.len() >= 60); // 2 seconds at a minimum of 30 Hz
        let state: Vec<_> = lab
            .world
            .balls
            .iter()
            .map(|b| (b.p, b.v, b.trail.clone()))
            .collect();
        if let Some(ref expected) = reference {
            assert_eq!(expected, &state)
        } else {
            reference = Some(state)
        }
    }
}
#[test]
fn merge_ui_and_clock() {
    let mut l = Lab::new();
    l.points = vec![[640., 320.]; 2];
    l.toggle();
    l.speed = 0.;
    l.restore();
    l.toggle();
    l.advance(0.5);
    assert_eq!(l.world.balls.len(), 1);
    assert_eq!(l.world.balls[0].units, 2.);
    l.restore();
    assert_eq!(l.points.len(), 2);
    l.points.pop();
    l.toggle();
    l.advance(0.5);
    assert_eq!(l.world.ticks, 60);
}

#[test]
fn spaces_and_limits() {
    let mut l = Lab::new();
    l.world = World::new(235);
    l.world.mass = 2.5;
    l.speed = 123.;
    l.points.push([0., 100.]);
    assert!(!l.world.vacant([W - 6., 100.], Some(&l.points)));
    l.world.periodic = false;
    assert!(l.world.vacant([W - 6., 100.], Some(&l.points)));
    l.world.periodic = true;
    l.toggle();
    l.toggle();
    for _ in 1..LIMIT {
        l.random_ball().unwrap();
        let b = l.world.balls.last().unwrap();
        assert_eq!(b.units, 1.);
        assert!((b.v[0].hypot(b.v[1]) - 123.).abs() < 1e-10);
        assert!((5.5..=W - 5.5).contains(&b.p[0]) && (5.5..=H - 5.5).contains(&b.p[1]));
    }
    assert!(l.random_ball().is_err());
    assert_eq!(l.world.balls.len(), LIMIT);
    while l.world.balls.len() > 1 {
        let b = l.world.balls.pop().unwrap();
        assert!(l.world.vacant(b.p, None))
    }
    l.world.balls[0].radius = 2000.;
    assert!(l.random_ball().is_err());
    assert_eq!(l.world.balls.len(), 1);
    l.restore();
    l.points = vec![[30., 30.]; LIMIT];
    assert!(l.random_ball().is_err());
}
#[cfg(test)]
mod follow_tests {
    use super::*;
    #[test]
    fn seam_merge_retarget() {
        let mut lab = Lab::new();
        lab.speed = 0.;
        lab.points = vec![[2., 360.], [W - 2., 360.], [200., 340.]];
        lab.pick([W - 2., 360.], 1.);
        lab.toggle();
        assert_eq!(lab.world.focus, Some(lab.world.balls[1].id));
        lab.world.step();
        assert_eq!(lab.world.balls.len(), 2);
        assert_eq!(lab.world.focus, Some(lab.world.balls[0].id));
        lab.offset = [639., 0.];
        lab.world.balls[0].p = [1., 360.];
        lab.camera(0.016);
        assert!(delta([639., 0.], lab.offset, true)[0].abs() < 1.);
        lab.pick([200., 340.], 1.);
        assert_eq!(lab.world.focus, Some(lab.world.balls[1].id));
        lab.restore();
        assert!(lab.world.focus.is_none() && lab.chosen.is_none());
        assert_eq!(lab.offset, [0.; 2]);
    }
    #[test]
    fn cleanup() {
        let mut l = Lab::new();
        l.world.periodic = false;
        l.world.rate = 0.;
        l.points.push([W + 440., 350.]);
        l.toggle();
        l.world.focus = Some(l.world.balls[0].id);
        l.offset = [250., 0.];
        l.world.step();
        for _ in 0..200 {
            l.camera(0.05);
        }
        assert!(l.world.focus.is_none());
        assert_eq!(l.offset, [0.; 2]);
    }
    #[test]
    fn world_velocity() {
        for seed in 0..64 {
            let make = |follow: bool| {
                let mut l = Lab::new();
                l.world = World::new(seed);
                l.world.periodic = false;
                l.world.rate = 8.;
                l.world.mass = 0.;
                l.speed = 123.;
                l.points.push([860., 440.]);
                l.toggle();
                if follow {
                    l.world.focus = Some(l.world.balls[0].id);
                }
                for _ in 0..120 {
                    l.world.step();
                    l.camera(DT);
                }
                l
            };
            let mut a = make(false);
            let mut b = make(true);
            assert_ne!(a.offset, b.offset);
            assert_eq!(a.world.balls.len(), 9);
            for (x, y) in a.world.balls.iter().zip(&b.world.balls) {
                assert_eq!((x.p, x.v), (y.p, y.v));
            }
            a.random_ball().unwrap();
            b.random_ball().unwrap();
            assert_eq!(
                a.world.balls.last().unwrap().v,
                b.world.balls.last().unwrap().v
            );
            let world = (0..24)
                .map(|i| [450. + 16. * i as f64, 320.])
                .find(|&p| a.world.vacant(p, None) && b.world.vacant(p, None))
                .unwrap();
            let screen = [world[0] - b.offset[0], world[1] - b.offset[1]];
            let pos = b.unproject(screen);
            assert!((pos[0] - world[0]).abs() < 1e-9 && (pos[1] - world[1]).abs() < 1e-9);
            {
                a.place(world);
                b.place(pos);
                assert_eq!(a.world.balls.len(), 11);
                assert_eq!(b.world.balls.len(), 11);
                assert_eq!(
                    a.world.balls.last().unwrap().v,
                    b.world.balls.last().unwrap().v
                );
            }
        }
    }
}
#[test]
fn delete_clicks() {
    let ctx = Context::default();
    let mut l = Lab::new();
    assert!(!l.deleting);
    l.speed = 0.;
    l.world.mass = 0.;
    let frame = |lab: &mut Lab, events| {
        let _ = ctx.run(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1220., 730.))),
                events,
                ..Default::default()
            },
            |c| lab.draw(c),
        );
    };
    let click = |l: &mut Lab, pos: Pos2| {
        for pressed in [true, false] {
            frame(
                l,
                vec![
                    Event::PointerMoved(pos),
                    Event::PointerButton {
                        pos,
                        button: PointerButton::Primary,
                        pressed,
                        modifiers: Modifiers::NONE,
                    },
                ],
            );
        }
    };
    let tool = |key: &str| {
        ctx.data(|d| d.get_temp::<Rect>(Id::new(key)).unwrap())
            .center()
    };
    frame(&mut l, vec![]);
    frame(&mut l, vec![]);
    click(&mut l, pos2(200., 300.));
    click(&mut l, pos2(350., 300.));
    click(&mut l, pos2(600., 300.));
    click(&mut l, tool("select"));
    click(&mut l, pos2(600., 300.));
    assert_eq!(l.chosen, Some(2));
    click(&mut l, tool("delete"));
    click(&mut l, pos2(450., 410.));
    assert_eq!(l.points.len(), 3);
    click(&mut l, pos2(200., 300.));
    assert_eq!(l.points.len(), 2);
    assert_eq!(l.chosen, Some(1));
    click(&mut l, tool("click_add"));
    assert!(l.click_add && !l.deleting);
    click(&mut l, tool("delete"));
    assert!(l.deleting && !l.click_add);
    click(&mut l, tool("select"));
    assert!(l.selecting && !l.deleting);
    click(&mut l, tool("delete"));
    assert!(l.deleting && !l.selecting);
    l.toggle();
    frame(&mut l, vec![]);
    let target = l.world.balls[1].id;
    let other = l.world.balls[0].id;
    let find = |l: &Lab, id| {
        l.visible
            .iter()
            .find(|(_, _, h)| *h == Hit::Ball(id))
            .unwrap()
            .0
    };
    let x = find(&l, other);
    click(&mut l, x);
    assert_eq!(l.world.balls.len(), 1);
    assert_eq!(l.world.focus, Some(target));
    assert!(l.mode == Mode::Run);
    l.toggle();
    l.offset = [100., -50.];
    frame(&mut l, vec![]);
    let x = find(&l, target);
    click(&mut l, x);
    assert!(l.mode == Mode::Pause && l.world.balls.is_empty() && l.world.focus.is_none());
    for _ in 0..120 {
        l.camera(0.05);
    }
    assert_eq!(l.offset, [0.; 2]);
    l.toggle();
    l.advance(0.25);
    assert!(l.mode == Mode::Run);
    l.restore();
    assert_eq!(l.points.len(), 2);
    l.world.mass = 1.;
    l.points = vec![[1., 360.], [W - 1., 360.]];
    l.toggle();
    l.advance(DT);
    l.toggle();
    assert_eq!(l.world.balls[0].units, 2.);
    frame(&mut l, vec![]);
    let mirror = l
        .visible
        .iter()
        .map(|x| x.0)
        .max_by(|a, b| a.x.total_cmp(&b.x))
        .unwrap();
    click(&mut l, mirror - vec2(2., 0.));
    assert!(l.world.balls.is_empty());
}
#[test]
fn stale_press_safe() {
    let mut l = Lab::new();
    l.points = vec![[200., 300.], [201., 300.]];
    l.speed = 0.;
    l.toggle();
    let hit = Hit::Ball(l.world.balls[0].id);
    l.advance(DT);
    assert!(!l.erase(hit));
    assert_eq!(l.world.balls[0].units, 2.);
}
#[test]
fn click_parameters() {
    for g in [0., 0.5, 2., 5.] {
        let mut l = Lab::new();
        l.world.set_global(g);
        l.speed = 48.;
        l.click_add = true;
        l.custom_mass = 5.;
        l.custom_speed = 0.;
        l.place([100., 200.]);
        l.custom_mass = 3.25;
        l.custom_speed = 173.;
        l.place([300., 200.]);
        l.random_ball().unwrap();
        l.custom_mass = 17.;
        l.custom_speed = 55.;
        for _ in 0..2 {
            l.toggle();
            let a = &l.world.balls;
            assert_eq!(a[0].mass_at(g), 5.);
            assert_eq!(a[0].v, [0., 0.]);
            assert_eq!(a[1].mass_at(g), 3.25f64.max(g));
            assert!((a[1].v[0].hypot(a[1].v[1]) - 173.).abs() < 1e-9);
            assert_eq!(a[2].mass_at(g), g);
            l.toggle();
            l.place([600., 300.]);
            assert_eq!(l.world.balls[3].mass_at(g), 17.);
            assert!(l.mode == Mode::Pause);
            l.world.set_global(1.);
            assert_eq!(
                l.world.balls[0].mass_at(1.),
                if g > 0. { 5. / g } else { 6. }
            );
            l.world.set_global(g);
            l.restore();
        }
        l.erase(Hit::Point(0, [100., 200.]));
        l.toggle();
        assert_eq!(l.world.balls[0].mass_at(g), 3.25f64.max(g));
    }
}
#[test]
fn dynamic_floor_and_shape() {
    let mut l = Lab::new();
    l.click_add = true;
    l.custom_speed = 0.;
    l.world.set_global(2.);
    l.custom_mass = 0.1;
    l.place([350., 200.]);
    assert_eq!(l.custom_mass, 2.);
    assert!(!gold(l.point_units(0)));
    l.custom_mass = 16.;
    l.place([100., 200.]);
    assert!(gold(l.point_units(1)));
    assert_eq!(size_of_ball(l.point_units(1)), 11.);
    assert!(l.place([120., 200.]).unwrap().contains("已有球"));
    l.toggle();
    assert_eq!(l.world.balls[1].mass_at(2.), 16.);
    assert_eq!(l.world.balls[1].radius, 11.);
    l.toggle();
    l.world.set_global(4.);
    l.custom_mass = 3.;
    l.place([600., 300.]);
    assert_eq!(l.world.balls[2].mass_at(4.), 4.);
    assert_eq!(l.world.balls[1].mass_at(4.), 32.);
    l.world.set_global(0.);
    l.custom_mass = 0.;
    l.place([500., 500.]);
    assert_eq!(l.world.balls[3].units, 1.);
    l.custom_mass = 5.;
    l.place([600., 500.]);
    let b = &l.world.balls[4];
    assert_eq!(b.mass_at(0.), 5.);
    assert!(gold(b.units) && b.radius.is_finite());
}
#[test]
fn launch_sliders() {
    use eframe::App;
    let ctx = Context::default();
    let mut l = Lab::new();
    l.click_add = true;
    l.world.set_global(2.5);
    let screen = Rect::from_min_size(Pos2::ZERO, vec2(900., 565.));
    let frame = |lab: &mut Lab, events| {
        let mut input = RawInput {
            screen_rect: Some(screen),
            events,
            ..Default::default()
        };
        lab.raw_input_hook(&ctx, &mut input);
        let _ = ctx.run(input, |c| lab.draw(c));
    };
    frame(&mut l, vec![]);
    frame(&mut l, vec![]);
    let rail = |key: &str| ctx.data(|d| d.get_temp::<Rect>(Id::new(key)).unwrap());
    let mass = rail("初始质量");
    let speed = rail("初始速度");
    for r in [mass, speed, l.wheel_areas[0], l.wheel_areas[1]] {
        assert!(screen.contains_rect(r) && r.width() > 75.);
    }
    assert!(mass.right() < speed.left());
    assert_eq!(l.custom_mass, 2.5);
    let wheel = |l: &mut Lab, pos: Pos2, y: f32| {
        let mut input = RawInput {
            events: vec![
                Event::PointerMoved(pos),
                Event::MouseWheel {
                    unit: MouseWheelUnit::Line,
                    delta: vec2(0., y),
                    modifiers: Modifiers::NONE,
                },
            ],
            ..Default::default()
        };
        l.raw_input_hook(&ctx, &mut input);
        input.events.len()
    };
    assert_eq!(wheel(&mut l, mass.center(), 1.), 1);
    assert_eq!(l.custom_mass, 2.51);
    assert_eq!(wheel(&mut l, speed.center(), -1.), 1);
    assert_eq!(l.custom_speed, 79.);
    assert_eq!(wheel(&mut l, pos2(850., 200.), 1.), 2);
    let drag = |l: &mut Lab, r: Rect, forward: bool| {
        let mut a = r.left_center() + vec2(1., 0.);
        let mut b = r.right_center() - vec2(1., 0.);
        if !forward {
            std::mem::swap(&mut a, &mut b)
        }
        for (pos, pressed) in [(a, true), (b, false)] {
            frame(
                l,
                vec![
                    Event::PointerMoved(pos),
                    Event::PointerButton {
                        pos,
                        button: PointerButton::Primary,
                        pressed,
                        modifiers: Modifiers::NONE,
                    },
                ],
            );
        }
    };
    drag(&mut l, mass, true);
    assert_eq!(l.custom_mass, 100.);
    drag(&mut l, speed, true);
    assert_eq!(l.custom_speed, 2000.);
    drag(&mut l, mass, false);
    drag(&mut l, speed, false);
    assert_eq!((l.custom_mass, l.custom_speed), (2.5, 0.));
    l.world.set_global(4.);
    frame(&mut l, vec![]);
    wheel(&mut l, mass.center(), -1.);
    assert_eq!(l.custom_mass, 4.);
}
#[test]
fn rendered_ten_seconds() {
    let mut l = Lab::new();
    l.world.periodic = false;
    l.world.rate = 0.;
    l.points = vec![[100., 300.]];
    l.toggle();
    l.world.balls[0].v = [100., 0.];
    for _ in 0..1320 {
        l.world.step()
    }
    l.toggle();
    for value in [0, 17, 51, 90, 300] {
        l.trail = value;
        let ctx = Context::default();
        let output = ctx.run(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1280., 720.))),
                ..Default::default()
            },
            |ctx| {
                CentralPanel::default()
                    .frame(Frame::NONE)
                    .show(ctx, |ui| l.canvas(ui, vec2(1280., 720.)));
            },
        );
        let mut x = 1200f32;
        let mut dust = 1200f32;
        for s in output.shapes {
            match s.shape {
                Shape::LineSegment { points, .. } => {
                    x = x.min(points[1].x);
                }
                Shape::Circle(c) if c.radius == 1. => {
                    dust = dust.min(c.center.x);
                }
                _ => {}
            }
        }
        println!("trail {value} left {x} oldest particle x {dust}");
        assert!((x - (1200. - value as f32 * 100. / 30.)).abs() < 0.01);
        if value == 300 {
            assert!(dust < 221.);
        }
        if value == 0 {
            assert_eq!(dust, 1200.);
        }
    }
}

#[test]
fn wide_switches() {
    let ctx = Context::default();
    let mut l = Lab::new();
    l.world.periodic = false;
    let frame = |l: &mut Lab, events| {
        let _ = ctx.run(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(900., 565.))),
                events,
                ..Default::default()
            },
            |c| l.draw(c),
        );
    };
    for _ in 0..3 {
        frame(&mut l, vec![])
    }
    let rect = |key: &str| ctx.data(|d| d.get_temp::<Rect>(Id::new(key)).unwrap());
    let click = |l: &mut Lab, pt| {
        for pressed in [true, false] {
            frame(
                l,
                vec![
                    Event::PointerMoved(pt),
                    Event::PointerButton {
                        pos: pt,
                        button: PointerButton::Primary,
                        pressed,
                        modifiers: Default::default(),
                    },
                ],
            );
        }
    };
    let mut bottom = 0.;
    for key in ["elastic", "merge", "delete"] {
        let r = rect(key);
        assert!(r.width() >= 229. && r.height() >= 48. && r.top() > bottom && r.right() < 900.);
        bottom = r.bottom();
        let state = |l: &Lab| match key {
            "elastic" => l.world.elastic,
            "merge" => l.world.merge,
            _ => l.deleting,
        };
        let initial = state(&l);
        click(&mut l, r.min + vec2(8., 7.));
        assert_ne!(initial, state(&l));
        click(&mut l, r.max - vec2(8., 7.));
        assert_eq!(initial, state(&l));
    }
    let before = rect("playback");
    frame(
        &mut l,
        vec![
            Event::PointerMoved(pos2(760., 320.)),
            Event::MouseWheel {
                unit: MouseWheelUnit::Point,
                delta: vec2(0., -520.),
                modifiers: Modifiers::NONE,
            },
        ],
    );
    for _ in 0..64 {
        frame(&mut l, vec![])
    }
    let after = rect("playback");
    println!("playback before {before:?}, after {after:?}");
    assert!(after.bottom() < 540. && after.top() > 80. && after.top() < before.top());
    click(&mut l, after.right_center() - vec2(2., 0.));
    assert_eq!(l.playback, 4.);
}

#[test]
fn long_trail_load() {
    for n in [100usize, 400] {
        let mut l = Lab::new();
        l.world = World::new(777);
        l.world.mass = 0.;
        l.world.merge = false;
        l.world.elastic = false;
        l.trail = 300;
        l.points = (0..n)
            .map(|i| [20. + (i % 20) as f64 * 62., 20. + (i / 20) as f64 * 34.])
            .collect();
        l.toggle();
        for _ in 0..1320 {
            l.world.step();
        }
        l.toggle();
        let count: usize = l.world.balls.iter().map(|b| b.trail.len()).sum();
        assert!(count >= 300 * n);
        let ctx = Context::default();
        let mut times = vec![];
        for _ in 0..9 {
            let t = Instant::now();
            let output = ctx.run(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1220., 730.))),
                    ..Default::default()
                },
                |ctx| l.draw(ctx),
            );
            let _ = std::hint::black_box(ctx.tessellate(output.shapes, output.pixels_per_point));
            times.push(t.elapsed().as_secs_f64() * 1000.);
        }
        times.sort_by(f64::total_cmp);
        println!(
            "N={n} samples={count} raw_bytes={} frame_cpu_ms={:.3}",
            24 * count,
            times[4]
        );
    }
}

#[test]
fn range_switches() {
    let mut l = Lab::new();
    let ctx = Context::default();
    let frame = |l: &mut Lab, events| {
        let _ = ctx.run(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1220., 950.))),
                events,
                ..Default::default()
            },
            |c| l.draw(c),
        );
    };
    let click = |l: &mut Lab, key: &str| {
        let pt = ctx.data(|d| d.get_temp::<Rect>(Id::new(key)).unwrap().center());
        frame(l, vec![Event::PointerMoved(pt)]);
        for pressed in [true, false] {
            frame(
                l,
                vec![Event::PointerButton {
                    pos: pt,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Default::default(),
                }],
            );
        }
    };
    for _ in 0..10 {
        l.random_ball().unwrap();
    }
    frame(&mut l, vec![]);
    frame(&mut l, vec![]);
    for (name, expected) in [
        ("100 秒", 3000),
        ("1000 秒", 30000),
        ("10 秒", 300),
        ("1000 秒", 30000),
    ] {
        click(&mut l, name);
        assert_eq!((l.range, l.trail), (expected, expected));
    }
    l.random_ball().unwrap();
    frame(&mut l, vec![]);
    click(&mut l, "1000 秒");
    assert_eq!((l.points.len(), l.trail, l.range), (11, 300, 300));
    l.points.pop();
    l.world.periodic = false;
    l.world.rate = 40.;
    l.toggle();
    l.toggle();
    frame(&mut l, vec![]);
    click(&mut l, "100 秒");
    assert_eq!(l.trail, 3000);
    assert!(l.mode == Mode::Pause);
    l.toggle();
    l.advance(0.2);
    frame(&mut l, vec![]);
    assert!(l.world.balls.len() > 10 && l.trail == 300);
}
#[test]
fn zoom_region_input() {
    let mut l = Lab::new();
    l.set_area(4);
    let ctx = Context::default();
    let frame = |l: &mut Lab, events| {
        let _ = ctx.run(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1220., 730.))),
                events,
                ..Default::default()
            },
            |ctx| l.draw(ctx),
        );
    };
    for _ in 0..3 {
        frame(&mut l, vec![]);
    }
    let r = ctx.data(|d| d.get_temp::<Rect>(Id::new("viewport")).unwrap());
    let x = r.center() + vec2(90., 60.);
    let wheel = |v| {
        vec![
            Event::PointerMoved(x),
            Event::MouseWheel {
                unit: MouseWheelUnit::Point,
                delta: vec2(0., v),
                modifiers: Modifiers::NONE,
            },
        ]
    };
    let button = |pos, pressed| {
        vec![
            Event::PointerMoved(pos),
            Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            },
        ]
    };
    frame(&mut l, wheel(120.));
    assert!(l.zoom > 1.);
    frame(&mut l, button(x, true));
    frame(&mut l, button(x, false));
    assert_eq!(l.points.len(), 1);
    assert!((l.points[0][0] - 2560. - 90. * 5120. / r.width() as f64).abs() < 0.001);
    let y = x + vec2(45., 0.);
    for k in 0..3 {
        l.selecting = k == 1;
        l.deleting = k == 2;
        let a = l.visible[0].0;
        frame(&mut l, button(a, true));
        frame(
            &mut l,
            vec![Event::PointerMoved(y + vec2(0., k as f32 * 20.))],
        );
        frame(&mut l, button(y + vec2(0., k as f32 * 20.), false));
        assert_eq!(l.points.len(), 1);
        assert!(l.chosen.is_none());
    }
    l.deleting = false;
    l.toggle();
    l.set_area(1);
    assert_eq!(l.world.area, 4);
    let z = l.zoom;
    frame(&mut l, wheel(-120.));
    assert!(l.zoom < z);
    l.zoom_at(4., [150., 100.]);
    l.zoom_at(1., [0.; 2]);
    assert_eq!(l.pan, [0.; 2]);
    assert_eq!(l.zoom, 1.);
    frame(&mut l, wheel(120.));
    frame(&mut l, wheel(120.));
    assert!(l.zoom > z);
    l.toggle();
    l.set_area(2);
    assert_eq!(l.world.area, 4);
    frame(&mut l, wheel(-120.));
    assert!((l.zoom - z).abs() < 1e-8);
    l.zoom_at(1., [0.; 2]);
    assert_eq!(l.pan, [0.; 2]);
    l.restore();
    l.set_area(2);
    assert_eq!(l.world.area, 2);
}
#[test]
fn solid_trails() {
    for mode in 1..=4 {
        let mut l = Lab::new();
        l.world.periodic = false;
        l.world.rate = 0.;
        l.points = vec![[100., 300.]];
        l.toggle();
        l.world.balls[0].v = [100., 0.];
        for _ in 0..1320 {
            l.world.step()
        }
        l.toggle();
        l.world.precision = mode;
        for value in [0, 17, 51, 90, 300] {
            l.trail = value;
            let ctx = Context::default();
            let output = ctx.run(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1280., 720.))),
                    ..Default::default()
                },
                |ctx| {
                    CentralPanel::default()
                        .frame(Frame::NONE)
                        .show(ctx, |ui| l.canvas(ui, vec2(1280., 720.)));
                },
            );
            let mut x = 1200f32;
            let mut dust = 1200f32;
            for s in output.shapes {
                match s.shape {
                    Shape::LineSegment { points, stroke } => {
                        assert_eq!(stroke.color, Color32::from_rgb(85, 221, 208));
                        assert_eq!(stroke.width, 1.9);
                        x = x.min(points[1].x);
                    }
                    Shape::Circle(c) if c.radius == 1. => {
                        dust = dust.min(c.center.x);
                    }
                    _ => {}
                }
            }
            println!("trail {value} left {x} oldest particle x {dust}");
            assert!((x - (1200. - value as f32 * 100. / 30.)).abs() < 0.01);
            if value == 300 {
                assert_eq!(dust, 1200.);
            }
            if value == 0 {
                assert_eq!(dust, 1200.);
            }
        }
    }
}
#[test]
fn fold_interactions() {
    let ctx = Context::default();
    let mut l = Lab::new();
    let frame = |l: &mut Lab, events| {
        let _ = ctx.run(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1220., 730.))),
                events,
                ..Default::default()
            },
            |c| l.draw(c),
        );
    };
    frame(&mut l, vec![]);
    frame(&mut l, vec![]);
    let click = |l: &mut Lab, off: f32| {
        let pos = ctx
            .data(|d| d.get_temp::<Rect>(Id::new("head")).unwrap())
            .center()
            + vec2(0., off);
        for pressed in [true, false] {
            frame(
                l,
                vec![
                    Event::PointerMoved(pos),
                    Event::PointerButton {
                        pos,
                        button: PointerButton::Primary,
                        pressed,
                        modifiers: Modifiers::NONE,
                    },
                ],
            )
        }
        frame(l, vec![]);
    };
    click(&mut l, 30.);
    assert!(!l.folded);
    click(&mut l, 0.);
    assert!(l.folded);
    click(&mut l, 0.);
    assert!(!l.folded);
    assert!(l.points.is_empty());
    l.deleting = true;
    click(&mut l, 0.);
    assert!(l.folded);
}
