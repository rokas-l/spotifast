//! Custom build: what floats over the pictures. Petals, snow, rain, stars
//! and fireflies, each worked out from its number and the time alone, so
//! nothing is kept between frames and the frame rate changes nothing.
//!
//! What falls starts at another place every time it comes round, and one
//! wind carries all of it, so no pattern repeats.

use super::motion::{View, gleam, soft, streak, wind};
use super::plates::Star;
use super::{Colours, additive, rand, rgb, smooth};
use egui::{Color32, Mesh, Pos2, Rect, Vec2, pos2, vec2};
use std::f32::consts::TAU;

/// The mouse as the scenes see it: it glides after the real one, and fades
/// in and out as that comes and goes. `near` is 0 for no mouse.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Cursor {
    pub at: Pos2,
    pub near: f32,
}

impl Cursor {
    /// How strongly it is felt at `at`, 0..1, reaching `reach` points.
    fn felt(&self, at: Pos2, reach: f32) -> f32 {
        smooth(1.0 - at.distance(self.at) / reach) * self.near.min(1.0)
    }
}

/// Where a falling thing is: which time round, and how far down.
fn fallen(way: f32, height: f32) -> (u32, f32) {
    ((way / height).floor().rem_euclid(65_536.0) as u32, way.rem_euclid(height))
}

// --- petals ------------------------------------------------------------------

/// One side of a cherry petal, from its stem to the notch at its tip; the
/// other side mirrors it. It is about one long and four fifths wide.
const PETAL: [[f32; 2]; 7] =
    [[0.05, -0.62], [0.24, -0.38], [0.38, -0.08], [0.41, 0.18], [0.31, 0.40], [0.14, 0.47], [0.0, 0.33]];

struct Petal {
    at: Pos2,
    /// Its length in points.
    size: f32,
    /// How it is turned: in the picture, over its width, along its length.
    turn: [f32; 3],
    /// Its stem's and its tip's colour.
    inks: [Color32; 2],
    alpha: f32,
    /// How soft its edge is: the nearest are out of focus.
    blur: f32,
}

fn petal(mesh: &mut Mesh, petal: &Petal) {
    let [(sa, ca), (sb, cb), (sc, cc)] = petal.turn.map(f32::sin_cos);
    // Turned in space and seen from the front. It is cupped, so that it is a
    // thin curl rather than a line when it stands edge on.
    let show = |x: f32, y: f32| {
        let z = 0.55 * x * x + 0.22 * (y + 0.1) * (y + 0.1);
        let (x, z) = (x * cc + z * sc, z * cc - x * sc);
        let y = y * cb - z * sb;
        petal.at + vec2(x * ca - y * sa, x * sa + y * ca) * petal.size
    };
    // Lit by how it faces the light, a little darker from behind.
    let facing = cb * cc;
    let light = 0.70 + 0.30 * facing.abs() + if facing < 0.0 { -0.08 } else { 0.0 };
    let ink = |tip: f32, x: f32| {
        let colour = petal.inks[0].lerp_to_gamma(petal.inks[1], smooth(tip));
        // One half always catches more light than the other.
        let light = (light + 0.10 * (x * 2.0) * sc).clamp(0.0, 1.0);
        let [r, g, b, _] = colour.to_array().map(|c| (f32::from(c) * light) as u8);
        Color32::from_rgb(r, g, b).gamma_multiply(petal.alpha)
    };
    let base = mesh.vertices.len() as u32;
    let centre = show(0.0, -0.05);
    mesh.colored_vertex(centre, ink(0.45, 0.0));
    let points = (PETAL.len() * 2 - 1) as u32;
    let sides = PETAL.iter().map(|[x, y]| [*x, *y]).chain(PETAL.iter().rev().skip(1).map(|[x, y]| [-*x, *y]));
    for [x, y] in sides {
        let at = show(x, y);
        let out = (at - centre).normalized() * petal.blur * 0.5;
        mesh.colored_vertex(at - out, ink((y + 0.62) / 1.0, x));
        mesh.colored_vertex(at + out, Color32::TRANSPARENT);
    }
    for i in 0..points {
        let (a, b) = (base + 1 + i * 2, base + 1 + (i + 1) % points * 2);
        mesh.add_triangle(base, a, b);
        mesh.add_triangle(a, a + 1, b);
        mesh.add_triangle(b, a + 1, b + 1);
    }
}

