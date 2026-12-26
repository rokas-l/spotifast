//! Custom build: how the pictures move. A picture is shown on a coarse grid;
//! each scene says how far every corner is pushed and how brightly it is
//! lit, from the time alone, so the frame rate never changes the movement.
//!
//! Three things do the work. Water is a few waves whose crests lie closer
//! together towards the horizon, as they do in perspective. Branches, palms
//! and grass bend more the farther they are from where they stand, and a
//! gust reaches them one after the other. Clouds drift: the picture is shown
//! twice, each copy carried along and set back only while the other hides
//! it, so they travel for ever and never jump.

use super::{Backdrop, additive, smooth};
use egui::{Color32, Mesh, Pos2, Rect, TextureId, Vec2, pos2, vec2};
use std::f32::consts::{PI, TAU};

/// How much of the picture is left over at the edges for it to move in.
const ZOOM: f32 = 1.07;
const ASPECT: f32 = 16.0 / 9.0;
/// How far the picture leans with the mouse at 100%, as a share of it.
pub(super) const LEAN: f32 = 0.008;
/// How far a drifting cloud is carried before its copy takes over. With the
/// lean at its most this just stays inside the picture.
const DRIFT: f32 = 0.030;

/// Which part of the picture the window shows, and where it leans.
#[derive(Clone, Copy)]
pub(super) struct View {
    pub rect: Rect,
    /// The share of the picture's width and height in view.
    span: Vec2,
    pub lean: Vec2,
}

impl View {
    pub fn new(rect: Rect, lean: Vec2) -> Self {
        let aspect = rect.width() / rect.height().max(1.0);
        let span = if aspect > ASPECT { vec2(1.0, ASPECT / aspect) } else { vec2(aspect / ASPECT, 1.0) };
        Self { rect, span: span / ZOOM, lean }
    }
    /// The place in the picture under a place in the window, both 0..1.
    pub fn uv(&self, at: Vec2) -> Pos2 {
        pos2(0.5, 0.5) + (at - vec2(0.5, 0.5)) * self.span + self.lean
    }
    /// Where in the window a place in the picture is.
    pub fn place(&self, uv: Pos2) -> Pos2 {
        let at = (uv - pos2(0.5, 0.5) - self.lean) / self.span + vec2(0.5, 0.5);
        self.rect.min + at * self.rect.size()
    }
    /// How large something in the picture is in the window, next to a window
    /// that shows it at 1080 lines.
    pub fn scale(&self) -> f32 {
        self.rect.height() / self.span.y / 1080.0
    }
}

/// The wind's own time: it runs on for ever, now faster, now slower, so what
/// it carries speeds up in a gust and never turns back.
pub(super) fn wind(t: f32) -> f32 {
    t + 1.7 * (t * 0.23).sin() + 0.8 * (t * 0.47 + 1.3).sin()
}

/// How hard it blows at `u` across the picture, 0.2 to 1: gusts cross it.
fn gust(u: f32, t: f32) -> f32 {
    let wave = 0.55 * (t * 0.29 - u * 2.3).sin() + 0.30 * (t * 0.17 - u * 1.1 + 2.0).sin() + 0.15 * (t * 0.61 - u * 4.0).sin();
    0.2 + 0.8 * smooth(0.5 + 0.55 * wave)
}

/// Close to the horizon the waves run together; this is where that stops.
const HAZE: f32 = 0.06;

/// Waves at depth `d`, 0 at the horizon to 1 at the viewer: how far they
/// push the picture there, in shares of their height, and how they leave
/// out the shade between them, 0..1.
fn waves(u: f32, d: f32, t: f32) -> (Vec2, f32) {
    if d <= 0.0 {
        return (Vec2::ZERO, 0.0);
    }
    let far = (d + HAZE).ln();
    let a = far * 7.0 - t * 1.05 + u * 5.0 + 0.8 * (u * 7.0 + t * 0.21).sin();
    let b = far * 11.5 - t * 1.63 - u * 8.0 + 1.3;
    let c = far * 4.0 - t * 0.57 + u * 2.3 + 0.7 * (t * 0.13).sin();
    let push = vec2(0.45 * a.cos() + 0.35 * b.sin() + 0.2 * c.cos(), 0.55 * a.sin() + 0.25 * b.sin() + 0.35 * c.sin());
    let shade = 0.5 - 0.45 * a.cos() * 0.5 - 0.2 * b.cos() * 0.5 - 0.35 * c.cos() * 0.5;
    (push * d, shade * smooth(d * 5.0))
}

