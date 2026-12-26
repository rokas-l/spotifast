//! Custom build: the painted scenes. Each is one picture made ahead of time
//! (the scripts in `assets/backdrops/`), shown on a coarse grid whose corners move
//! a little, so water ripples, branches sway and the aurora shimmers, with a
//! few soft particles over it. The graphics card does the work: a frame is a
//! few hundred vertices, however detailed the picture is.
//!
//! Only the scene in use is held, on the graphics card. It is decoded off the
//! UI thread and the decoded copy is dropped once it has been handed over.

use super::{Backdrop, Colours, Quality, additive, rand, rgb, scaled, smooth};
use egui::{Color32, Mesh, Pos2, Rect, TextureHandle, TextureId, Vec2, pos2, vec2};
use std::f32::consts::TAU;
use std::sync::{Arc, Mutex};

/// How much of the picture is left over at the edges for it to move in.
const ZOOM: f32 = 1.07;
const ASPECT: f32 = 16.0 / 9.0;

pub(super) struct Plate {
    file: &'static [u8],
    thumb: &'static [u8],
    /// Shown until the picture is ready.
    pub tone: u32,
    /// How bright it is shown: text has to stay readable on it.
    light: f32,
}

macro_rules! plate {
    ($name:literal, $tone:literal, $light:literal) => {
        Some(&Plate {
            file: include_bytes!(concat!("../../assets/backdrops/", $name, ".jpg")),
            thumb: include_bytes!(concat!("../../assets/backdrops/thumbs/", $name, ".jpg")),
            tone: $tone,
            light: $light,
        })
    };
}

pub(super) fn plate(backdrop: Backdrop) -> Option<&'static Plate> {
    match backdrop {
        Backdrop::Plain | Backdrop::Gradient | Backdrop::AlbumCover | Backdrop::CursorLight => None,
        Backdrop::StarryNight | Backdrop::Constellation => plate!("starry_night", 0x0b1428, 0.95),
        Backdrop::Sky => plate!("sunset_sky", 0x4d4560, 0.62),
        Backdrop::Aurora => plate!("aurora", 0x0a1c2a, 0.92),
        Backdrop::Sakura => plate!("sakura", 0x4a3a4c, 0.74),
        Backdrop::SakuraDusk => plate!("sakura_dusk", 0x4b3a52, 0.72),
        Backdrop::PalmBeach => plate!("palm_beach", 0x5a4742, 0.66),
        Backdrop::OceanSunset => plate!("ocean_sunset", 0x4a3638, 0.74),
        Backdrop::SnowyMountains => plate!("snowy_mountains", 0x43506a, 0.64),
        Backdrop::RainyCity => plate!("rainy_city", 0x2a3040, 0.88),
        Backdrop::Fireflies => plate!("fireflies", 0x36453f, 0.74),
        Backdrop::MistyPines => plate!("misty_pines", 0x6f7988, 0.66),
        Backdrop::AboveClouds => plate!("above_clouds", 0x2c3a5a, 0.86),
    }
}

/// Scenes that only drift look the same at half the frames.
pub(super) fn slow(backdrop: Backdrop) -> bool {
    matches!(
        backdrop,
        Backdrop::StarryNight | Backdrop::Sky | Backdrop::Aurora | Backdrop::OceanSunset | Backdrop::PalmBeach
            | Backdrop::MistyPines | Backdrop::AboveClouds
    )
}

// --- the pictures ------------------------------------------------------------

#[derive(Clone)]
struct Held {
    file: *const u8,
    quality: Quality,
    texture: Arc<Mutex<Option<TextureHandle>>>,
}
// SAFETY: `file` is only compared, never read through; it names a static.
unsafe impl Send for Held {}
// SAFETY: as above.
unsafe impl Sync for Held {}

fn held_id() -> egui::Id {
    egui::Id::unique("backdrop-plate")
}