/// Petals coming down: they rock from side to side, turning over as they go.
pub(super) fn petals(mesh: &mut Mesh, view: View, t: f32, count: u32, light: f32) {
    // The blossoms' own pinks: stem, then tip.
    const PINKS: [[u32; 2]; 4] =
        [[0xc8627e, 0xf3b9c8], [0xb9587a, 0xe59fb4], [0xd27a90, 0xf8d3da], [0xa94c6b, 0xd98aa3]];
    let rect = view.rect;
    let (across, down) = (rect.width() + 160.0, rect.height() + 120.0);
    let blown = wind(t);
    for i in 0..count {
        // Mostly far away, a few close by, and one in fifteen very close.
        let near = if i % 15 == 7 { 1.0 } else { rand(i, 1).powf(1.7) * 0.72 };
        let beat = 0.85 + rand(i, 4) * 0.6;
        let phase = t * beat + rand(i, 5) * TAU;
        let (round, y) = fallen(rand(i, 2) * down + t * (17.0 + near * 34.0) + rand(i, 9) * 9.0 * blown, down);
        let seed = i.wrapping_mul(977).wrapping_add(round);
        let x = (rand(seed, 3) * across - blown * (13.0 + near * 30.0)).rem_euclid(across);
        // It swings, and sinks fastest in the middle of a swing.
        let swing = vec2(phase.sin() * (9.0 + near * 24.0), -(2.0 * phase).cos() * (2.0 + near * 5.0));
        let lean = view.lean * rect.width() * (0.4 + near * 1.6);
        let way = if rand(i, 6) > 0.5 { 1.0 } else { -1.0 };
        let spin = t * (0.5 + rand(i, 7) * 1.1) * way;
        let size = 7.0 + near * 17.0 + rand(i, 8) * 3.0;
        petal(mesh, &Petal {
            at: rect.min + vec2(x - 80.0, y - 60.0) + swing - lean,
            size,
            turn: [
                rand(i, 10) * TAU + 0.75 * phase.sin() + spin * 0.35,
                rand(i, 11) * TAU + spin + 0.5 * phase.cos(),
                0.9 * (phase * 0.77 + rand(i, 12) * TAU).sin(),
            ],
            inks: PINKS[i as usize % 4].map(|hex| rgb(hex).gamma_multiply(light).to_opaque()),
            alpha: 0.92 - 0.35 * smooth((near - 0.7) / 0.3) - 0.2 * (1.0 - near).powi(4),
            blur: 1.0 + 6.0 * smooth((near - 0.7) / 0.3),
        });
    }
}

// --- snow ----------------------------------------------------------------------

/// Snow, from a fine haze far away to a few large flakes close by, out of
/// focus. It parts round the mouse.
pub(super) fn snow(mesh: &mut Mesh, view: View, t: f32, cursor: Cursor, amount: f32, light: f32) {
    let rect = view.rect;
    let full = (rect.area() / 5_600.0).clamp(80.0, 260.0);
    let count = (full * super::detail() * amount) as u32;
    let blown = wind(t * 0.8) / 0.8;
    let (across, down) = (rect.width() + 120.0, rect.height() + 60.0);
    for i in 0..count {
        let near = rand(i, 11).powf(3.4);
        let (round, y) = fallen(rand(i, 12) * down + t * (20.0 + near * 62.0), down);
        let seed = i.wrapping_mul(977).wrapping_add(round);
        let phase = t * (0.45 + rand(i, 14) * 0.8) + rand(i, 15) * TAU;
        let x = (rand(seed, 13) * across + blown * (9.0 + near * 34.0)).rem_euclid(across);
        let swing = vec2(phase.sin() + 0.4 * (phase * 2.3).sin(), 0.35 * (phase * 1.7).cos()) * (5.0 + near * 13.0);
        let mut at = rect.min + vec2(x - 60.0, y - 30.0) + swing - view.lean * rect.width() * (0.3 + near * 1.7);
        let away = at - cursor.at;
        at += away / away.length().max(1.0) * cursor.felt(at, 170.0) * 52.0 * cursor.near.max(1.0);
        let size = 1.25 + rand(i, 16) * 0.7 + near * 6.5;
        let shine = (0.30 + 0.55 * rand(i, 17)) * (1.0 - 0.55 * near) * light;
        let core = if size < 2.4 { 0.35 } else { 0.0 };
        soft(mesh, at, Vec2::splat(size), core, rgb(0xf4f7ff).gamma_multiply(shine));
    }
}