/// A branch or a crown in the wind: it leans over with the gust, swings
/// about that, and its leaves flutter.
fn sway(uv: Pos2, t: f32) -> Vec2 {
    let (u, v) = (uv.x, uv.y);
    let blow = gust(u, t);
    vec2(
        blow * (0.55 + 0.45 * (t * 0.83 - u * 2.6 + v * 1.4).sin()) + 0.16 * blow * (t * 2.1 + u * 11.0 + v * 7.0).sin() - 0.35,
        blow * (0.34 * (t * 1.04 - u * 3.4 + v * 2.2 + 1.1).sin() + 0.13 * (t * 2.45 + u * 9.0 - v * 8.0).sin()),
    )
}

/// Where each picture's water begins, down from its top.
pub(super) fn horizon(backdrop: Backdrop) -> Option<f32> {
    Some(match backdrop {
        Backdrop::OceanSunset => 0.592,
        Backdrop::PalmBeach => 0.654,
        Backdrop::SakuraDusk => 0.697,
        Backdrop::StarryNight | Backdrop::Constellation => 0.825,
        Backdrop::Aurora => 0.830,
        Backdrop::RainyCity => 0.662,
        _ => return None,
    })
}

/// How far the picture is pushed at `uv`, and how brightly it is lit there.
pub(super) fn motion(backdrop: Backdrop, uv: Pos2, t: f32) -> (Vec2, f32) {
    let (u, v) = (uv.x, uv.y);
    let water = |height: f32, sheen: f32| {
        let top = horizon(backdrop).unwrap_or(1.0);
        let (push, shade) = waves(u, ((v - top) / (1.0 - top)).clamp(0.0, 1.0), t);
        (push * height, 1.0 - sheen * shade)
    };
    match backdrop {
        Backdrop::OceanSunset => water(0.0115, 0.14),
        Backdrop::RainyCity => water(0.0060, 0.08),
        Backdrop::StarryNight | Backdrop::Constellation => water(0.0050, 0.05),
        Backdrop::Aurora => water(0.0060, 0.08),
        Backdrop::Sakura => (sway(uv, t) * 0.0078, 1.0),
        Backdrop::SakuraDusk => {
            // The tree on the right hangs over the lake; the hills stand still.
            let from = 0.50 + 0.18 * smooth((v - 0.52) / 0.10);
            let tree = smooth((u - from) / 0.08) * smooth((0.88 - v) / 0.06);
            let (push, light) = water(0.0060, 0.08);
            let held = 1.0 - 0.6 * smooth((u - 0.86) / 0.14);
            (sway(uv, t) * 0.0075 * tree * held + push * (1.0 - tree), 1.0 - (1.0 - light) * (1.0 - tree))
        }
        Backdrop::PalmBeach => {
            // The palms bend from their feet in the sand, each group in its
            // own time. Between them stand the sun and the open sea.
            let low = smooth((v - 0.46) / 0.08);
            let (left, right) = (smooth((0.485 - 0.10 * low - u) / 0.04), smooth((u - 0.545) / 0.04));
            let height = ((0.80 - v) / 0.72).clamp(0.0, 1.0).powf(1.7);
            let swing = |side: f32, late: f32| {
                let blow = gust(side, t);
                blow * (0.5 + 0.5 * (t * 0.71 - late).sin()) - 0.3 + 0.12 * blow * (t * 1.73 - late * 2.0).sin()
            };
            let bend = (swing(0.2, u * 1.5) * left + swing(0.8, 2.0 + u * 1.5) * right) * height * 0.0125;
            let fronds = (left + right) * smooth((0.50 - v) / 0.14) * gust(u, t) * 0.0021;
            let flutter = vec2((t * 2.2 + u * 21.0 + v * 9.0).sin(), (t * 1.9 - u * 25.0 + v * 6.0).sin()) * fronds;
            let deep = (v - 0.654) / (0.79 - 0.654);
            let open = smooth((u - 0.243) / 0.05) * smooth((0.79 - u) / 0.04) * smooth((1.0 - deep) * 3.0);
            let (push, shade) = waves(u, deep.clamp(0.0, 1.0), t);
            (vec2(bend, 0.0) + flutter + push * 0.0042 * open, 1.0 - 0.09 * shade * open)
        }
        Backdrop::Fireflies => {
            // Wind over the grass: it bends, and paler waves cross the hill.
            let deep = smooth((v - 0.575) / 0.36);
            let far = (v - 0.50).max(0.02).ln();
            let wave = (far * 5.5 - t * 0.95 + u * 6.0 + (u * 5.0 - t * 0.2).sin()).sin();
            let blow = gust(u, t);
            // And through the trees at either side.
            let trees = (smooth((0.25 - u) / 0.08) + smooth((u - 0.77) / 0.06)) * smooth((0.52 - v) / 0.14);
            (sway(uv, t) * (0.0058 * deep + 0.0017 * trees), 1.0 - 0.10 * (0.5 - 0.5 * wave) * blow * smooth((v - 0.57) / 0.08))
        }
        // Only the nearest trees, and only their tops.
        Backdrop::MistyPines => (sway(uv, t) * 0.0030 * smooth((v - 0.70) / 0.08) * smooth((1.02 - v) / 0.3), 1.0),
        _ => (Vec2::ZERO, 1.0),
    }
}