fn decode(bytes: &[u8], width: u32) -> Option<egui::ColorImage> {
    let mut picture = image::load_from_memory(bytes).ok()?.into_rgb8();
    if picture.width() > width {
        let height = picture.height() * width / picture.width();
        picture = image::imageops::resize(&picture, width, height, image::imageops::FilterType::Triangle);
    }
    let size = [picture.width() as usize, picture.height() as usize];
    Some(egui::ColorImage::from_rgb(size, picture.as_raw()))
}

/// The picture for `plate`, or none while it is still being decoded. Asking
/// for another one lets the last go.
pub(super) fn texture(ctx: &egui::Context, plate: &'static Plate, quality: Quality) -> Option<TextureId> {
    let file = plate.file.as_ptr();
    if let Some(held) = ctx.data(|data| data.get_temp::<Held>(held_id()))
        && held.file == file
        && held.quality == quality
    {
        return held.texture.lock().ok()?.as_ref().map(TextureHandle::id);
    }
    let texture = Arc::new(Mutex::new(None));
    let held = Held { file, quality, texture: texture.clone() };
    ctx.data_mut(|data| data.insert_temp(held_id(), held));
    let width = match quality {
        Quality::Low => 1280,
        Quality::Medium => 1600,
        Quality::High => 1920,
    };
    let ctx = ctx.clone();
    let work = move || {
        let Some(picture) = decode(plate.file, width) else {
            log::warn!("a background picture could not be read");
            return;
        };
        let handle = ctx.load_texture("backdrop-plate", picture, egui::TextureOptions::LINEAR);
        if let Ok(mut slot) = texture.lock() {
            *slot = Some(handle);
        }
        ctx.request_repaint();
    };
    if let Err(error) = std::thread::Builder::new().name("backdrop".into()).spawn(work) {
        log::warn!("no thread for the background picture: {error}");
    }
    None
}

/// Lets the picture go, for a backdrop that has none.
pub(super) fn release(ctx: &egui::Context) {
    let held = ctx.data(|data| data.get_temp::<Held>(held_id()).is_some());
    if held {
        ctx.data_mut(|data| data.remove::<Held>(held_id()));
    }
}

/// The small picture for the picker in Settings.
pub(super) fn thumb(ctx: &egui::Context, plate: &'static Plate) -> Option<TextureId> {
    let id = egui::Id::unique(("backdrop-thumb", plate.thumb.as_ptr() as usize));
    if let Some(handle) = ctx.data(|data| data.get_temp::<TextureHandle>(id)) {
        return Some(handle.id());
    }
    let handle = ctx.load_texture("backdrop-thumb", decode(plate.thumb, 320)?, egui::TextureOptions::LINEAR);
    let texture = handle.id();
    ctx.data_mut(|data| data.insert_temp(id, handle));
    Some(texture)
}

// --- the moving grid ---------------------------------------------------------

/// Which part of the picture the window shows, and where it leans.
#[derive(Clone, Copy)]
struct View {
    rect: Rect,
    /// The share of the picture's width and height in view.
    span: Vec2,
    lean: Vec2,
}

impl View {
    fn new(rect: Rect, lean: Vec2) -> Self {
        let aspect = rect.width() / rect.height().max(1.0);
        let span = if aspect > ASPECT { vec2(1.0, ASPECT / aspect) } else { vec2(aspect / ASPECT, 1.0) };
        Self { rect, span: span / ZOOM, lean }
    }
    /// The place in the picture under a place in the window, both 0..1.
    fn uv(&self, at: Vec2) -> Pos2 {
        pos2(0.5, 0.5) + (at - vec2(0.5, 0.5)) * self.span + self.lean
    }
    /// Where in the window a place in the picture is.
    fn place(&self, uv: Pos2) -> Pos2 {
        let at = (uv - pos2(0.5, 0.5) - self.lean) / self.span + vec2(0.5, 0.5);
        self.rect.min + at * self.rect.size()
    }
}