// --- fireflies -------------------------------------------------------------------

/// A firefly's light: it comes up quickly, dies away slowly, and then stays
/// dark for a while.
fn flash(since: f32) -> f32 {
    if since < 0.0 { 0.0 } else if since < 0.28 { smooth(since / 0.28) } else { (-(since - 0.28) * 1.9).exp() }
}

/// Fireflies over the grass. The far ones are specks along the edge of the
/// field, the near ones large. They gather about the mouse.
pub(super) fn fireflies(mesh: &mut Mesh, view: View, t: f32, cursor: Cursor, count: u32, light: f32) {
    let rect = view.rect;
    for i in 0..count {
        // Distance down the field, from its far edge to the viewer.
        let near = rand(i, 24).powf(1.5);
        let (a, b, c) = (rand(i, 21) * TAU, rand(i, 22) * TAU, rand(i, 23));
        let pace = 0.16 + c * 0.14;
        // A slow wander, small loops on it, and a stop now and then.
        let own = t * pace + 0.8 * (t * pace * 0.61 + b).sin();
        let far = 26.0 + near * 120.0;
        let roam = vec2(
            (own + a).sin() + 0.5 * (own * 1.93 + b).sin() + 0.22 * (own * 4.7 + a * 2.0).sin(),
            0.55 * (own * 1.31 + b).cos() + 0.30 * (own * 2.57 + a).sin() + 0.16 * (own * 5.3 + b).cos(),
        ) * far;
        let mut at = view.place(pos2(rand(i, 25), 0.560 + near * 0.36)) + roam - vec2(0.0, near * 40.0);
        at -= view.lean * rect.width() * near;
        let close = cursor.felt(at, 320.0);
        if close > 0.0 {
            // Into a loose ring about the mouse, not onto it.
            let (y, x) = (own * 1.7 + a).sin_cos();
            let home = cursor.at + vec2(x, y * 0.75) * (48.0 + rand(i, 27) * 90.0);
            at += (home - at) * (close * 0.62 * cursor.near).min(0.9);
        }
        let every = 3.2 + rand(i, 28) * 4.5;
        let since = (t + rand(i, 26) * 40.0).rem_euclid(every);
        // Some answer themselves with a second, weaker flash.
        let again = if rand(i, 20) > 0.6 { 0.55 * flash(since - 0.75) } else { 0.0 };
        let shine = (0.04 + 0.96 * flash(since).max(again)).max(close * 0.55) * light;
        let colour = if rand(i, 29) > 0.35 { rgb(0xd9f27c) } else { rgb(0xffdf86) };
        let size = 0.8 + near * 2.1;
        gleam(mesh, at, size * 12.0, colour, 0.42 * shine);
        soft(mesh, at, Vec2::splat(size * 1.5), 0.4, additive(rgb(0xfdffdc), 0.95 * shine));
    }
}

// --- the night sky ---------------------------------------------------------------

/// How brightly a star burns now, about 0..1: the air makes it flicker, not
/// swell and fade in time.
fn twinkle(i: u32, t: f32) -> f32 {
    let pace = 0.8 + rand(i, 33) * 1.4;
    let (a, b) = (rand(i, 34) * TAU, rand(i, 36) * TAU);
    let wave = 0.5 * (t * pace + a).sin() + 0.3 * (t * pace * 2.37 + b).sin() + 0.2 * (t * pace * 0.41 + b).sin();
    smooth(0.5 + 0.55 * wave)
}

/// The picture's brightest stars twinkle where they are.
pub(super) fn stars(mesh: &mut Mesh, view: View, t: f32, stars: &[Star], count: u32, light: f32) {
    let scale = view.scale().clamp(0.6, 1.6);
    for (i, star) in stars.iter().take(count as usize).enumerate() {
        let shine = twinkle(i as u32, t) * (0.45 + 0.55 * star.bright) * light;
        let at = view.place(star.at);
        let size = (0.9 + 1.0 * star.bright) * scale;
        gleam(mesh, at, size * 5.0, star.tint, 0.34 * shine);
        soft(mesh, at, Vec2::splat(size), 0.3, additive(star.tint, 0.85 * shine));
    }
}

/// How often a star may fall, and for how long it is seen.
const METEOR: (f32, f32) = (38.0, 0.85);