/// How fast the clouds drift at `uv` as a share of [`DRIFT`], none where
/// something in the sky stands still, and how long a carry takes in seconds.
fn drift(backdrop: Backdrop, uv: Pos2) -> Option<(Vec2, f32)> {
    let (u, v) = (uv.x, uv.y);
    // Around the sun nothing moves, or it would be carried along.
    let clear_of = |x: f32, y: f32| smooth((vec2((u - x) * ASPECT, v - y).length() - 0.055) / 0.16);
    Some(match backdrop {
        Backdrop::Sky => (vec2(1.0, 0.10 * (v - 0.5)) * (0.55 + 0.45 * (1.0 - v)), 26.0),
        Backdrop::OceanSunset => (vec2(0.8, 0.0) * smooth((0.585 - v) / 0.30) * clear_of(0.575, 0.541), 34.0),
        Backdrop::MistyPines => (vec2(0.8, 0.0) * smooth((0.44 - v) / 0.22) * clear_of(0.630, 0.360), 34.0),
        // Towards the viewer and past them, the near ones faster.
        Backdrop::AboveClouds => {
            let near = smooth((v - 0.45) / 0.45);
            (vec2(0.75 + 0.5 * (u - 0.5), 0.55 * near) * near, 24.0)
        }
        _ => return None,
    })
}

/// The part of the picture its clouds are in, top and bottom.
fn drifts_over(backdrop: Backdrop) -> Option<(f32, f32)> {
    Some(match backdrop {
        Backdrop::Sky => (0.0, 1.0),
        Backdrop::OceanSunset => (0.0, 0.592),
        Backdrop::MistyPines => (0.0, 0.44),
        Backdrop::AboveClouds => (0.45, 1.0),
        _ => return None,
    })
}

/// Where the two copies of a cloud are, and how much of the second shows.
fn carried(backdrop: Backdrop, uv: Pos2, t: f32) -> (Vec2, Vec2, f32) {
    let Some((way, seconds)) = drift(backdrop, uv) else { return (Vec2::ZERO, Vec2::ZERO, 0.0) };
    // Neighbouring places change copies at other times, so no moment shows.
    let late = 0.16 * (uv.x * 5.3 + uv.y * 3.1).sin() + 0.12 * (uv.x * 2.7 - uv.y * 6.7 + 1.0).sin();
    let turn = (t / seconds + late).rem_euclid(1.0);
    let other = (turn + 0.5).fract();
    // The clouds go right, so the picture is read ever farther left.
    let way = -way * DRIFT;
    (way * (turn - 0.5), way * (other - 0.5), smooth((2.0 * turn - 1.0).abs()))
}