/// How far the picture is pushed at `uv`, and how brightly it is lit there.
fn motion(backdrop: Backdrop, uv: Pos2, t: f32) -> (Vec2, f32) {
    let (u, v) = (uv.x, uv.y);
    // Ripples, growing from nothing at the horizon towards the viewer.
    let water = |horizon: f32, amount: f32| {
        let near = ((v - horizon) / (1.0 - horizon)).clamp(0.0, 1.0);
        vec2(
            (t * 0.9 + v * 34.0 + u * 5.0).sin() * 0.6 + (t * 0.55 - v * 21.0 + u * 11.0).sin() * 0.4,
            (t * 0.75 + u * 9.0 + v * 17.0).sin() * 0.7,
        ) * near
            * amount
    };
    let sway = |amount: f32| {
        let gust = 0.65 + 0.35 * (t * 0.13).sin();
        vec2(
            (t * 0.62 + u * 3.1 + v * 2.0).sin() * 0.7 + (t * 1.07 + u * 7.0).sin() * 0.3,
            (t * 0.8 + u * 5.0).sin() * 0.4,
        ) * amount
            * gust
    };
    match backdrop {
        Backdrop::OceanSunset => (water(0.60, 0.0060), 1.0),
        Backdrop::PalmBeach => {
            let crown = smooth((0.62 - v) / 0.35);
            let sea = if v > 0.655 && v < 0.80 { smooth((v - 0.655) * 20.0) * smooth((0.80 - v) * 20.0) } else { 0.0 };
            (sway(0.0042) * crown + vec2((t * 0.9 + v * 90.0 + u * 8.0).sin() * 0.0022 * sea, 0.0), 1.0)
        }
        Backdrop::Sakura => (sway(0.0040), 1.0),
        Backdrop::SakuraDusk => (sway(0.0036) * smooth((0.80 - v) / 0.3) + water(0.70, 0.0030), 1.0),
        Backdrop::StarryNight | Backdrop::Constellation => (water(0.80, 0.0030), 1.0),
        Backdrop::Aurora => {
            let sky = smooth((0.60 - v) / 0.22);
            let push = vec2((t * 0.17 + u * 7.0).sin() * 0.010 + (t * 0.11 - u * 13.0).sin() * 0.006, (t * 0.13 + u * 5.0).sin() * 0.006);
            let pulse = (t * 0.31 + u * 6.0).sin() * 0.5 + (t * 0.19 - u * 11.0 + v * 2.0).sin() * 0.5;
            (push * sky + water(0.82, 0.0030), 0.88 + 0.12 * pulse * sky)
        }
        Backdrop::Sky => {
            let far = 0.35 + 0.65 * (1.0 - v);
            (vec2((t * 0.021).sin() * 0.016 * far, (t * 0.05 + u * 4.0).sin() * 0.0016), 1.0)
        }
        Backdrop::RainyCity => (water(0.665, 0.0042), 1.0),
        // Wind over the grass, and through the nearest trees.
        Backdrop::Fireflies => (sway(0.0034) * smooth((v - 0.58) / 0.34), 1.0),
        Backdrop::MistyPines => (sway(0.0016) * smooth((v - 0.74) / 0.2), 1.0),
        Backdrop::AboveClouds => {
            let near = smooth((v - 0.46) / 0.4);
            let roll = vec2((t * 0.11 + v * 8.0 + u * 3.0).sin() * 0.0075, (t * 0.09 + u * 6.0 + v * 11.0).sin() * 0.0045);
            (roll * near, 1.0)
        }
        _ => (Vec2::ZERO, 1.0),
    }
}

fn lit(light: f32) -> Color32 {
    Color32::from_gray((light.clamp(0.0, 1.0) * 255.0).round() as u8)
}