/// When and where a star falls at `t`: which one, and how far through.
fn meteor(t: f32) -> Option<(u32, f32)> {
    let which = (t / METEOR.0).floor().rem_euclid(65_536.0) as u32;
    // Not at every turn, and never at the same moment of it.
    let start = 4.0 + rand(which, 45) * (METEOR.0 - 8.0);
    let through = (t.rem_euclid(METEOR.0) - start) / METEOR.1;
    (rand(which, 46) < 0.7 && (0.0..1.0).contains(&through)).then_some((which, through))
}

/// Whether a star is falling, or about to: it needs more frames than the
/// rest of the sky.
pub(super) fn meteor_near(t: f32) -> bool {
    meteor(t).or_else(|| meteor(t + 0.15)).is_some()
}

pub(super) fn meteors(mesh: &mut Mesh, view: View, t: f32, light: f32) {
    let Some((which, k)) = meteor(t) else { return };
    let from = view.place(pos2(0.12 + rand(which, 37) * 0.66, 0.05 + rand(which, 38) * 0.22));
    let side = if rand(which, 40) > 0.5 { 1.0 } else { -1.0 };
    let along = vec2(0.86 * side, 0.30 + rand(which, 39) * 0.34).normalized();
    let reach = view.rect.width() * (0.16 + rand(which, 41) * 0.12);
    let head = from + along * reach * k;
    let tail = head - along * reach * 0.55 * smooth(k * 2.4);
    let shine = smooth(k * 6.0) * (1.0 - smooth((k - 0.45) / 0.55)) * light;
    if head.distance(tail) > 1.0 {
        streak(mesh, tail, head, 1.5, [Color32::TRANSPARENT, additive(rgb(0xdfe9ff), 0.85 * shine)]);
        gleam(mesh, head, 7.0, rgb(0xe8f0ff), 0.8 * shine);
    }
}

/// Lines between the stars near the mouse, as on a star chart, and nowhere
/// else. The stars are the picture's own.
pub(super) fn constellation(
    mesh: &mut Mesh,
    view: View,
    t: f32,
    stars: &[Star],
    cursor: Cursor,
    colours: Colours,
    count: u32,
    light: f32,
) {
    let line = colours.accent.lerp_to_gamma(Color32::WHITE, 0.65);
    let reach = 340.0 * cursor.near.clamp(1.0, 1.4);
    let near: Vec<(Pos2, f32, &Star)> = stars
        .iter()
        .take(count as usize)
        .map(|star| (view.place(star.at), star))
        .map(|(at, star)| (at, cursor.felt(at, reach), star))
        .filter(|(_, felt, _)| *felt > 0.0)
        .collect();
    for (i, (a, here, star)) in near.iter().enumerate() {
        // Each star to its few nearest, so it is a figure and not a web.
        let mut others: Vec<(f32, usize)> = near
            .iter()
            .enumerate()
            .map(|(j, (b, _, _))| (a.distance(*b), j))
            .filter(|(length, j)| *j != i && *length > 14.0 && *length < 230.0)
            .collect();
        others.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (length, j) in others.into_iter().take(2) {
            let (b, there, _) = near[j];
            // Drawn once when each is the other's neighbour.
            if j < i && {
                let closer = near.iter().enumerate().filter(|(k, (c, _, _))| {
                    let far = b.distance(*c);
                    *k != j && *k != i && far > 14.0 && far < length
                });
                closer.count() < 2
            } {
                continue;
            }
            let along = (b - *a) / length;
            let ink = line.gamma_multiply(0.62 * here * there * (1.0 - length / 230.0).sqrt() * light);
            streak(mesh, *a + along * 6.0, b - along * 6.0, 1.3, [ink, ink]);
        }
        let shine = here * (0.75 + 0.25 * twinkle(i as u32, t)) * light;
        gleam(mesh, *a, 7.0 + 5.0 * star.bright, star.tint, 0.55 * shine);
    }
}

// --- light on the water ------------------------------------------------------------