/// Rows of a grid from the window's top to its bottom, as places in the
/// window 0..1. Under a horizon they gather towards it as the waves do.
fn rows(view: View, above: u32, below: u32, horizon: Option<f32>) -> Vec<f32> {
    let (top, bottom) = (view.uv(Vec2::ZERO).y, view.uv(vec2(0.0, 1.0)).y);
    let window = |v: f32| (v - top) / (bottom - top);
    let Some(line) = horizon.filter(|line| *line > top && *line < bottom) else {
        let count = above + below;
        return (0..=count).map(|i| i as f32 / count as f32).collect();
    };
    let mut rows: Vec<f32> = (0..above).map(|i| window(line) * i as f32 / above as f32).collect();
    let ratio = (1.0 + HAZE) / HAZE;
    rows.extend((0..below).map(|i| {
        let d = HAZE * ratio.powf(i as f32 / below as f32) - HAZE;
        window(line + (bottom - line) * d)
    }));
    rows.push(1.0);
    rows
}

/// One textured sheet over the window: `at` gives each corner of the grid
/// its place in the texture and its colour.
fn sheet(mesh: &mut Mesh, view: View, columns: u32, rows: &[f32], at: impl Fn(Pos2) -> (Pos2, Color32)) {
    let first = mesh.vertices.len() as u32;
    mesh.reserve_vertices((columns as usize + 1) * rows.len());
    mesh.reserve_triangles(columns as usize * rows.len() * 2);
    for row in rows {
        for column in 0..=columns {
            let place = vec2(column as f32 / columns as f32, *row);
            let (uv, color) = at(view.uv(place));
            mesh.vertices.push(egui::epaint::Vertex { pos: view.rect.min + place * view.rect.size(), uv, color });
        }
    }
    for row in 0..rows.len() as u32 - 1 {
        for column in 0..columns {
            let a = first + row * (columns + 1) + column;
            mesh.add_triangle(a, a + 1, a + columns + 1);
            mesh.add_triangle(a + 1, a + columns + 2, a + columns + 1);
        }
    }
}

/// White, or a film of the song's colour over the picture.
fn film(song: Color32, tint: u32) -> [f32; 3] {
    let [r, g, b, _] = song.to_srgba_unmultiplied().map(f32::from);
    let most = r.max(g).max(b).max(1.0);
    let much = tint.min(100) as f32 / 100.0 * 0.9;
    [r, g, b].map(|channel| 1.0 - much * (1.0 - channel / most))
}

fn lit(film: [f32; 3], light: f32, cover: f32) -> Color32 {
    let ink = film.map(|channel| (channel * light * cover * 255.0).round().clamp(0.0, 255.0) as u8);
    Color32::from_rgba_premultiplied(ink[0], ink[1], ink[2], (cover * 255.0).round() as u8)
}