/// The picture itself. `dim` is how much of its light is left, 0..1: dimming
/// here costs nothing, where another layer over the window would be drawn.
fn grid(backdrop: Backdrop, texture: TextureId, view: View, time: f32, light: f32) -> Mesh {
    let still = backdrop == Backdrop::SnowyMountains;
    let (columns, rows) = if still { (1, 1) } else { (scaled(30).max(14), scaled(34).max(18)) };
    let mut mesh = Mesh::with_texture(texture);
    mesh.reserve_vertices(((columns + 1) * (rows + 1)) as usize);
    mesh.reserve_triangles((columns * rows * 2) as usize);
    for row in 0..=rows {
        for column in 0..=columns {
            let at = vec2(column as f32 / columns as f32, row as f32 / rows as f32);
            let uv = view.uv(at);
            let (push, glow) = motion(backdrop, uv, time);
            mesh.vertices.push(egui::epaint::Vertex {
                pos: view.rect.min + at * view.rect.size(),
                uv: uv + push,
                color: lit(light * glow),
            });
        }
    }
    for row in 0..rows {
        for column in 0..columns {
            let a = row * (columns + 1) + column;
            mesh.add_triangle(a, a + 1, a + columns + 1);
            mesh.add_triangle(a + 1, a + columns + 2, a + columns + 1);
        }
    }
    mesh
}

// --- what floats over it -------------------------------------------------------

/// A soft-edged ellipse: solid out to `core` of its radius, then fading.
fn soft(mesh: &mut Mesh, centre: Pos2, radius: Vec2, angle: f32, core: f32, colour: Color32) {
    const SIDES: u32 = 9;
    let base = mesh.vertices.len() as u32;
    let (sin, cos) = angle.sin_cos();
    mesh.colored_vertex(centre, colour);
    for side in 0..SIDES {
        let (y, x) = (side as f32 / SIDES as f32 * TAU).sin_cos();
        let out = vec2(x * radius.x, y * radius.y);
        let out = vec2(out.x * cos - out.y * sin, out.x * sin + out.y * cos);
        mesh.colored_vertex(centre + out * core, colour);
        mesh.colored_vertex(centre + out, Color32::TRANSPARENT);
    }
    for side in 0..SIDES {
        let (a, b) = (base + 1 + side * 2, base + 1 + (side + 1) % SIDES * 2);
        mesh.add_triangle(base, a, b);
        mesh.add_triangle(a, a + 1, b);
        mesh.add_triangle(b, a + 1, b + 1);
    }
}

fn petals(mesh: &mut Mesh, rect: Rect, t: f32, count: u32, light: f32) {
    let tints = [rgb(0xf6c4d2), rgb(0xe9a3b8), rgb(0xfbe0e6)];
    for i in 0..scaled(count) {
        let near = rand(i, 1).powi(2);
        let (across, down) = (rect.width() + 80.0, rect.height() + 60.0);
        let fall = t * (14.0 + near * 26.0);
        let y = (rand(i, 2) * down + fall).rem_euclid(down) - 30.0;
        let x = (rand(i, 3) * across - t * (9.0 + near * 16.0)).rem_euclid(across) - 40.0
            + (t * (0.5 + rand(i, 4) * 0.5) + rand(i, 5) * TAU).sin() * (14.0 + near * 18.0);
        let size = 2.2 + near * 5.2;
        let turn = (t * (0.6 + rand(i, 6) * 0.9) + rand(i, 7) * TAU).sin();
        let shape = vec2(size, size * (0.22 + 0.45 * turn.abs()));
        let tint = tints[i as usize % 3].gamma_multiply((0.55 + near * 0.35) * light);
        soft(mesh, rect.min + vec2(x, y), shape, turn * 1.4 + rand(i, 8) * TAU, 0.72 - near * 0.25, tint);
    }
}

fn snow(mesh: &mut Mesh, rect: Rect, t: f32, pointer: Option<Pos2>, light: f32) {
    let count = scaled(((rect.area() / 9_000.0) as u32).clamp(50, 170));
    for i in 0..count {
        let near = rand(i, 11).powi(3);
        let (across, down) = (rect.width() + 60.0, rect.height() + 40.0);
        let y = (rand(i, 12) * down + t * (15.0 + near * 55.0)).rem_euclid(down) - 20.0;
        let x = (rand(i, 13) * across + t * (4.0 + near * 14.0)).rem_euclid(across) - 30.0
            + (t * (0.4 + rand(i, 14) * 0.6) + rand(i, 15) * TAU).sin() * (6.0 + near * 14.0);
        let mut at = rect.min + vec2(x, y);
        if let Some(cursor) = pointer {
            let away = at - cursor;
            let distance = away.length().max(0.5);
            at += away / distance * (smooth(1.0 - distance / 150.0) * 46.0);
        }
        let size = 1.3 + near * 5.5;
        soft(mesh, at, Vec2::splat(size), 0.0, 0.25, Color32::WHITE.gamma_multiply((0.62 - near * 0.28) * light));
    }
}

