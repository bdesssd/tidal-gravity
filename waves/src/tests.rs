use super::*;
#[test]
fn orbit() {
    let mut b = demo();
    let mut min = 300f64;
    let mut max = 0f64;
    let energy = |a: &Ball| 0.5 * (a.u * a.u + a.v * a.v) - G / (4. * a.x.hypot(a.y));
    let e = energy(&b[0]);
    let mut err = 0f64;
    for _ in 0..5000 {
        step(&mut b, DT);
        assert_eq!(b[0].x, -b[1].x);
        min = min.min(2. * b[0].x.hypot(b[0].y));
        max = max.max(b[0].u.hypot(b[0].v));
        err = err.max((energy(&b[0]) / e - 1.).abs())
    }
    println!("min {min} vmax {max} energy {err}");
    assert!((min - 96.).abs() < 0.1 && err < 0.0001)
}
#[test]
fn delay_and_cancel() {
    let mut b = vec![Ball::new(vec2(-100., 0.), vec2(50., 0.), 1., 0.)];
    for _ in 0..500 {
        step(&mut b, DT)
    }
    let z = field(&b, 200., 1., 1., 3, 3);
    let expected = (2. * std::f32::consts::PI * (1. - 50. / 150.)).cos();
    assert!((z[4][0] - expected).abs() < 1e-4);
    assert_eq!(z[5][2], 0.);
    let mut other = b[0].clone();
    other.phase = 180.;
    b.push(other);
    let a = field(&b, 200., 1., 1., 3, 3)[4];
    assert!(a[0].hypot(a[1]) < 1e-5);
    b[1].phase = 0.;
    let a = field(&b, 200., 1., 1., 3, 3)[4];
    assert!((a[0].hypot(a[1]) - 2.).abs() < 1e-5)
}
#[test]
fn controls() {
    let mut w = Wave::new();
    assert!(w.edit && !w.run);
    w.add(vec2(60., 10.), vec2(0., 40.));
    assert!(w.balls[0].v > 31.);
    w.toggle();
    w.advance(0.05);
    w.add(vec2(-100., 0.), Vec2::ZERO);
    let a = w.balls.clone();
    w.interfere = false;
    w.toggle();
    w.advance(0.1);
    w.interfere = true;
    assert_eq!(a, w.balls);
    w.toggle();
    w.advance(0.1);
    assert_ne!(a, w.balls);
    w.reset();
    assert!(w.edit && w.balls.len() == 1 && w.tick == 0)
}
#[test]
fn multi() {
    let mut b = Vec::new();
    for i in 0..24 {
        let mut z = Ball::new(
            vec2(-200. + (i % 6) as f32 * 70., -90. + (i / 6) as f32 * 60.),
            Vec2::ZERO,
            1.,
            0.,
        );
        z.path.resize(3001, [z.x as f32, z.y as f32]);
        b.push(z)
    }
    let now = Instant::now();
    let z = field(&b, 200., 3.1, 6., 161, 97);
    println!("24 field {:?}", now.elapsed());
    assert!(z.iter().all(|v| v[2] == 24. && v[0].is_finite()));
}
#[test]
fn pointer_and_toggle() {
    let ctx = Context::default();
    let mut w = Wave::new();
    fn frame(ctx: &Context, w: &mut Wave, events: Vec<Event>) {
        let _ = ctx.run(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1250., 766.))),
                events,
                ..Default::default()
            },
            |c| w.draw(c),
        );
    }
    let click = |w: &mut Wave, pos: Pos2, end: Pos2| {
        frame(&ctx, w, vec![Event::PointerMoved(pos)]);
        for (pressed, at) in [(true, pos), (false, end)] {
            frame(
                &ctx,
                w,
                vec![
                    Event::PointerMoved(at),
                    Event::PointerButton {
                        pos: at,
                        button: PointerButton::Primary,
                        pressed,
                        modifiers: Default::default(),
                    },
                ],
            );
        }
    };
    frame(&ctx, &mut w, vec![]);
    frame(&ctx, &mut w, vec![]);
    click(&mut w, pos2(200., 250.), pos2(200., 250.));
    assert_eq!(w.balls.len(), 1);
    click(&mut w, pos2(700., 250.), pos2(700., 320.));
    assert_eq!(w.balls.len(), 2);
    assert!(w.balls[1].v > 31.);
    w.toggle();
    w.advance(0.08);
    let center = ctx.data(|d| d.get_temp::<Rect>(Id::new("toggle")).unwrap().center());
    println!("toggle {center:?}");
    assert!(center.x < 1250. && center.y < 766.);
    click(&mut w, center, center);
    assert!(!w.interfere && w.run && w.tick > 0);
    click(&mut w, pos2(340., 290.), pos2(340., 290.));
    assert_eq!(w.balls.len(), 3);
    w.toggle();
    let old = w.balls.clone();
    click(&mut w, center, center);
    assert!(w.interfere && !w.run);
    let pt = ctx.data(|d| d.get_temp::<Rect>(Id::new("decay")).unwrap().center());
    assert!(w.decay);
    click(&mut w, pt, pt);
    assert!(!w.decay);
    w.gravity = 0.12917;
    let tick = w.tick;
    for (side, x) in [(true, 330.), (false, 225.)] {
        let pos = pos2(x, 38.);
        click(&mut w, pos, pos);
        assert_eq!(w.side, side);
        assert_eq!(w.gravity, 0.12917);
        assert_eq!(tick, w.tick);
        assert!(!w.run);
        frame(&ctx, &mut w, vec![]);
        assert_eq!(old, w.balls);
    }
    click(&mut w, pt, pt);
    assert!(w.decay);
    assert_eq!(old, w.balls);
    let rect = |key: &str| ctx.data(|d| d.get_temp::<Rect>(Id::new(key)).unwrap().center());
    let p = rect("speed");
    click(&mut w, p, p);
    assert!(w.playback > 1.9 && w.playback < 2.3);
    assert!(!w.run);
    for key in ["elastic", "merge"] {
        let a = rect(key);
        click(&mut w, a, a);
    }
    assert!(w.elastic && w.merge);
    assert_eq!(w.balls, old);
    w.toggle();
    let a = p + vec2(60., 0.);
    click(&mut w, a, a);
    assert!(w.playback > 3.9 && w.run);
}
#[test]
fn rates() {
    let mut reference = Wave::new();
    assert_eq!(reference.playback, 1.);
    reference.demo();
    for _ in 0..4 {
        reference.advance(0.0625)
    }
    assert_eq!(reference.tick, 100);
    for (rate, frames) in [(0.25, 16), (0.5, 8), (1., 4), (2., 2), (4., 1)] {
        let mut w = Wave::new();
        w.demo();
        w.playback = rate;
        for _ in 0..frames {
            w.advance(0.0625)
        }
        assert_eq!(w.tick, reference.tick);
        assert_eq!(w.balls, reference.balls);
        assert_eq!(
            (w.c, w.f, w.speed),
            (reference.c, reference.f, reference.speed)
        );
        assert_eq!(
            sample(&w.balls, w.c, w.f, w.time(), 41, 25, true, None),
            sample(
                &reference.balls,
                reference.c,
                reference.f,
                reference.time(),
                41,
                25,
                true,
                None
            )
        );
    }
    let mut w = Wave::new();
    w.demo();
    w.advance(0.001);
    w.toggle();
    let state = w.balls.clone();
    w.playback = 4.;
    w.advance(0.1);
    assert_eq!(state, w.balls);
    assert_eq!(w.tick, 0);
    w.toggle();
    w.advance(0.000375);
    assert_eq!(w.tick, 1);
}
#[test]
fn attenuation() {
    let fixed = |x: f32, phase: f64| {
        let mut b = Ball::new(vec2(x, 0.), Vec2::ZERO, 1., phase);
        b.path.resize(3001, [x, 0.]);
        b
    };
    let f = |b: &[Ball], decay: bool| sample(b, 200., 2., 3., 3, 3, decay, None)[4][0];
    let a = fixed(-100., 0.);
    let mut b = fixed(100., 0.);
    assert_eq!(decay_at(0., true), 1.);
    let w = (-410f32 / 250.).exp() / (1. + 410f32 / 50.).sqrt();
    assert!((w - decay_at(240., true)).abs() < 1e-6);
    let one = f(&[a.clone()], true);
    assert!((one - decay_at(100., true)).abs() < 1e-6);
    assert!((2. * one - f(&[a.clone(), b.clone()], true)).abs() < 1e-6);
    b.phase = 180.;
    assert!(f(&[a.clone(), b], true).abs() < 1e-6);
    let b = fixed(200., 180.);
    assert!(f(&[a.clone(), b.clone()], false).abs() < 1e-6);
    let partial = f(&[a, b], true);
    assert!((partial - one + decay_at(200., true)).abs() < 1e-6);
    println!("A100 {one} A240 {w} same {} unequal {partial}", 2. * one);
}
#[test]
fn delayed_moving() {
    let mut b = vec![Ball::new(vec2(-100., 0.), vec2(50., 0.), 1., 0.)];
    for _ in 0..500 {
        step(&mut b, DT)
    }
    let z = sample(&b, 200., 1., 1., 3, 3, true, None)[4];
    assert!((z[0].hypot(z[1]) - decay_at(200. / 3., true)).abs() < 1e-5);
}
#[test]
fn switches_and_impacts() {
    for merge in [false, true] {
        for elastic in [false, true] {
            for fast in [false, true] {
                let speed = if fast { 8000. } else { 20. };
                let mut balls = vec![
                    Ball::new(vec2(-5.01, 0.), vec2(speed, 0.), 1., 0.),
                    Ball::new(vec2(5.01, 0.), vec2(-speed, 0.), 1., 180.),
                ];
                let mut old = vec![];
                dynamics(&mut balls, &mut old, elastic, merge);
                if merge && !fast {
                    assert_eq!(balls.len(), 1);
                    assert!(balls[0].merged);
                    assert_eq!(balls[0].m, 2.);
                } else {
                    assert_eq!(balls.len(), 2);
                    assert_eq!(balls[0].u < 0., elastic);
                    if fast {
                        assert_eq!(balls[0].x < 0., elastic)
                    }
                }
            }
        }
    }
}
#[test]
fn merge_waves() {
    let mut w = Wave::new();
    w.merge = true;
    w.balls = vec![
        Ball::new(vec2(-7.3125, 0.), vec2(15., 0.), 2., 0.),
        Ball::new(vec2(4., 0.), vec2(-6., 0.), 1., 180.),
    ];
    w.balls[1].tracked = true;
    for b in &mut w.balls {
        b.path.resize(1001, [b.x as f32, 0.])
    }
    w.toggle();
    w.advance(DT / 0.8);
    assert_eq!(w.balls.len(), 1);
    let b = &w.balls[0];
    assert!(b.tracked && b.merged);
    assert_eq!(b.m, 3.);
    assert!((b.u * b.m - 24.).abs() < 1e-9);
    assert!((b.x - (-3.5416666666666665 + 8. * DT)).abs() < 1e-9);
    assert_eq!(b.path.len(), 1);
    assert_eq!(w.retired.len(), 2);
    assert!((b.radius() - 5. * 3f64.cbrt()).abs() < 1e-9);
    for _ in 0..5 {
        w.advance(0.1)
    }
    let d = grid(
        &[],
        &w.retired,
        Vec2::ZERO,
        200.,
        2.,
        w.time(),
        5,
        3,
        true,
        None,
    );
    assert_eq!(d[7][2], 0.);
    assert_eq!(d[8][2], 2.);
    assert_eq!(w.retired[0].path[w.retired[0].end], [-7.3125, 0.]);
    let direct = grid(
        &w.balls,
        &w.retired,
        Vec2::ZERO,
        200.,
        2.,
        w.time(),
        5,
        3,
        true,
        None,
    );
    let shifted = grid(
        &w.balls,
        &w.retired,
        vec2(120., 0.),
        200.,
        2.,
        w.time(),
        5,
        3,
        true,
        None,
    );
    assert_eq!(direct[8], shifted[7]);
    for _ in 0..76 {
        w.advance(0.1)
    }
    assert!(w.retired.is_empty());
    w.reset();
    assert_eq!(w.camera, Vec2::ZERO);
    assert!(!w.picking)
}
#[test]
fn camera_independent() {
    let mut a = Wave::new();
    a.demo();
    let mut b = Wave::new();
    b.demo();
    a.picking = true;
    a.pick(a.balls[0].pos());
    assert!(a.balls[0].tracked && !a.picking);
    a.follow(0.05);
    assert!(a.camera.x < 0. && a.camera.x > -144.);

    let d = a.balls[1].pos() - a.camera;
    a.pick(d);
    assert!(a.balls[1].tracked && !a.balls[0].tracked);
    for _ in 0..20 {
        a.advance(0.05);
        a.follow(0.05);
        b.advance(0.05);
    }
    let p = vec2(0., 80.);
    a.add(p, Vec2::ZERO);
    b.add(p, Vec2::ZERO);
    for (x, y) in a.balls.iter().zip(&b.balls) {
        assert_eq!((x.x, x.y, x.u, x.v, &x.path), (y.x, y.y, y.u, y.v, &y.path));
    }
    a.reset();
    assert_eq!(a.camera, Vec2::ZERO);
    assert!(a.balls.iter().all(|z| !z.tracked));
}
#[test]
fn world_edges_and_slots() {
    for p in [vec2(480., 384.), vec2(-480., -384.)] {
        assert!(!Ball::new(p, Vec2::ZERO, 1., 0.).outside_world());
    }
    for p in [
        vec2(480.1, 0.),
        vec2(-480.1, 0.),
        vec2(0., 384.1),
        vec2(0., -384.1),
    ] {
        assert!(Ball::new(p, Vec2::ZERO, 1., 0.).outside_world())
    }
    let mut w = Wave::new();
    w.camera = vec2(479., 0.);
    for i in 0..LIMIT - 1 {
        w.balls.push(Ball::new(
            vec2(-400. + i as f32 * 15., 0.),
            Vec2::ZERO,
            1.,
            0.,
        ));
    }
    w.balls
        .push(Ball::new(vec2(479.9, 0.), vec2(150., 0.), 1., 0.));
    w.balls.last_mut().unwrap().tracked = true;
    w.picking = true;
    w.elastic = true;
    w.merge = true;
    w.toggle();
    w.advance(DT / 0.8);
    assert_eq!(w.balls.len(), 23);
    assert_eq!(w.retired.len(), 1);
    assert!(!w.picking && !w.retired[0].tracked);
    assert!(w.follow(0.04) && w.camera.x < 479.);
    for _ in 0..120 {
        w.follow(0.05);
    }
    assert_eq!(w.camera, Vec2::ZERO);
    w.add(vec2(120., 50.), Vec2::ZERO);
    assert_eq!(w.balls.len(), 24);
    let mut expected = w.balls.clone();
    dynamics(&mut expected, &mut vec![], true, true);
    w.advance(DT / 0.8);
    assert_eq!(w.balls, expected);
}
#[test]
fn after_exit() {
    let mut w = Wave::new();
    w.c = 200.;
    w.f = 2.;
    w.balls
        .push(Ball::new(vec2(0., 0.), vec2(160., 0.), 1., 0.));
    w.toggle();
    for _ in 0..37 {
        w.advance(0.1)
    }
    assert_eq!(w.balls.len(), 1);
    w.advance(0.1);
    assert!(w.balls.is_empty());
    assert_eq!(w.retired.len(), 1);
    let exit = w.retired[0].path[w.retired[0].end];
    assert!(exit[0] >= 480. && exit[0] < 480.33);
    w.toggle();
    let n = w.tick;
    w.advance(0.1);
    assert_eq!(w.tick, n);
    for view in [false, true] {
        for interference in [false, true] {
            w.side = view;
            w.interfere = interference;
            let ctx = Context::default();
            let _ = ctx.run(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1250., 766.))),
                    ..Default::default()
                },
                |ctx| w.draw(ctx),
            );
        }
    }
    w.toggle();
    for _ in 0..17 {
        w.advance(0.1)
    }
    w.toggle();
    w.side = false;
    w.interfere = true;
    w.decay = false;
    let ctx = Context::default();
    let output = ctx.run(
        RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1250., 766.))),
            ..Default::default()
        },
        |ctx| w.draw(ctx),
    );
    let segments = output
        .shapes
        .iter()
        .filter(|s| matches!(s.shape, Shape::LineSegment { .. }))
        .count();
    println!("after exit: {segments} line segments, no active balls");
    assert!(segments > 100);
    w.toggle();
    // At time 4.4, a wave emitted around 2.44 reaches the origin after traveling ~391.
    for decay in [false, true] {
        let a = grid(
            &w.balls,
            &w.retired,
            Vec2::ZERO,
            w.c,
            w.f,
            w.time(),
            3,
            3,
            decay,
            None,
        );
        assert_eq!(a[4][2], 1.);
        let amp = a[4][0].hypot(a[4][1]);
        assert!((amp - decay_at(391.1111, decay)).abs() < 1e-4);
        println!("post-exit distance 391.11 decay={decay}: amp={amp}");
        let z = grid(
            &w.balls,
            &w.retired,
            vec2(480., 0.),
            w.c,
            w.f,
            w.time(),
            3,
            3,
            decay,
            None,
        );
        assert_eq!(z[4], [0.; 3]);
    }
    assert_eq!(exit, w.retired[0].path[w.retired[0].end]);
    for _ in 0..60 {
        w.advance(0.1)
    }
    assert!(w.retired.is_empty());
    assert!(w.balls.is_empty());
    w.add(Vec2::ZERO, Vec2::ZERO);
    assert_eq!(w.balls.len(), 1);
    assert!(w.run);
}
#[test]
fn gravity_settings() {
    for scale in [0., 0.001, 0.12917, 1., 100.] {
        let mut w = Wave::new();
        w.gravity = scale;
        w.balls = vec![
            Ball::new(vec2(-100., 0.), Vec2::ZERO, 1., 0.),
            Ball::new(vec2(100., 0.), Vec2::ZERO, 1., 0.),
        ];
        w.toggle();
        w.advance(DT / 0.8);
        let a = w.balls[0].u / DT;
        println!("gravity {scale} a={a}");
        assert!((a - G * scale / 40000.).abs() < 0.001 * a + 1e-12);
        assert_eq!(w.balls[0].path.len(), 2);
        assert_eq!(w.balls[0].m, 1.);
        let mut pair = vec![
            Ball::new(vec2(-5., 0.), vec2(50., 0.), 1., 0.),
            Ball::new(vec2(5., 0.), vec2(-50., 0.), 1., 0.),
        ];
        advance_physics(&mut pair, &mut vec![], false, true, scale);
        assert_eq!(pair.len(), if scale < 0.01 { 2 } else { 1 });
    }
}
#[test]
fn extreme_close() {
    let mut w = Wave::new();
    w.gravity = 100.;
    w.balls = vec![
        Ball::new(vec2(-50., 0.), Vec2::ZERO, 1., 0.),
        Ball::new(vec2(50., 0.), Vec2::ZERO, 1., 0.),
    ];
    w.toggle();
    let mut min = 100.;
    let mut peak = 0.;
    let mut max_err = 0.;
    for _ in 0..500 {
        w.advance(DT / 0.8);
        assert_eq!(w.balls.len(), 2);
        let a = &w.balls[0];
        let r = a.x.abs() * 2.;
        let potential = if r >= 4. {
            -1. / r
        } else {
            -0.375 + r * r / 128.
        };
        let e = a.u * a.u + 100. * G * potential;
        assert!(e.is_finite());
        max_err = f64::max(max_err, (e / (-G) - 1.).abs());
        min = f64::min(min, r);
        peak = f64::max(peak, a.u.abs());
    }
    println!("100x repeated head-on min {min} vmax {peak} max rel E {max_err}");
    assert_eq!(w.balls[0].path.len(), 501);
    assert_eq!(w.tick, 500);
    assert!(min < 4. && peak > 5300. && max_err < 0.005);
}
#[test]
fn gravity_ui() {
    let ctx = Context::default();
    let mut w = Wave::new();
    w.demo();
    w.toggle();
    let snapshot = w.balls.clone();
    let render = |w: &mut Wave, events| {
        let _ = ctx.run(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1250., 766.))),
                events,
                ..Default::default()
            },
            |c| w.draw(c),
        );
    };
    let rect = |name: &str| ctx.data(|d| d.get_temp::<Rect>(Id::new(name)).unwrap());
    let click = |w: &mut Wave, pos: Pos2| {
        render(w, vec![Event::PointerMoved(pos)]);
        for pressed in [true, false] {
            render(
                w,
                vec![Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Default::default(),
                }],
            );
        }
    };
    render(&mut w, vec![]);
    render(&mut w, vec![]);
    let bar = rect("gslide");
    let input = rect("gin");
    println!("bar {bar:?} input {input:?}");
    click(&mut w, bar.left_center() + vec2(2., 0.));
    assert_eq!(w.gravity, 0.);
    click(&mut w, bar.right_center() - vec2(2., 0.));
    assert_eq!(w.gravity, 100.);
    click(&mut w, rect("greset").center());
    assert_eq!(w.gravity, 1.);
    for (s, expected) in [("0.12917", 0.12917), ("0.001", 0.001)] {
        click(&mut w, rect("gin").center());
        render(&mut w, vec![]);
        render(&mut w, vec![Event::Text(s.to_owned())]);
        render(
            &mut w,
            vec![Event::Key {
                key: Key::Enter,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Default::default(),
            }],
        );
        render(&mut w, vec![]);
        assert_eq!(w.gravity, expected);
    }
    assert!(!w.run);
    assert_eq!(w.balls, snapshot);
    w.toggle();
    click(&mut w, rect("greset").center());
    assert_eq!(w.gravity, 1.);
    assert!(w.run);
    assert_eq!((w.playback, w.c, w.f, w.speed), (1., 200., 3.1, 32.));
}
#[test]
fn zoom_physics() {
    for a in [1., 2., 4.] {
        let mut w = Wave::new();
        w.region(a);
        w.demo();
        let mut fixed = Wave::new();
        fixed.region(a);
        fixed.demo();
        w.region(2.);
        assert_eq!(w.area, a);
        for i in 0..16 {
            w.side = i % 2 == 0;
            w.zoom_at(if i % 3 == 0 { 8. } else { 2. }, vec2(50., 15.));
            w.advance(0.07);
            fixed.advance(0.07);
            assert_eq!(w.balls, fixed.balls);
            assert_eq!(w.retired, fixed.retired);
        }
        let anchor = vec2(55., -24.);
        let g = grid_in(
            2.,
            &w.balls,
            &[],
            anchor,
            w.c,
            w.f,
            w.time(),
            5,
            5,
            true,
            None,
        );
        let cut = grid_in(
            0.5,
            &w.balls,
            &[],
            Vec2::ZERO,
            w.c,
            w.f,
            w.time(),
            5,
            1,
            true,
            Some((anchor, Vec2::X)),
        );
        assert_eq!(g[12], cut[2]);
        assert_eq!(
            g[12],
            grid_in(
                1.,
                &w.balls,
                &[],
                anchor,
                w.c,
                w.f,
                w.time(),
                5,
                5,
                true,
                None
            )[12]
        );
        w.toggle();
        w.region(1.);
        assert_eq!(w.area, a);
        w.reset();
        w.gravity = 0.;
        w.layout.clear();
        w.reset();
        w.speed = 0.;
        w.add(vec2(240. * a + 240., 0.), Vec2::ZERO);
        w.add(vec2(0., 144. * a + 241.), Vec2::ZERO);
        w.toggle();
        w.advance(0.01);
        assert_eq!(w.balls.len(), 1);
        assert_eq!(w.retired.len(), 1);
    }
}
#[test]
fn zoom_pointer() {
    let ctx = Context::default();
    let mut w = Wave::new();
    w.region(4.);
    w.gravity = 0.;
    w.speed = 0.;
    let frame = |w: &mut Wave, events| {
        let _ = ctx.run(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1250., 766.))),
                events,
                ..Default::default()
            },
            |ctx| w.draw(ctx),
        );
    };
    for _ in 0..3 {
        frame(&mut w, vec![]);
    }
    let r = ctx.data(|d| d.get_temp::<Rect>(Id::new("wave_view")).unwrap());
    let x = r.center() + vec2(80., 65.);
    let wheel = |y| {
        vec![
            Event::PointerMoved(x),
            Event::MouseWheel {
                unit: MouseWheelUnit::Point,
                delta: vec2(0., y),
                modifiers: Modifiers::NONE,
            },
        ]
    };
    let press = |pos, button, pressed| {
        vec![
            Event::PointerMoved(pos),
            Event::PointerButton {
                pos,
                button,
                pressed,
                modifiers: Modifiers::NONE,
            },
        ]
    };
    frame(&mut w, wheel(140.));
    for p in [true, false] {
        frame(&mut w, press(x, PointerButton::Primary, p));
    }
    let expected = (x - r.center()) * (1920. / r.width());
    assert!((expected - w.balls[0].pos()).length() < 0.001);
    w.toggle();
    let z = w.zoom;
    frame(&mut w, wheel(-90.));
    assert!(w.zoom < z && w.run);
    frame(&mut w, wheel(90.));
    assert!((w.zoom - z).abs() < 1e-5);
    let y = x + vec2(30., 25.);
    for side in [false, true] {
        w.side = side;
        let old = if side { w.cut_pan } else { w.pan.x };
        frame(&mut w, press(x, PointerButton::Secondary, true));
        frame(&mut w, vec![Event::PointerMoved(y)]);
        frame(&mut w, press(y, PointerButton::Secondary, false));
        assert!((if side { w.cut_pan } else { w.pan.x }) < old);
        assert_eq!(w.balls.len(), 1);
        if !side {
            w.picking = true;
            for p in [true, false] {
                frame(&mut w, press(y, PointerButton::Primary, p));
            }
            assert!(w.balls[0].tracked);
        }
    }
    w.zoom_at(1., Vec2::ZERO);
    assert!(w.run);
    assert_eq!(w.pan, Vec2::ZERO);
    assert_eq!(w.cut_pan, 0.);
}