/// The picture itself. `light` is how much of its light is left, 0..1:
/// dimming here costs nothing, where another layer would be drawn.
pub(super) fn plate(backdrop: Backdrop, texture: TextureId, view: View, t: f32, light: f32, song: Color32, tint: u32) -> Mesh {
    let film = film(song, tint);
    let mut mesh = Mesh::with_texture(texture);
    let detail = |n: u32| ((n as f32 * (0.55 + 0.45 * super::detail())).round() as u32).max(2);
    let (columns, above, below) = match backdrop {
        Backdrop::SnowyMountains | Backdrop::AboveClouds | Backdrop::Sky => (1, 1, 0),
        Backdrop::PalmBeach => (detail(46), detail(12), detail(12)),
        Backdrop::SakuraDusk => (detail(26), detail(10), detail(20)),
        Backdrop::Sakura | Backdrop::Fireflies => (detail(24), detail(20), 0),
        Backdrop::MistyPines => (detail(20), detail(16), 0),
        _ => (detail(22), 1, detail(26)),
    };
    let inside = |uv: Pos2| pos2(uv.x.clamp(0.0, 1.0), uv.y.clamp(0.0, 1.0));
    let (top, bottom) = (view.uv(Vec2::ZERO).y, view.uv(vec2(0.0, 1.0)).y);
    let window = |v: f32| ((v - top) / (bottom - top)).clamp(0.0, 1.0);
    let clouds = drifts_over(backdrop);
    // The rest of the picture, up to the clouds and no further: nothing is
    // painted under what covers it.
    let (from, to) = match clouds {
        None => (0.0, 1.0),
        Some((cloud, _)) if cloud > 0.0 => (0.0, window(cloud)),
        Some((_, cloud)) => (window(cloud), 1.0),
    };
    if to > from {
        let mut all = rows(view, above, below, horizon(backdrop));
        all.retain(|row| *row > from + 0.002 && *row < to - 0.002);
        all.insert(0, from);
        all.push(to);
        sheet(&mut mesh, view, columns, &all, |uv| {
            let (push, glow) = motion(backdrop, uv, t);
            (inside(uv + push), lit(film, light * glow, 1.0))
        });
    }
    if let Some((from, to)) = clouds {
        let count = detail(((to - from) * 18.0).round() as u32);
        let rows: Vec<f32> =
            (0..=count).map(|i| window(from) + (window(to) - window(from)) * i as f32 / count as f32).collect();
        for second in [false, true] {
            sheet(&mut mesh, view, detail(18), &rows, |uv| {
                let (first, other, shown) = carried(backdrop, uv, t);
                let glow = if backdrop == Backdrop::AboveClouds {
                    // Moonlight moving over them.
                    let near = smooth((uv.y - 0.45) / 0.4);
                    1.0 - 0.07 * near * (0.5 + 0.5 * (uv.x * 5.0 + uv.y * 9.0 - t * 0.16).sin())
                } else {
                    1.0
                };
                if second {
                    (inside(uv + other), lit(film, light * glow, shown))
                } else {
                    (inside(uv + first), lit(film, light * glow, 1.0))
                }
            });
        }
    }
    mesh
}

/// The aurora's curtains, taken off the picture without its stars and hung
/// over it again: they fold, slide and flare, while the stars stand still.
pub(super) fn curtains(texture: TextureId, view: View, t: f32, light: f32, song: Color32, tint: u32) -> Mesh {
    let film = film(song, tint);
    let mut mesh = Mesh::with_texture(texture);
    let columns = super::scaled(56).max(30);
    let bottom = view.place(pos2(0.0, 0.59)).y;
    let down = ((bottom - view.rect.top()) / view.rect.height()).clamp(0.05, 1.0);
    let rows: Vec<f32> = (0..=8).map(|i| down * i as f32 / 8.0).collect();
    for (part, way) in [(0.55, 1.0), (0.42, -0.7)] {
        sheet(&mut mesh, view, columns, &rows, |uv| {
            let (u, v) = (uv.x, uv.y);
            let t = t * way + 40.0 * (1.0 - way);
            let fold = (u * 8.0 + t * 0.27 + 0.9 * (u * 3.7 - t * 0.15).sin()).sin();
            let push = vec2(
                0.026 * fold + 0.009 * (u * 19.0 - t * 0.41).sin(),
                0.016 * (u * 6.0 - t * 0.19).sin() + 0.006 * fold,
            );
            let rays = 0.5 + 0.30 * (u * 9.0 - t * 0.45 + 1.6 * (u * 4.0 + t * 0.12).sin()).sin()
                + 0.20 * (u * 33.0 + t * 0.85 + 2.0 * (u * 7.0).sin()).sin();
            let high = 0.80 + 0.20 * (t * 0.22 + u * 5.0 - v * 3.0).sin();
            let hills = smooth((0.578 - v) / 0.05);
            let show = (part * (0.35 + 1.0 * rays) * high * hills).clamp(0.0, 1.0);
            // Brighter than it covers, so that a flare adds light.
            let ink = lit(film, light, show);
            let ink = Color32::from_rgba_premultiplied(ink.r(), ink.g(), ink.b(), (f32::from(ink.a()) * 0.72) as u8);
            (pos2((u + push.x).clamp(0.0, 1.0), (v + push.y).clamp(0.0, 0.572)), ink)
        });
    }
    mesh
}