fn fireflies(mesh: &mut Mesh, rect: Rect, t: f32, pointer: Option<Pos2>, light: f32) {
    for i in 0..scaled(46) {
        let (a, b) = (rand(i, 21) * TAU, rand(i, 22) * TAU);
        let pace = 0.08 + rand(i, 23) * 0.12;
        let near = rand(i, 24).powi(2);
        let mut at = pos2(
            rect.left() + rect.width() * (rand(i, 25) + (t * pace + a).sin() * 0.05) + (t * pace * 2.3 + b).sin() * 22.0,
            rect.top() + rect.height() * (0.38 + rand(i, 26) * 0.56 + (t * pace * 1.4 + b).cos() * 0.04),
        );
        let mut close = 0.0;
        if let Some(cursor) = pointer {
            // They gather into a loose ring, not onto the point.
            let (y, x) = (t * 0.35 + a).sin_cos();
            let home = cursor + vec2(x, y * 0.8) * (45.0 + rand(i, 27) * 80.0);
            close = smooth(1.0 - at.distance(cursor) / 280.0);
            at += (home - at) * close * 0.6;
        }
        let beat = smooth(0.5 + 0.5 * (t * (0.5 + rand(i, 28) * 0.7) + a * 3.0).sin());
        let shine = (0.05 + 0.95 * beat).max(close * 0.7) * light;
        let colour = if rand(i, 29) > 0.3 { rgb(0xe4f58a) } else { rgb(0xffe08a) };
        let size = 0.9 + near * 1.8;
        soft(mesh, at, Vec2::splat(size * 11.0), 0.0, 0.0, additive(colour, 0.20 * shine));
        soft(mesh, at, Vec2::splat(size * 1.8), 0.0, 0.35, additive(rgb(0xfffbe0), shine));
    }
}

/// Thin banks of mist, drifting across at their own heights.
fn mist(mesh: &mut Mesh, view: View, t: f32, light: f32) {
    let rect = view.rect;
    for i in 0..scaled(9) {
        let deep = rand(i, 71);
        let reach = rect.width() * (0.20 + rand(i, 72) * 0.16);
        let across = rect.width() + 2.0 * reach;
        let x = (rand(i, 73) * across + t * (5.0 + deep * 9.0)).rem_euclid(across) - reach;
        let y = view.place(pos2(0.5, 0.58 + deep * 0.30)).y + (t * 0.07 + rand(i, 74) * TAU).sin() * 6.0;
        let ink = rgb(0xdcd3d2).gamma_multiply((0.13 + rand(i, 75) * 0.08) * light);
        soft(mesh, pos2(rect.left() + x, y), vec2(reach, rect.height() * (0.022 + deep * 0.028)), 0.0, 0.0, ink);
    }
}

