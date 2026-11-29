//! Painted pieces of the Scan screen: the progress ring, the sector map and the throughput sparkline.

use gpui::{canvas, fill, point, prelude::*, px, size, Bounds, PathBuilder, Pixels, Point, Rgba};

use crate::theme::Palette;

fn arc_points(c: Point<Pixels>, r: f32, from: f32, to: f32) -> Vec<Point<Pixels>> {
    let n = (((to - from).abs() / std::f32::consts::TAU) * 96.0)
        .ceil()
        .max(2.0) as usize;
    (0..=n)
        .map(|i| {
            let a = from + (to - from) * i as f32 / n as f32;
            point(c.x + px(r * a.cos()), c.y + px(r * a.sin()))
        })
        .collect()
}

/// A ring: the track, then the done part from 12 o'clock clockwise.
pub fn progress_ring(p: Palette, fraction: f32, diameter: f32, color: Rgba) -> impl IntoElement {
    let track = p.raised;
    canvas(
        |_, _, _| (),
        move |b: Bounds<Pixels>, _, window, _| {
            let c = b.center();
            let r = diameter / 2.0 - 8.0;
            let start = -std::f32::consts::FRAC_PI_2;
            for (from, to, col) in [
                (start, start + std::f32::consts::TAU, track),
                (
                    start,
                    start + std::f32::consts::TAU * fraction.clamp(0., 1.),
                    color,
                ),
            ] {
                if to - from < 0.001 {
                    continue;
                }
                let mut pb = PathBuilder::stroke(px(12.));
                let pts = arc_points(c, r, from, to);
                pb.move_to(pts[0]);
                for q in &pts[1..] {
                    pb.line_to(*q);
                }
                if let Ok(path) = pb.build() {
                    window.paint_path(path, col);
                }
            }
        },
    )
    .size(px(diameter))
}

/// Cell colour for a sector-map state: 0 unread, 1 read, 2 contains finds, 3 unreadable.
pub fn map_color(p: Palette, state: u8) -> Rgba {
    match state {
        1 => Palette::soft(p.accent, 0.55),
        2 => p.success,
        3 => p.danger,
        _ => p.map_unread,
    }
}

/// The whole disk as a grid of small cells, filled in as it is read.
pub fn sector_map(p: Palette, cells: Vec<u8>, height: f32) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |b: Bounds<Pixels>, _, window, _| {
            let n = cells.len().max(1);
            let w: f32 = b.size.width.into();
            let h: f32 = b.size.height.into();
            // Square-ish cells that fill the box.
            let cell = ((w * h) / n as f32).sqrt().max(2.0);
            let cols = (w / cell).floor().max(1.0) as usize;
            let cell = w / cols as f32;
            let gap = if cell > 5.0 { 1.0 } else { 0.0 };
            for (i, s) in cells.iter().enumerate() {
                let (x, y) = ((i % cols) as f32 * cell, (i / cols) as f32 * cell);
                if y + cell > h + 0.5 {
                    break;
                }
                let o = b.origin + point(px(x), px(y));
                window.paint_quad(fill(
                    Bounds {
                        origin: o,
                        size: size(px(cell - gap), px(cell - gap)),
                    },
                    map_color(p, *s),
                ));
            }
        },
    )
    .w_full()
    .h(px(height))
}

/// Read speed over the last minute: a line with the area under it.
pub fn sparkline(p: Palette, values: Vec<f32>, height: f32, color: Rgba) -> impl IntoElement {
    let area = Palette::soft(color, 0.15);
    let base = p.border2;
    canvas(
        |_, _, _| (),
        move |b: Bounds<Pixels>, _, window, _| {
            let n = values.len();
            let (x0, y0) = (b.origin.x, b.origin.y);
            let (w, h) = (b.size.width, b.size.height);
            let mut axis = PathBuilder::stroke(px(1.));
            axis.move_to(point(x0, y0 + h - px(0.5)));
            axis.line_to(point(x0 + w, y0 + h - px(0.5)));
            if let Ok(path) = axis.build() {
                window.paint_path(path, base);
            }
            if n < 2 {
                return;
            }
            let max = values.iter().cloned().fold(1.0_f32, f32::max);
            let pt = |i: usize, v: f32| {
                point(
                    x0 + w * (i as f32 / 59.0_f32.max((n - 1) as f32)),
                    y0 + px(2.) + (h - px(4.)) * (1.0 - v / max),
                )
            };
            let mut f = PathBuilder::fill();
            f.move_to(point(x0, y0 + h));
            for (i, v) in values.iter().enumerate() {
                f.line_to(pt(i, *v));
            }
            f.line_to(point(pt(n - 1, 0.).x, y0 + h));
            f.close();
            if let Ok(path) = f.build() {
                window.paint_path(path, area);
            }
            let mut s = PathBuilder::stroke(px(2.));
            s.move_to(pt(0, values[0]));
            for (i, v) in values.iter().enumerate().skip(1) {
                s.line_to(pt(i, *v));
            }
            if let Ok(path) = s.build() {
                window.paint_path(path, color);
            }
        },
    )
    .w_full()
    .h(px(height))
}