/// A band of drifting fog: where it lies in the picture, how fine it is, how
/// fast it goes, how thick and what colour.
pub(super) struct Bank {
    pub top: f32,
    pub bottom: f32,
    pub fine: f32,
    pub pace: f32,
    pub thick: f32,
    pub ink: u32,
}

/// Fog and thin cloud, from one small tile of noise. Every band is two
/// layers of it at different speeds, so it changes shape as it goes and the
/// tile is never seen to come round.
pub(super) fn fog(texture: TextureId, view: View, t: f32, banks: &[Bank], light: f32) -> Mesh {
    let mut mesh = Mesh::with_texture(texture);
    let (top, bottom) = (view.uv(Vec2::ZERO).y, view.uv(vec2(0.0, 1.0)).y);
    let blown = wind(t * 0.7) / 0.7;
    for (i, bank) in banks.iter().enumerate() {
        let rows: Vec<f32> = (0..=8)
            .map(|row| bank.top + (bank.bottom - bank.top) * row as f32 / 8.0)
            .map(|v| ((v - top) / (bottom - top)).clamp(0.0, 1.0))
            .collect();
        let [r, g, b, _] = super::rgb(bank.ink).to_array().map(|c| f32::from(c) / 255.0);
        for (layer, pace, fine) in [(0.0, 1.0, 1.0), (1.0, 0.55, 1.7)] {
            sheet(&mut mesh, view, 6, &rows, |uv| {
                let along = ((uv.y - bank.top) / (bank.bottom - bank.top)).clamp(0.0, 1.0);
                let lift = 0.02 * (t * 0.05 + uv.x * 4.0 + layer * 2.0).sin();
                let at = pos2(
                    uv.x * bank.fine * fine - (blown * bank.pace * pace).fract() + i as f32 * 0.37 + layer * 0.51,
                    (uv.y + lift) * bank.fine * fine * 2.2 + i as f32 * 0.61 + layer * 0.29,
                );
                let show = bank.thick * (along * PI).sin().powi(2) * (1.0 - 0.35 * layer);
                (at, lit([r, g, b], light, show))
            });
        }
    }
    mesh
}

/// A soft-edged ellipse: solid out to `core` of its radius, then fading.
/// Small ones have fewer corners; nobody can see them.
pub(super) fn soft(mesh: &mut Mesh, centre: Pos2, radius: Vec2, core: f32, colour: Color32) {
    let sides = (5.0 + radius.max_elem() * 0.45).clamp(6.0, 14.0) as u32;
    let base = mesh.vertices.len() as u32;
    mesh.colored_vertex(centre, colour);
    for side in 0..sides {
        let (y, x) = (side as f32 / sides as f32 * TAU).sin_cos();
        let out = vec2(x * radius.x, y * radius.y);
        if core > 0.0 {
            mesh.colored_vertex(centre + out * core, colour);
        }
        mesh.colored_vertex(centre + out, Color32::TRANSPARENT);
    }
    if core > 0.0 {
        for side in 0..sides {
            let (a, b) = (base + 1 + side * 2, base + 1 + (side + 1) % sides * 2);
            mesh.add_triangle(base, a, b);
            mesh.add_triangle(a, a + 1, b);
            mesh.add_triangle(b, a + 1, b + 1);
        }
    } else {
        for side in 0..sides {
            mesh.add_triangle(base, base + 1 + side, base + 1 + (side + 1) % sides);
        }
    }
}

