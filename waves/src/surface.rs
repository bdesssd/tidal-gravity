use super::*;
fn marker(p: &Painter, at: Pos2, s: f32, b: &Ball) {
    let r = b.radius() as f32 * s;
    if b.tracked {
        p.circle_stroke(at, r + 5., Stroke::new(1.6f32, MINT));
    }
    p.circle_filled(at, r + 1.3, INK);
    p.circle_filled(at, r, MINT);
    p.circle_filled(
        at - vec2(0.35, 0.35) * s,
        r * 0.88,
        if b.merged { GOLD } else { WHITE },
    );
}
impl Wave {
    pub(super) fn draw_section(&self, p: Painter, r: Rect) {
        p.rect_filled(r, 12., INK);
        let scale = r.width() / (480. * self.span());
        self.section(&p, r, scale);
        p.rect_stroke(
            r,
            12.,
            Stroke::new(1f32, Color32::from_rgb(40, 56, 73)),
            StrokeKind::Inside,
        );
    }
    fn section(&self, p: &Painter, r: Rect, s: f32) {
        let first = self.balls.first().map_or(Vec2::ZERO, Ball::pos);
        let (origin, axis) = if let Some(b) = self.balls.iter().find(|b| b.tracked) {
            (b.pos(), Vec2::X)
        } else if let Some(second) = self.balls.get(1) {
            let d = second.pos() - first;
            if d.length() > 0.001 {
                ((first + second.pos()) * 0.5, d.normalized())
            } else {
                (first, Vec2::X)
            }
        } else {
            (first, Vec2::X)
        };
        let center = r.center();
        let origin = origin + self.cut_pan * axis;
        for i in -20..=20 {
            let x = center.x + ((i * 50) as f32 - self.cut_pan) * s;
            p.line_segment(
                [pos2(x, r.top() + 54.), pos2(x, r.bottom() - 32.)],
                Stroke::new(1f32, Color32::from_rgb(18, 33, 47)),
            );
        }
        for i in -24..24 {
            let a = center + vec2(i as f32 * 10. * s * self.span(), 0.);
            p.line_segment(
                [a, a + vec2(5.5 * s * self.span(), 0.)],
                Stroke::new(1.1f32, DIM),
            );
        }
        let line = |balls: &[Ball], col: Color32| {
            let data = grid_in(
                self.span(),
                balls,
                if self.interfere { &self.retired } else { &[] },
                Vec2::ZERO,
                self.c,
                self.f,
                self.time(),
                961,
                1,
                self.decay,
                Some((origin, axis)),
            );
            let path = data
                .iter()
                .enumerate()
                .map(|(i, z)| {
                    center
                        + vec2(
                            (i as f32 * 0.5 - 240.) * self.span(),
                            (-56. * z[0]).clamp(-113., 113.) * self.span(),
                        ) * s
                })
                .collect();
            p.add(Shape::line(path, Stroke::new(2.4f32, col)));
        };
        if self.interfere {
            line(&self.balls, MINT)
        } else {
            for (i, b) in self.balls.iter().chain(&self.retired).enumerate() {
                line(std::slice::from_ref(b), [MINT, PEACH, WHITE][i % 3]);
            }
        }
        for b in &self.balls {
            let d = b.pos() - origin;
            if d.dot(axis.rot90()).abs() < 0.05 {
                marker(p, center + vec2(d.dot(axis) * s, 0.), s, b)
            }
        }
        p.text(
            r.min + vec2(19., 16.),
            Align2::LEFT_TOP,
            if self.balls.is_empty() {
                "过原点的水平剖面"
            } else if self.balls.iter().any(|b| b.tracked) {
                "跟随球心的水平剖面"
            } else if self.balls.len() == 1 {
                "过球心的水平剖面"
            } else {
                "沿前两颗球的连线剖切"
            },
            FontId::proportional(14.),
            DIM,
        );
    }
}