/// Some of the stars twinkle, and now and then one falls.
fn twinkles(mesh: &mut Mesh, view: View, t: f32, count: u32, floor: f32, light: f32) {
    for i in 0..scaled(count) {
        let at = view.place(pos2(rand(i, 31), rand(i, 32).powf(1.2) * floor));
        let wave = 0.5 + 0.5 * (t * (0.5 + rand(i, 33) * 1.3) + rand(i, 34) * TAU).sin();
        let shine = wave.powi(3) * light;
        let tint = if rand(i, 35) > 0.5 { rgb(0xcfdcff) } else { rgb(0xfff0dc) };
        let size = 1.0 + rand(i, 36) * 0.9;
        soft(mesh, at, Vec2::splat(size * 3.4), 0.0, 0.0, additive(tint, 0.35 * shine));
        soft(mesh, at, Vec2::splat(size), 0.0, 0.4, additive(tint, 0.9 * shine));
    }
    const EVERY: f32 = 26.0;
    let (which, since) = ((t / EVERY) as u32, t % EVERY);
    if since < 0.9 {
        let from = view.place(pos2(0.15 + rand(which, 37) * 0.6, 0.05 + rand(which, 38) * 0.2));
        let along = vec2(0.86, 0.34 + rand(which, 39) * 0.3).normalized();
        let k = since / 0.9;
        let head = from + along * (260.0 * k);
        let tail = head - along * (110.0 * (1.0 - (2.0 * k - 1.0).abs()));
        let across = vec2(-along.y, along.x) * 0.9;
        let base = mesh.vertices.len() as u32;
        let glow = additive(Color32::WHITE, 0.8 * (1.0 - k) * light);
        mesh.colored_vertex(tail, Color32::TRANSPARENT);
        mesh.colored_vertex(head + across, glow);
        mesh.colored_vertex(head - across, glow);
        mesh.add_triangle(base, base + 1, base + 2);
    }
}

/// Sunlight catching the ripples along the sun's path.
fn glitter(mesh: &mut Mesh, view: View, t: f32, sun: f32, top: f32, bottom: f32, light: f32) {
    for i in 0..scaled(26) {
        let deep = rand(i, 41).powf(1.4);
        let at = view.place(pos2(sun + (rand(i, 42) - 0.5) * (0.035 + deep * 0.10), top + (bottom - top) * deep));
        let wave = (0.5 + 0.5 * (t * (0.7 + rand(i, 43) * 1.1) + rand(i, 44) * TAU).sin()).powi(4);
        soft(mesh, at, vec2(5.0 + deep * 20.0, 0.9 + deep * 1.8), 0.0, 0.15, additive(rgb(0xffdcae), 0.5 * wave * light));
    }
}