/// Light with a bright middle and a long faint rim, as a lamp in the air has.
pub(super) fn gleam(mesh: &mut Mesh, centre: Pos2, radius: f32, colour: Color32, strength: f32) {
    let base = mesh.vertices.len() as u32;
    let sides = (6.0 + radius * 0.35).clamp(6.0, 18.0) as u32;
    // Nobody can see the middle ring of a small one.
    let rings: &[(f32, f32)] = if radius < 13.0 { &[(0.30, 0.30), (1.0, 0.0)] } else { &[(0.22, 0.42), (0.52, 0.12), (1.0, 0.0)] };
    mesh.colored_vertex(centre, additive(colour, strength));
    for &(out, left) in rings {
        for side in 0..sides {
            let (sin, cos) = (side as f32 / sides as f32 * TAU).sin_cos();
            mesh.colored_vertex(centre + vec2(cos, sin) * radius * out, additive(colour, strength * left));
        }
    }
    for side in 0..sides {
        let next = (side + 1) % sides;
        mesh.add_triangle(base, base + 1 + side, base + 1 + next);
        for ring in 0..rings.len() as u32 - 1 {
            let (a, b) = (base + 1 + ring * sides + side, base + 1 + ring * sides + next);
            mesh.add_triangle(a, a + sides, b);
            mesh.add_triangle(b, a + sides, b + sides);
        }
    }
}

/// A line that fades to its sides, from `tail` to `head`, each its own ink.
pub(super) fn streak(mesh: &mut Mesh, tail: Pos2, head: Pos2, half: f32, inks: [Color32; 2]) {
    let along = (head - tail).normalized();
    let across = vec2(-along.y, along.x) * half;
    let base = mesh.vertices.len() as u32;
    for (at, ink) in [(tail, inks[0]), (head, inks[1])] {
        mesh.colored_vertex(at - across, Color32::TRANSPARENT);
        mesh.colored_vertex(at, ink);
        mesh.colored_vertex(at + across, Color32::TRANSPARENT);
    }
    for k in 0..2 {
        mesh.add_triangle(base + k, base + k + 1, base + k + 3);
        mesh.add_triangle(base + k + 1, base + k + 4, base + k + 3);
    }
}

#[cfg(test)]
mod tests {
    use super::super::plates;
    use super::*;

    fn scenes() -> impl Iterator<Item = Backdrop> {
        Backdrop::ALL.into_iter().filter(|b| plates::plate(*b).is_some())
    }

    /// Wherever the mouse leans it, however the window is shaped, no place
    /// in the grid may reach past the picture's edge.
    #[test]
    fn the_grid_stays_inside_the_picture() {
        let most = LEAN * 2.0;
        for size in [vec2(1920.0, 1080.0), vec2(700.0, 1000.0), vec2(2560.0, 900.0)] {
            let rect = Rect::from_min_size(Pos2::ZERO, size);
            for backdrop in scenes() {
                for step in 0..60 {
                    let lean = vec2(if step % 2 == 0 { most } else { -most }, if step % 4 < 2 { most } else { -most });
                    let view = View::new(rect, lean);
                    let t = step as f32 * 7.3;
                    for i in 0..=20 {
                        for (x, y) in [(i as f32 / 20.0, 0.0), (i as f32 / 20.0, 1.0), (0.0, i as f32 / 20.0), (1.0, i as f32 / 20.0)] {
                            let uv = view.uv(vec2(x, y));
                            let (push, _) = motion(backdrop, uv, t);
                            let (first, second, shown) = carried(backdrop, uv, t);
                            assert!((0.0..=1.0).contains(&shown));
                            for at in [uv + push, uv + first, uv + second] {
                                let room = -0.0005..=1.0005;
                                assert!(room.contains(&at.x) && room.contains(&at.y), "{backdrop:?} {at:?} {size:?}");
                            }
                        }
                    }
                }
            }
        }
    }