/// Sunlight catching the ripples along the sun's path: each spark flares
/// once, then another flares somewhere else.
pub(super) fn glitter(mesh: &mut Mesh, view: View, t: f32, sun: f32, water: (f32, f32), count: u32, light: f32) {
    let scale = view.scale();
    for i in 0..count {
        let life = t * (0.42 + rand(i, 43) * 0.5) + rand(i, 44);
        let (round, age) = (life.floor().rem_euclid(65_536.0) as u32, life.fract());
        let seed = i.wrapping_mul(977).wrapping_add(round);
        let deep = rand(seed, 41).powf(1.5);
        // Densest under the sun, spreading out towards the viewer.
        let off = (rand(seed, 42) + rand(seed, 47) - 1.0) * (0.026 + deep * 0.060);
        let at = view.place(pos2(sun + off + 0.002 * (t * 0.6 + rand(i, 48) * TAU).sin(), water.0 + (water.1 - water.0) * deep));
        let shine = (age * std::f32::consts::PI).sin().powi(3) * light;
        let long = (4.0 + deep * 24.0 + rand(seed, 49) * (3.0 + deep * 14.0)) * scale * (0.6 + 0.4 * shine);
        let thick = (0.8 + deep * 1.9) * scale;
        // A sliver: pointed at both ends, as light on a ripple is.
        let ink = additive(rgb(0xffe2b4), 0.75 * shine);
        let base = mesh.vertices.len() as u32;
        mesh.colored_vertex(at, ink);
        for out in [vec2(-long, 0.0), vec2(-long * 0.3, -thick), vec2(long * 0.4, -thick), vec2(long, 0.0), vec2(long * 0.3, thick), vec2(-long * 0.4, thick)] {
            mesh.colored_vertex(at + out, Color32::TRANSPARENT);
        }
        for side in 0..6 {
            mesh.add_triangle(base, base + 1 + side, base + 1 + (side + 1) % 6);
        }
    }
}

// --- rain ----------------------------------------------------------------------------

/// Rain at every distance, and the rings it leaves on the river.
pub(super) fn rain(mesh: &mut Mesh, view: View, t: f32, shore: f32, amount: f32, light: f32) {
    let rect = view.rect;
    let many = super::detail() * amount;
    // The wind leans all of it, a little more in a gust.
    let slant = vec2(-0.10 - 0.035 * (t * 0.23).sin() - 0.02 * (t * 0.51 + 1.0).sin(), 1.0);
    for i in 0..(150.0 * many) as u32 {
        let near = rand(i, 51).powf(2.6);
        let length = 13.0 + near * 62.0 + rand(i, 50) * 8.0;
        let (across, down) = (rect.width() + 260.0, rect.height() + 2.0 * length);
        let (round, y) = fallen(rand(i, 52) * down + t * (420.0 + near * 760.0), down);
        let seed = i.wrapping_mul(977).wrapping_add(round);
        let x = rand(seed, 53) * across - view.lean.x * rect.width() * (0.4 + near * 1.6);
        let head = rect.min + vec2(x, 0.0) + slant * (y - length);
        let ink = rgb(0xc9d4e8).gamma_multiply((0.13 + 0.10 * rand(seed, 58) + near * 0.06) * light);
        streak(mesh, head - slant * length, head, 0.8 + near * 1.3, [Color32::TRANSPARENT, ink]);
    }
    const SIDES: u32 = 14;
    for i in 0..(34.0 * many) as u32 {
        let life = t * (0.75 + rand(i, 54) * 0.5) + rand(i, 55);
        let (round, age) = (life.floor().rem_euclid(65_536.0) as u32, life.fract());
        let seed = i.wrapping_mul(977).wrapping_add(round);
        let deep = rand(seed, 56).powf(0.8);
        let at = view.place(pos2(rand(seed, 57), shore + 0.02 + (0.98 - shore) * deep));
        // It spreads quickly at first, and is seen flatter farther off.
        let size = (2.5 + deep * 17.0) * (1.0 - (1.0 - age).powi(2)).max(0.08);
        let flat = 0.16 + 0.14 * deep;
        let ink = rgb(0xb9c5da).gamma_multiply((0.14 + deep * 0.17) * (1.0 - age).powf(1.5) * light);
        let base = mesh.vertices.len() as u32;
        for side in 0..SIDES {
            let (sin, cos) = (side as f32 / SIDES as f32 * TAU).sin_cos();
            let out = vec2(cos, sin * flat);
            mesh.colored_vertex(at + out * (size - 1.7).max(0.0), Color32::TRANSPARENT);
            mesh.colored_vertex(at + out * size, ink);
            mesh.colored_vertex(at + out * (size + 1.3), Color32::TRANSPARENT);
        }
        for side in 0..SIDES {
            let (a, b) = (base + side * 3, base + (side + 1) % SIDES * 3);
            for k in 0..2 {
                mesh.add_triangle(a + k, a + k + 1, b + k);
                mesh.add_triangle(a + k + 1, b + k + 1, b + k);
            }
        }
    }
}