/// Rain falling past, near and far, and the rings it leaves on the river.
fn rain(mesh: &mut Mesh, view: View, t: f32, shore: f32, light: f32) {
    let rect = view.rect;
    let slant = vec2(-0.10, 1.0);
    for i in 0..scaled(80) {
        let near = rand(i, 51).powi(2);
        let length = 16.0 + near * 46.0;
        let (across, down) = (rect.width() + 160.0, rect.height() + 2.0 * length);
        let fallen = rand(i, 52) * down + t * (430.0 + near * 620.0);
        // Another place each time, so no drop is seen to repeat.
        let round = (fallen / down).floor() as u32;
        let x = rand(i * 131 + round % 4096, 53) * across;
        let head = rect.min + vec2(x, 0.0) + slant * (fallen.rem_euclid(down) - length);
        let tail = head - slant * length;
        let half = vec2(0.45 + near * 0.55, 0.0);
        let ink = Color32::from_rgb(0xc4, 0xcf, 0xe2).gamma_multiply((0.10 + near * 0.16) * light);
        let base = mesh.vertices.len() as u32;
        mesh.colored_vertex(tail, Color32::TRANSPARENT);
        mesh.colored_vertex(head + half, ink);
        mesh.colored_vertex(head - half, ink);
        mesh.add_triangle(base, base + 1, base + 2);
    }
    const SIDES: u32 = 14;
    for i in 0..scaled(26) {
        let turn = t * (0.55 + rand(i, 54) * 0.35) + rand(i, 55);
        let (round, age) = (turn.floor() as u32 % 4096, turn.fract());
        let deep = rand(i * 71 + round, 56).powf(0.8);
        let at = view.place(pos2(rand(i * 97 + round, 57), shore + 0.03 + (0.97 - shore) * deep));
        let size = (3.0 + deep * 17.0) * (0.15 + 0.85 * age);
        let ink = Color32::from_rgb(0xb4, 0xc0, 0xd6).gamma_multiply((0.16 + deep * 0.16) * (1.0 - age) * light);
        let base = mesh.vertices.len() as u32;
        for side in 0..SIDES {
            let (sin, cos) = (side as f32 / SIDES as f32 * TAU).sin_cos();
            let out = vec2(cos, sin * 0.28);
            mesh.colored_vertex(at + out * (size - 1.6).max(0.0), Color32::TRANSPARENT);
            mesh.colored_vertex(at + out * size, ink);
            mesh.colored_vertex(at + out * (size + 1.2), Color32::TRANSPARENT);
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

/// Faint lines between the stars near the cursor, and nowhere else.
fn constellation(mesh: &mut Mesh, view: View, t: f32, pointer: Option<Pos2>, colours: Colours, light: f32) {
    let stars: Vec<Pos2> = (0..scaled(90).max(50))
        .map(|i| view.place(pos2(rand(i, 61), rand(i, 62) * 0.80)))
        .collect();
    let close = |at: Pos2| pointer.map_or(0.0, |cursor| smooth(1.0 - at.distance(cursor) / 330.0));
    let line = colours.accent.lerp_to_gamma(Color32::WHITE, 0.65);
    for (i, a) in stars.iter().enumerate() {
        let here = close(*a);
        if here > 0.0 {
            for b in &stars[i + 1..] {
                let (length, there) = (a.distance(*b), close(*b));
                if length < 170.0 && length > 8.0 && there > 0.0 {
                    // Stops short of the stars, like a star chart.
                    let along = (*b - *a) / length;
                    let (from, to) = (*a + along * 6.0, *b - along * 6.0);
                    let across = vec2(-along.y, along.x);
                    let ink = line.gamma_multiply(0.42 * here * there * (1.0 - length / 170.0).sqrt() * light);
                    let base = mesh.vertices.len() as u32;
                    for at in [from, to] {
                        mesh.colored_vertex(at - across * 1.1, Color32::TRANSPARENT);
                        mesh.colored_vertex(at, ink);
                        mesh.colored_vertex(at + across * 1.1, Color32::TRANSPARENT);
                    }
                    for k in 0..2 {
                        mesh.add_triangle(base + k, base + k + 1, base + k + 3);
                        mesh.add_triangle(base + k + 1, base + k + 4, base + k + 3);
                    }
                }
            }
        }
        let i = i as u32;
        let wave = 0.75 + 0.25 * (t * (0.5 + rand(i, 63)) + rand(i, 64) * TAU).sin();
        let size = 1.0 + rand(i, 65).powi(3) * 1.3 + here * 0.7;
        soft(mesh, *a, Vec2::splat(size * 4.0), 0.0, 0.0, additive(rgb(0xcfdcff), (0.16 + 0.3 * here) * wave * light));
        soft(mesh, *a, Vec2::splat(size), 0.0, 0.4, additive(Color32::WHITE, (0.55 + 0.45 * here) * wave * light));
    }
}

/// The scene: its picture, and what moves over it. `left` is how much of its
/// light the dim setting leaves, `lean` how far the mouse has moved it.
#[allow(clippy::too_many_arguments)]
pub(super) fn scene(
    backdrop: Backdrop,
    plate: &Plate,
    texture: TextureId,
    rect: Rect,
    t: f32,
    pointer: Option<Pos2>,
    lean: Vec2,
    colours: Colours,
    left: f32,
) -> (Mesh, Mesh) {
    let view = View::new(rect, lean);
    let picture = grid(backdrop, texture, view, t, plate.light * left);
    let mut over = Mesh::default();
    match backdrop {
        Backdrop::Sakura => petals(&mut over, rect, t, 38, 0.85 * left),
        Backdrop::SakuraDusk => petals(&mut over, rect, t, 28, 0.75 * left),
        Backdrop::SnowyMountains => snow(&mut over, rect, t, pointer, left),
        Backdrop::Fireflies => fireflies(&mut over, rect, t, pointer, left),
        Backdrop::StarryNight => twinkles(&mut over, view, t, 44, 0.72, left),
        Backdrop::Aurora => twinkles(&mut over, view, t, 22, 0.45, 0.8 * left),
        Backdrop::OceanSunset => glitter(&mut over, view, t, 0.575, 0.605, 0.93, left),
        Backdrop::PalmBeach => glitter(&mut over, view, t, 0.425, 0.66, 0.77, 0.8 * left),
        Backdrop::RainyCity => rain(&mut over, view, t, 0.665, left),
        Backdrop::MistyPines => mist(&mut over, view, t, 0.8 * left),
        Backdrop::AboveClouds => twinkles(&mut over, view, t, 30, 0.40, 0.9 * left),
        Backdrop::Constellation => constellation(&mut over, view, t, pointer, colours, left),
        _ => {}
    }
    (picture, over)
}

/// The picture leans a little towards the mouse, easing there and back.
pub(super) fn lean(ctx: &egui::Context, rect: Rect, pointer: Option<Pos2>, time: f64) -> Vec2 {
    let id = egui::Id::unique("backdrop-lean");
    let (now, last) = ctx.data(|data| data.get_temp::<(Vec2, f64)>(id)).unwrap_or((Vec2::ZERO, time));
    let wanted = pointer.map_or(Vec2::ZERO, |at| {
        let off = (at - rect.center()) / rect.size();
        off.clamp(Vec2::splat(-0.5), Vec2::splat(0.5)) * 0.016
    });
    let dt = (time - last).clamp(0.0, 0.25) as f32;
    let next = now + (wanted - now) * (1.0 - (-dt * 2.2).exp());
    ctx.data_mut(|data| data.insert_temp(id, (next, time)));
    next
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_picture_opens_and_the_quality_sets_its_size() {
        for backdrop in Backdrop::ALL {
            let Some(plate) = plate(backdrop) else { continue };
            let full = decode(plate.file, 1920).unwrap_or_else(|| panic!("{backdrop:?}"));
            assert_eq!(full.size(), [1920, 1080], "{backdrop:?}");
            assert_eq!(decode(plate.thumb, 320).unwrap().size(), [320, 180], "{backdrop:?}");
        }
        let plate = plate(Backdrop::Aurora).unwrap();
        assert_eq!(decode(plate.file, 1280).unwrap().size(), [1280, 720]);
    }

    /// However the window is shaped and wherever the mouse leans it, no
    /// corner of the grid may reach past the picture's edge.
    #[test]
    fn the_grid_stays_inside_the_picture() {
        for size in [vec2(1920.0, 1080.0), vec2(700.0, 1000.0), vec2(2560.0, 900.0)] {
            let rect = Rect::from_min_size(Pos2::ZERO, size);
            for backdrop in Backdrop::ALL.into_iter().filter(|b| plate(*b).is_some()) {
                for (step, lean) in [vec2(0.008, 0.008), vec2(-0.008, -0.008)].into_iter().cycle().take(40).enumerate() {
                    let mesh = grid(backdrop, TextureId::default(), View::new(rect, lean), step as f32 * 7.3, 1.0);
                    for vertex in &mesh.vertices {
                        let uv = vertex.uv;
                        assert!((0.0..=1.0).contains(&uv.x) && (0.0..=1.0).contains(&uv.y), "{backdrop:?} {uv:?}");
                    }
                }
            }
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
    fn the_lean_eases_to_the_mouse_and_back() {
        let ctx = egui::Context::default();
        let rect = Rect::from_min_size(Pos2::ZERO, vec2(1000.0, 600.0));
        let corner = Some(rect.right_bottom());
        assert_eq!(lean(&ctx, rect, corner, 0.0), Vec2::ZERO, "no jump at first");
        let early = lean(&ctx, rect, corner, 0.1);
        let mut late = early;
        for step in 2..60 {
            late = lean(&ctx, rect, corner, f64::from(step) * 0.1);
        }
        assert!(early.x > 0.0 && early.x < late.x && late.x <= 0.0081, "{early:?} {late:?}");
        for step in 60..140 {
            late = lean(&ctx, rect, None, f64::from(step) * 0.1);
        }
        assert!(late.length() < 0.0002, "{late:?}");
    }
}