    /// The window is covered to its edges, the mesh is one piece, and no two
    /// frames are far apart: nothing jumps.
    #[test]
    fn the_picture_covers_the_window_and_never_jumps() {
        super::super::DETAIL.with(|detail| detail.set(0.7));
        let rect = Rect::from_min_size(Pos2::ZERO, vec2(1400.0, 850.0));
        let view = View::new(rect, Vec2::ZERO);
        for backdrop in scenes() {
            let at = |t: f32| plate(backdrop, TextureId::default(), view, t, 1.0, Color32::WHITE, 0);
            for step in 0..200 {
                let t = 300.0 + step as f32 * 0.311;
                let (a, b) = (at(t), at(t + 1.0 / 30.0));
                for corner in [rect.left_top(), rect.right_top(), rect.left_bottom(), rect.right_bottom()] {
                    assert!(a.vertices.iter().any(|v| v.pos.distance(corner) < 0.1), "{backdrop:?} {corner:?}");
                }
                assert_eq!(a.indices, b.indices);
                for (a, b) in a.vertices.iter().zip(&b.vertices) {
                    let moved = a.uv.distance(b.uv);
                    // A cloud is set back while its copy hides it: see below.
                    assert!(moved < 0.0018 || drift(backdrop, pos2(0.0, 0.0)).is_some(), "{backdrop:?} {moved}");
                    assert!(a.color.r().abs_diff(b.color.r()) < 12, "{backdrop:?} blinked");
                }
            }
        }
    }

    #[test]
    fn a_cloud_is_hidden_when_it_is_set_back() {
        let uv = pos2(0.3, 0.7);
        for backdrop in [Backdrop::Sky, Backdrop::AboveClouds] {
            let mut last = carried(backdrop, uv, 0.0);
            let mut turns = 0;
            for step in 1..4000 {
                let now = carried(backdrop, uv, step as f32 / 60.0);
                if (now.0 - last.0).length() > 0.01 {
                    assert!(now.2 > 0.99, "the first was set back in sight");
                    turns += 1;
                }
                if (now.1 - last.1).length() > 0.01 {
                    assert!(now.2 < 0.01, "the second was set back in sight");
                }
                last = now;
            }
            assert!(turns >= 2);
        }
    }

    #[test]
    fn what_stands_still_does() {
        for step in 0..200 {
            let t = step as f32 * 0.7;
            // The suns, the hills across the lake and the horizons.
            for (backdrop, uv) in [
                (Backdrop::OceanSunset, pos2(0.575, 0.541)),
                (Backdrop::OceanSunset, pos2(0.2, 0.592)),
                (Backdrop::PalmBeach, pos2(0.4245, 0.605)),
                (Backdrop::PalmBeach, pos2(0.5, 0.654)),
                (Backdrop::SakuraDusk, pos2(0.3, 0.62)),
                (Backdrop::StarryNight, pos2(0.4, 0.5)),
                (Backdrop::MistyPines, pos2(0.630, 0.360)),
                (Backdrop::RainyCity, pos2(0.5, 0.5)),
            ] {
                assert!(motion(backdrop, uv, t).0.length() < 0.0002, "{backdrop:?} {uv:?}");
                assert!(carried(backdrop, uv, t).0.length() < 0.0002, "{backdrop:?} {uv:?}");
            }
        }
    }

    #[test]
    fn the_wind_never_turns_back() {
        for step in 0..20_000 {
            let t = step as f32 * 0.05;
            assert!(wind(t + 0.05) > wind(t), "{t}");
        }
    }

    #[test]
    fn places_in_the_picture_map_to_the_window_and_back() {
        let rect = Rect::from_min_size(pos2(10.0, 20.0), vec2(1400.0, 900.0));
        let view = View::new(rect, vec2(0.004, -0.002));
        let at = view.place(view.uv(vec2(0.3, 0.7)));
        assert!((at - pos2(10.0 + 420.0, 20.0 + 630.0)).length() < 0.01, "{at:?}");
    }

    #[test]
    fn the_song_tints_the_picture_only_when_asked() {
        let red = Color32::from_rgb(120, 20, 30);
        assert_eq!(film(red, 0), [1.0; 3]);
        let full = film(red, 100);
        assert!(full[0] > 0.99 && full[1] < 0.35 && full[2] < 0.4, "{full:?}");
    }
}