/// Stars for a picture whose own are not known: a small still of it.
pub(super) fn made_up_stars(floor: f32) -> Vec<Star> {
    (0..170)
        .map(|i| Star {
            at: pos2(rand(i, 61), rand(i, 62) * floor),
            bright: rand(i, 65).powi(2),
            tint: if rand(i, 35) > 0.5 { rgb(0xcfdcff) } else { rgb(0xfff0dc) },
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn view() -> View {
        View::new(Rect::from_min_size(Pos2::ZERO, vec2(1400.0, 850.0)), Vec2::ZERO)
    }

    /// The size of the box round each petal, as the mesh has them.
    fn petal_boxes(t: f32) -> Vec<Vec2> {
        let mut mesh = Mesh::default();
        petals(&mut mesh, view(), t, 30, 1.0);
        let each = 1 + (PETAL.len() * 2 - 1) * 2;
        mesh.vertices
            .chunks_exact(each)
            .map(|petal| Rect::from_points(&petal.iter().map(|v| v.pos).collect::<Vec<_>>()).size())
            .collect()
    }

    #[test]
    fn petals_are_pink_and_turn_over_as_they_fall() {
        let mut mesh = Mesh::default();
        petals(&mut mesh, view(), 12.0, 30, 1.0);
        for vertex in mesh.vertices.iter().filter(|v| v.color.a() > 200) {
            let [r, g, b, _] = vertex.color.to_array();
            assert!(r > b && b > g, "not a pink: {:?}", vertex.color);
        }
        let (now, later) = (petal_boxes(12.0), petal_boxes(13.0));
        let turned = now.iter().zip(&later).filter(|(a, b)| (a.x * a.y - b.x * b.y).abs() > 0.1 * a.x * a.y).count();
        assert!(turned > 20, "only {turned} of 30 turned in a second");
        let (small, large) = now.iter().fold((f32::MAX, 0.0_f32), |(low, high), size| {
            (low.min(size.max_elem()), high.max(size.max_elem()))
        });
        assert!(large > small * 2.0, "one depth: {small} {large}");
    }

    /// Between two frames nothing may jump, unless it went out of sight.
    #[test]
    fn nothing_that_falls_jumps_inside_the_window() {
        let inside = view().rect.expand(-2.0);
        type Fall = fn(&mut Mesh, f32);
        let kinds: [(&str, Fall, f32); 2] = [
            ("petals", |mesh, t| petals(mesh, view(), t, 40, 1.0), 12.0),
            ("snow", |mesh, t| snow(mesh, view(), t, Cursor::default(), 1.0, 1.0), 12.0),
        ];
        for (name, draw, most) in kinds {
            for step in 0..400 {
                let t = 500.0 + step as f32 / 30.0;
                let (mut a, mut b) = (Mesh::default(), Mesh::default());
                draw(&mut a, t);
                draw(&mut b, t + 1.0 / 30.0);
                assert_eq!(a.vertices.len(), b.vertices.len());
                for (a, b) in a.vertices.iter().zip(&b.vertices) {
                    let moved = a.pos.distance(b.pos);
                    assert!(moved < most || !(inside.contains(a.pos) || inside.contains(b.pos)), "{name}: {moved}");
                }
            }
        }
    }

    #[test]
    fn a_star_falls_now_and_then_at_no_fixed_time() {
        let mut starts: Vec<f32> = Vec::new();
        let mut last = false;
        for i in 0..36_000 {
            let t = i as f32 / 10.0;
            let now = meteor(t).is_some();
            if now && !last {
                starts.push(t);
            }
            last = now;
        }
        assert!((40..95).contains(&starts.len()), "{} in an hour", starts.len());
        let gaps: Vec<f32> = starts.windows(2).map(|pair| pair[1] - pair[0]).collect();
        let (low, high) = gaps.iter().fold((f32::MAX, 0.0_f32), |(low, high), gap| (low.min(*gap), high.max(*gap)));
        assert!(high > low + 20.0, "as regular as a clock: {low} {high}");
    }
}
