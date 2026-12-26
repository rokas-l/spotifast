//! Custom build: the painted scenes. Each is one picture made ahead of time
//! (the scripts in `assets/backdrops/`), moved as `motion` says, with what
//! `drift` floats over it. The graphics card does the work: a frame is a few
//! hundred vertices, however detailed the picture is.
//!
//! Only the scene in use is held, on the graphics card. It is read off the
//! UI thread, where it is also toned so that text stays readable on it, its
//! stars are found and the colour of its sky is taken. The copy in memory is
//! dropped once it has been handed over.

use super::motion::{self, Bank, View};
use super::{Backdrop, Colours, Look, Quality, drift, rand, scaled, smooth};
use egui::{Color32, Mesh, Pos2, Rect, TextureHandle, TextureId, TextureOptions, Vec2, pos2, vec2};
use std::sync::{Arc, Mutex};

#[derive(Clone, Copy)]
pub(super) struct Plate {
    pub file: &'static [u8],
    thumb: &'static [u8],
    /// Shown until the picture is ready.
    pub tone: u32,
    /// How far down its sky has stars, 0 for none.
    stars: f32,
    pub extra: Extra,
}

/// A second, small texture some scenes hang over their picture.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Extra {
    None,
    /// The picture's aurora without its stars.
    Curtains,
    /// A tile of noise to make fog and thin cloud from.
    Fog,
}

macro_rules! plate {
    ($name:literal, $tone:literal, $stars:literal, $extra:ident) => {
        Some(&Plate {
            file: include_bytes!(concat!("../../assets/backdrops/", $name, ".jpg")),
            thumb: include_bytes!(concat!("../../assets/backdrops/thumbs/", $name, ".jpg")),
            tone: $tone,
            stars: $stars,
            extra: Extra::$extra,
        })
    };
}

pub(super) fn plate(backdrop: Backdrop) -> Option<&'static Plate> {
    match backdrop {
        Backdrop::Plain | Backdrop::Gradient | Backdrop::AlbumCover | Backdrop::CursorLight => None,
        Backdrop::StarryNight | Backdrop::Constellation => plate!("starry_night", 0x0b1428, 0.64, None),
        Backdrop::Sky => plate!("sunset_sky", 0x5a5068, 0.0, None),
        Backdrop::Aurora => plate!("aurora", 0x0a1c2a, 0.55, Curtains),
        Backdrop::Sakura => plate!("sakura", 0x5e4858, 0.0, None),
        Backdrop::SakuraDusk => plate!("sakura_dusk", 0x5a4660, 0.0, None),
        Backdrop::PalmBeach => plate!("palm_beach", 0x6a5450, 0.0, None),
        Backdrop::OceanSunset => plate!("ocean_sunset", 0x6a4e48, 0.0, None),
        Backdrop::SnowyMountains => plate!("snowy_mountains", 0x4c5a78, 0.0, Fog),
        Backdrop::RainyCity => plate!("rainy_city", 0x2a3040, 0.0, Fog),
        Backdrop::Fireflies => plate!("fireflies", 0x3c4c44, 0.0, Fog),
        Backdrop::MistyPines => plate!("misty_pines", 0x626a78, 0.0, Fog),
        Backdrop::AboveClouds => plate!("above_clouds", 0x2c3a5a, 0.42, Fog),
    }
}

/// Scenes that only drift look the same at half the frames.
pub(super) fn slow(backdrop: Backdrop, t: f32) -> bool {
    match backdrop {
        // A falling star is quick.
        Backdrop::StarryNight | Backdrop::Aurora | Backdrop::AboveClouds => !drift::meteor_near(t),
        _ => matches!(backdrop, Backdrop::Sky | Backdrop::OceanSunset | Backdrop::PalmBeach | Backdrop::MistyPines),
    }
}

// --- the pictures ------------------------------------------------------------

/// A star in a picture: where it is, 0..1, and how bright next to the others.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Star {
    pub at: Pos2,
    pub bright: f32,
    pub tint: Color32,
}

/// A picture ready to be shown, and what was read from it.
#[derive(Clone)]
pub(super) struct Ready {
    pub picture: TextureHandle,
    pub extra: Option<TextureHandle>,
    pub stars: Arc<[Star]>,
    /// The colour of the top of its sky.
    pub top: Color32,
}

#[derive(Clone)]
struct Held {
    file: *const u8,
    quality: Quality,
    ready: Arc<Mutex<Option<Ready>>>,
}
// SAFETY: `file` is only compared, never read through; it names a static.
unsafe impl Send for Held {}
// SAFETY: as above.
unsafe impl Sync for Held {}

fn held_id() -> egui::Id {
    egui::Id::unique("backdrop-plate")
}

fn open(bytes: &[u8], width: u32) -> Option<image::RgbImage> {
    let picture = image::load_from_memory(bytes).ok()?.into_rgb8();
    Some(if picture.width() > width {
        let height = picture.height() * width / picture.width();
        image::imageops::resize(&picture, width, height, image::imageops::FilterType::Triangle)
    } else {
        picture
    })
}

/// How bright a picture's broad light places may be, 0..1. White text on
/// this has a contrast of 4.5 to 1.
const BRIGHT: f32 = 0.46;
/// How much stronger its colours get, as toning down alone greys them.
const RICH: f32 = 1.30;

fn luma(pixel: &[u8]) -> f32 {
    (0.2126 * f32::from(pixel[0]) + 0.7152 * f32::from(pixel[1]) + 0.0722 * f32::from(pixel[2])) / 255.0
}

/// Tones a picture so that text can be read on it: its light places are
/// brought down and its colours kept strong. The lighter it was the steeper
/// the curve, or the haze of a day picture would come out as plain grey; and
/// the few brightest places, such as the sun, still shine. A night picture is
/// dark enough and keeps its light. This is done once, when the picture is
/// read, and not again as it is shown.
fn tone(picture: &mut image::RgbImage) {
    let mut counts = [0_usize; 256];
    for pixel in picture.pixels() {
        counts[(luma(&pixel.0) * 255.0) as usize] += 1;
    }
    // The brightness only a twelfth of the picture is over.
    let mut over = (picture.width() * picture.height()) as usize / 12;
    let light = counts.iter().rposition(|count| {
        let reached = over < *count;
        over = over.saturating_sub(*count);
        reached
    });
    let light = light.unwrap_or(255).max(1) as f32 / 255.0;
    let keep = (BRIGHT / light).min(1.0);
    let steep = 1.0 + 0.62 * (1.0 - keep);
    let top = (BRIGHT + 2.4 * (1.0 - light)).min(0.88);
    let gains: Vec<f32> = (0..256)
        .map(|at| {
            let at = (at as f32 / 255.0).max(0.002);
            if keep == 1.0 {
                return 1.0;
            }
            let over = ((at - light) / (1.0 - light).max(0.01)).max(0.0);
            (BRIGHT * (at / light).min(1.0).powf(steep) + (top - BRIGHT) * over * (0.4 + 0.6 * over)) / at
        })
        .collect();
    for pixel in picture.pixels_mut() {
        let grey = luma(&pixel.0) * 255.0;
        let gain = gains[grey as usize];
        for channel in &mut pixel.0 {
            *channel = ((grey + (f32::from(*channel) - grey) * RICH) * gain).round().clamp(0.0, 255.0) as u8;
        }
    }
}

fn coloured(picture: &image::RgbImage) -> egui::ColorImage {
    egui::ColorImage::from_rgb([picture.width() as usize, picture.height() as usize], picture.as_raw())
}

/// The stars of a picture, the brightest first: small points well over all
/// that is round them, down to `floor`.
fn find_stars(picture: &image::RgbImage, floor: f32) -> Vec<Star> {
    const FAR: u32 = 6;
    const MOST: usize = 170;
    let (w, h) = picture.dimensions();
    let end = ((h as f32 * floor) as u32).min(h.saturating_sub(FAR));
    let at = |x: u32, y: u32| luma(&picture.get_pixel(x, y).0);
    let mut found: Vec<(f32, u32, u32)> = Vec::new();
    for y in FAR..end {
        for x in FAR..w.saturating_sub(FAR) {
            let here = at(x, y);
            if here < 0.24 {
                continue;
            }
            let round = [(x - FAR, y), (x + FAR, y), (x, y - FAR), (x, y + FAR), (x - 4, y - 4), (x + 4, y + 4), (x - 4, y + 4), (x + 4, y - 4)];
            let around = round.into_iter().map(|(x, y)| at(x, y)).fold(0.0, f32::max);
            if here - around < 0.16 {
                continue;
            }
            let highest = (y - 2..=y + 2).all(|b| (x - 2..=x + 2).all(|a| at(a, b) <= here));
            if highest {
                found.push((here - around, x, y));
            }
        }
    }
    found.sort_by(|a, b| b.0.total_cmp(&a.0));
    let mut stars: Vec<(f32, u32, u32)> = Vec::new();
    for star in found {
        if stars.len() == MOST {
            break;
        }
        if stars.iter().all(|(_, x, y)| x.abs_diff(star.1) + y.abs_diff(star.2) > 9) {
            stars.push(star);
        }
    }
    let most = stars.first().map_or(1.0, |star| star.0);
    let stars = stars.into_iter().enumerate().map(|(i, (over, x, y))| Star {
        at: pos2((x as f32 + 0.5) / w as f32, (y as f32 + 0.5) / h as f32),
        bright: over / most,
        tint: Color32::from_rgb(0xcf, 0xdc, 0xff).lerp_to_gamma(Color32::from_rgb(0xff, 0xee, 0xd8), smooth(rand(i as u32, 35))),
    });
    stars.collect()
}

/// The colour a picture's top gives the page: that of its sky, made a little
/// clearer so that it shows as a tint.
fn top_of(picture: &image::RgbImage) -> Color32 {
    let (mut sum, mut count) = ([0.0_f64; 3], 0.0);
    for y in (0..picture.height() * 3 / 10).step_by(9) {
        for x in (0..picture.width()).step_by(9) {
            let pixel = picture.get_pixel(x, y).0;
            for (sum, channel) in sum.iter_mut().zip(pixel) {
                *sum += f64::from(channel);
            }
            count += 1.0;
        }
    }
    let mean = sum.map(|sum| (sum / f64::max(count, 1.0)) as f32);
    let grey = (mean[0] + mean[1] + mean[2]) / 3.0;
    let clear = mean.map(|channel| (grey + (channel - grey) * 1.7).max(0.0));
    // As light as a song's colour is, whatever the hour in the picture.
    let most = clear.into_iter().fold(1.0, f32::max);
    let [r, g, b] = clear.map(|channel| (channel / most * 138.0) as u8);
    Color32::from_rgb(r, g, b)
}

/// The aurora in a picture, on its own: how green it is there is how much
/// of it there is. The stars are left out.
fn curtains(picture: &image::RgbImage) -> egui::ColorImage {
    const SIZE: [u32; 2] = [480, 270];
    let step = (picture.width() / SIZE[0]).max(1);
    let mut out = Vec::with_capacity((SIZE[0] * SIZE[1]) as usize);
    let mut block: Vec<[u8; 3]> = Vec::new();
    for y in 0..SIZE[1] {
        for x in 0..SIZE[0] {
            block.clear();
            for dy in 0..step + 2 {
                for dx in 0..step + 2 {
                    let (px, py) = (x * picture.width() / SIZE[0] + dx, y * picture.height() / SIZE[1] + dy);
                    block.push(picture.get_pixel(px.min(picture.width() - 1), py.min(picture.height() - 1)).0);
                }
            }
            // A star is the brightest few of them.
            block.sort_by(|a, b| luma(a).total_cmp(&luma(b)));
            let calm = &block[..(block.len() / 2).max(1)];
            let mean = [0, 1, 2].map(|k| calm.iter().map(|p| f32::from(p[k])).sum::<f32>() / calm.len() as f32);
            let much = smooth((mean[1].max(mean[2] * 0.9) - 34.0) / 90.0);
            let [r, g, b] = mean.map(|channel| (channel * much).round() as u8);
            out.push(Color32::from_rgba_premultiplied(r, g, b, (much * 255.0) as u8));
        }
    }
    egui::ColorImage::new(SIZE.map(|n| n as usize), out)
}

/// A tile of cloudy noise, as thickness, whose edges meet.
fn fog() -> egui::ColorImage {
    const SIZE: u32 = 128;
    let lattice = |x: u32, y: u32, cells: u32, seed: u32| rand(x % cells + (y % cells) * cells, 80 + seed);
    let noise = |x: f32, y: f32, cells: u32, seed: u32| {
        let (gx, gy) = (x * cells as f32, y * cells as f32);
        let (cx, cy) = (gx as u32, gy as u32);
        let (fx, fy) = (smooth(gx.fract()), smooth(gy.fract()));
        let top = lattice(cx, cy, cells, seed) * (1.0 - fx) + lattice(cx + 1, cy, cells, seed) * fx;
        let low = lattice(cx, cy + 1, cells, seed) * (1.0 - fx) + lattice(cx + 1, cy + 1, cells, seed) * fx;
        top * (1.0 - fy) + low * fy
    };
    let mut out = egui::ColorImage::filled([SIZE as usize; 2], Color32::TRANSPARENT);
    for (i, pixel) in out.pixels_mut().iter_mut().enumerate() {
        let (x, y) = ((i as u32 % SIZE) as f32 / SIZE as f32, (i as u32 / SIZE) as f32 / SIZE as f32);
        let sum = [(3, 0.50), (6, 0.27), (12, 0.15), (24, 0.08)]
            .into_iter()
            .enumerate()
            .map(|(seed, (cells, weight))| noise(x, y, cells, seed as u32) * weight)
            .sum::<f32>();
        let thick = (smooth((sum - 0.28) / 0.46) * 255.0).round() as u8;
        *pixel = Color32::from_rgba_premultiplied(thick, thick, thick, thick);
    }
    out
}

/// Everything there is to a picture, before the graphics card has it.
pub(super) struct Read {
    pub picture: egui::ColorImage,
    pub extra: Option<egui::ColorImage>,
    pub stars: Vec<Star>,
    pub top: Color32,
}

pub(super) fn read(plate: &Plate, width: u32) -> Option<Read> {
    let mut picture = open(plate.file, width)?;
    let stars = if plate.stars > 0.0 { find_stars(&picture, plate.stars) } else { Vec::new() };
    let top = top_of(&picture);
    tone(&mut picture);
    let extra = match plate.extra {
        Extra::None => None,
        Extra::Curtains => Some(curtains(&picture)),
        Extra::Fog => Some(fog()),
    };
    Some(Read { picture: coloured(&picture), extra, stars, top })
}

/// How the second texture is looked up: fog goes round and round.
pub(super) fn extra_options(extra: Extra) -> TextureOptions {
    if extra == Extra::Fog { TextureOptions::LINEAR_REPEAT } else { TextureOptions::LINEAR }
}

/// The picture for `plate`, or none while it is still being read. Asking
/// for another one lets the last go.
pub(super) fn ready(ctx: &egui::Context, plate: &'static Plate, quality: Quality) -> Option<Ready> {
    let file = plate.file.as_ptr();
    if let Some(held) = ctx.data(|data| data.get_temp::<Held>(held_id()))
        && held.file == file
        && held.quality == quality
    {
        return held.ready.lock().ok()?.clone();
    }
    let ready = Arc::new(Mutex::new(None));
    let held = Held { file, quality, ready: ready.clone() };
    ctx.data_mut(|data| data.insert_temp(held_id(), held));
    let width = match quality {
        Quality::Low => 1280,
        Quality::Medium => 1600,
        Quality::High => 1920,
    };
    let ctx = ctx.clone();
    let work = move || {
        let Some(read) = read(plate, width) else {
            log::warn!("a background picture could not be read");
            return;
        };
        let extra = read
            .extra
            .map(|extra| ctx.load_texture("backdrop-extra", extra, extra_options(plate.extra)));
        let picture = ctx.load_texture("backdrop-plate", read.picture, TextureOptions::LINEAR);
        if let Ok(mut slot) = ready.lock() {
            *slot = Some(Ready { picture, extra, stars: read.stars.into(), top: read.top });
        }
        ctx.request_repaint();
    };
    if let Err(error) = std::thread::Builder::new().name("backdrop".into()).spawn(work) {
        log::warn!("no thread for the background picture: {error}");
    }
    None
}

/// The colour of the top of the picture for `plate`: its tone until it has
/// been read.
pub(super) fn top_colour(ctx: &egui::Context, plate: &'static Plate) -> Color32 {
    ctx.data(|data| data.get_temp::<Held>(held_id()))
        .filter(|held| held.file == plate.file.as_ptr())
        .and_then(|held| held.ready.lock().ok()?.as_ref().map(|ready| ready.top))
        .unwrap_or_else(|| super::rgb(plate.tone))
}

/// Lets the picture go, for a backdrop that has none.
pub(super) fn release(ctx: &egui::Context) {
    let held = ctx.data(|data| data.get_temp::<Held>(held_id()).is_some());
    if held {
        ctx.data_mut(|data| data.remove::<Held>(held_id()));
    }
}

/// The small picture for the picker in Settings, toned as the large one is.
pub(super) fn thumb(ctx: &egui::Context, plate: &'static Plate) -> Option<TextureId> {
    let id = egui::Id::unique(("backdrop-thumb", plate.thumb.as_ptr() as usize));
    if let Some(handle) = ctx.data(|data| data.get_temp::<TextureHandle>(id)) {
        return Some(handle.id());
    }
    let mut picture = open(plate.thumb, 320)?;
    tone(&mut picture);
    let handle = ctx.load_texture("backdrop-thumb", coloured(&picture), TextureOptions::LINEAR);
    let texture = handle.id();
    ctx.data_mut(|data| data.insert_temp(id, handle));
    Some(texture)
}

// --- the mouse -----------------------------------------------------------------

/// The mouse as the scenes see it, kept between frames.
#[derive(Clone, Copy, Debug, Default)]
struct Follow {
    lean: Vec2,
    speed: Vec2,
    at: Pos2,
    near: f32,
    last: f64,
}

fn follow_id() -> egui::Id {
    egui::Id::unique("backdrop-follow")
}

/// Where the lean is going for a mouse at `pointer`.
fn leaning(rect: Rect, pointer: Option<Pos2>, mouse: f32) -> Vec2 {
    pointer.map_or(Vec2::ZERO, |at| {
        let off = (at - rect.center()) / rect.size() * 2.0;
        off.clamp(Vec2::splat(-1.0), Vec2::splat(1.0)) * motion::LEAN * mouse
    })
}

/// Whether the scene has come to rest where the mouse wants it.
pub(super) fn settled(ctx: &egui::Context, rect: Rect, pointer: Option<Pos2>, mouse: f32) -> bool {
    let now = ctx.data(|data| data.get_temp::<Follow>(follow_id())).unwrap_or_default();
    let near = if pointer.is_some() && mouse > 0.0 { 1.0 } else { 0.0 };
    (now.lean - leaning(rect, pointer, mouse)).length() < 0.00012
        && now.speed.length() < 0.0004
        && (now.near - near).abs() < 0.01
        && pointer.is_none_or(|at| near == 0.0 || at.distance(now.at) < 0.8)
}

/// Follows the mouse: the picture leans a little towards it, gathering speed
/// and slowing down again, there and back, whatever the frame rate.
pub(super) fn follow(ctx: &egui::Context, rect: Rect, pointer: Option<Pos2>, mouse: f32, time: f64) -> (Vec2, drift::Cursor) {
    let mut now = ctx
        .data(|data| data.get_temp::<Follow>(follow_id()))
        .unwrap_or(Follow { last: time, ..Default::default() });
    let dt = (time - now.last).clamp(0.0, 0.25) as f32;
    now.last = time;
    // A spring that never overshoots, solved for the time that has passed.
    const PULL: f32 = 3.4;
    let off = now.lean - leaning(rect, pointer, mouse);
    let give = (now.speed + off * PULL) * dt;
    let fade = (-PULL * dt).exp();
    now.lean = leaning(rect, pointer, mouse) + (off + give) * fade;
    now.speed = (now.speed - give * PULL) * fade;
    let here = pointer.filter(|_| mouse > 0.0);
    if let Some(at) = here {
        // It appears where the mouse is, and glides after it from there.
        now.at = if now.near < 0.02 { at } else { now.at + (at - now.at) * (1.0 - (-dt * 7.0).exp()) };
    }
    let near = if here.is_some() { 1.0 } else { 0.0 };
    now.near += (near - now.near) * (1.0 - (-dt * 2.6).exp());
    ctx.data_mut(|data| data.insert_temp(follow_id(), now));
    let lean = Vec2::splat(motion::LEAN * 2.0);
    (now.lean.clamp(-lean, lean), drift::Cursor { at: now.at, near: now.near * mouse })
}

// --- the scenes ------------------------------------------------------------------

/// What a scene is drawn with.
pub(super) struct Set<'a> {
    pub view: View,
    pub t: f32,
    pub cursor: drift::Cursor,
    pub colours: Colours,
    pub look: Look,
    pub picture: TextureId,
    pub extra: Option<TextureId>,
    pub stars: &'a [Star],
}

const fn bank(top: f32, bottom: f32, fine: f32, pace: f32, thick: f32, ink: u32) -> Bank {
    Bank { top, bottom, fine, pace, thick, ink }
}

/// The scene: its picture, what is hung over that, and what floats over both.
pub(super) fn scene(backdrop: Backdrop, set: &Set<'_>) -> [Mesh; 3] {
    let Set { view, t, cursor, colours, look, .. } = *set;
    // How much of its light the dim setting leaves.
    let left = 1.0 - look.dim.min(80) as f32 / 100.0;
    let amount = look.amount.min(200) as f32 / 100.0;
    let some = |n: u32| if look.amount == 0 { 0 } else { scaled((n as f32 * amount).round().max(1.0) as u32) };
    let picture = motion::plate(backdrop, set.picture, view, t, left, colours.main, look.tint);
    let hung = set.extra.map_or_else(Mesh::default, |extra| {
        let fog = |banks: &[Bank]| {
            let banks: Vec<Bank> =
                banks.iter().map(|b| Bank { thick: (b.thick * amount).min(0.9), ..*b }).collect();
            if look.amount == 0 { Mesh::default() } else { motion::fog(extra, view, t, &banks, left) }
        };
        match backdrop {
            Backdrop::Aurora => motion::curtains(extra, view, t, left, colours.main, look.tint),
            Backdrop::MistyPines => fog(&[
                bank(0.44, 0.66, 1.2, 0.0035, 0.42, 0x8f8a8e),
                bank(0.58, 0.78, 1.0, 0.0060, 0.46, 0x858690),
                bank(0.72, 0.92, 0.8, 0.0095, 0.30, 0x7c808a),
            ]),
            Backdrop::AboveClouds => fog(&[
                bank(0.40, 0.56, 1.1, 0.0045, 0.30, 0x6f86ae),
                bank(0.60, 1.10, 0.6, 0.0140, 0.26, 0x7488b0),
            ]),
            Backdrop::RainyCity => fog(&[
                bank(-0.05, 0.42, 0.9, 0.0060, 0.34, 0x4b5062),
                bank(0.40, 0.68, 1.1, 0.0040, 0.22, 0x5a5a66),
            ]),
            Backdrop::SnowyMountains => fog(&[
                bank(0.02, 0.40, 0.8, 0.0045, 0.26, 0x8f97a8),
                bank(0.52, 0.80, 1.0, 0.0085, 0.30, 0x8f8d9c),
            ]),
            Backdrop::Fireflies => fog(&[bank(0.47, 0.66, 1.2, 0.0035, 0.30, 0x6f7a78)]),
            _ => Mesh::default(),
        }
    });
    let mut over = Mesh::default();
    let own: Vec<Star>;
    let stars = if set.stars.is_empty() && plate(backdrop).is_some_and(|plate| plate.stars > 0.0) {
        own = drift::made_up_stars(0.6);
        &own
    } else {
        set.stars
    };
    match backdrop {
        Backdrop::Sakura => drift::petals(&mut over, view, t, some(46), 0.86 * left),
        Backdrop::SakuraDusk => drift::petals(&mut over, view, t, some(32), 0.74 * left),
        Backdrop::SnowyMountains => drift::snow(&mut over, view, t, cursor, amount, left),
        Backdrop::Fireflies => drift::fireflies(&mut over, view, t, cursor, some(54), left),
        Backdrop::StarryNight => {
            drift::stars(&mut over, view, t, stars, some(110), left);
            drift::meteors(&mut over, view, t, left);
        }
        Backdrop::Aurora => {
            drift::stars(&mut over, view, t, stars, some(60), 0.8 * left);
            drift::meteors(&mut over, view, t, 0.8 * left);
        }
        Backdrop::AboveClouds => {
            drift::stars(&mut over, view, t, stars, some(80), 0.85 * left);
            drift::meteors(&mut over, view, t, 0.9 * left);
        }
        Backdrop::OceanSunset => drift::glitter(&mut over, view, t, 0.5755, (0.597, 0.95), some(70), left),
        Backdrop::PalmBeach => drift::glitter(&mut over, view, t, 0.4245, (0.659, 0.778), some(44), 0.85 * left),
        Backdrop::RainyCity => drift::rain(&mut over, view, t, 0.662, amount, left),
        Backdrop::Constellation => {
            drift::stars(&mut over, view, t, stars, scaled(90), left);
            drift::constellation(&mut over, view, t, stars, cursor, colours, some(150), left);
        }
        _ => {}
    }
    [picture, hung, over]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_picture_opens_and_the_quality_sets_its_size() {
        for backdrop in Backdrop::ALL {
            let Some(plate) = plate(backdrop) else { continue };
            let full = open(plate.file, 1920).unwrap_or_else(|| panic!("{backdrop:?}"));
            assert_eq!(full.dimensions(), (1920, 1080), "{backdrop:?}");
            assert_eq!(open(plate.thumb, 320).unwrap().dimensions(), (320, 180), "{backdrop:?}");
        }
        let plate = plate(Backdrop::Aurora).unwrap();
        assert_eq!(open(plate.file, 1280).unwrap().dimensions(), (1280, 720));
    }

    /// With nothing dimmed, white text can be read on nearly all of every
    /// picture, and a dark one is not darkened for it.
    #[test]
    fn every_picture_is_toned_for_text_and_keeps_its_colour() {
        let linear = |c: f32| if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) };
        for backdrop in Backdrop::ALL {
            let Some(plate) = plate(backdrop) else { continue };
            let before = open(plate.file, 480).unwrap();
            let mut after = before.clone();
            tone(&mut after);
            let mut contrast: Vec<f32> = after
                .pixels()
                .map(|p| {
                    let [r, g, b] = p.0.map(|c| linear(f32::from(c) / 255.0));
                    1.05 / (0.2126 * r + 0.7152 * g + 0.0722 * b + 0.05)
                })
                .collect();
            contrast.sort_by(f32::total_cmp);
            let worst = contrast[contrast.len() / 10];
            assert!(worst >= 4.3, "{backdrop:?} {worst}");
            let mean = |p: &image::RgbImage| p.pixels().map(|p| luma(&p.0)).sum::<f32>() / (p.width() * p.height()) as f32;
            assert!(mean(&after) > mean(&before) * 0.55, "{backdrop:?} went dull");
            if matches!(backdrop, Backdrop::StarryNight | Backdrop::Aurora) {
                assert!(mean(&after) > mean(&before) * 0.9, "{backdrop:?} was dark enough");
            }
        }
    }

    #[test]
    fn the_night_pictures_give_their_own_stars() {
        for backdrop in [Backdrop::StarryNight, Backdrop::Aurora, Backdrop::AboveClouds] {
            let plate = plate(backdrop).unwrap();
            let read = read(plate, 1600).unwrap();
            assert!(read.stars.len() >= 60, "{backdrop:?} {}", read.stars.len());
            assert!(read.stars.iter().all(|star| star.at.y < plate.stars && star.bright > 0.0));
        }
    }

    #[test]
    fn the_fog_tile_meets_itself() {
        let tile = fog();
        let at = |x: usize, y: usize| i32::from(tile.pixels()[y * 128 + x].a());
        for i in 0..128 {
            assert!((at(0, i) - at(127, i)).abs() < 40 && (at(i, 0) - at(i, 127)).abs() < 40, "{i}");
        }
    }

    #[test]
    fn the_lean_eases_to_the_mouse_and_back_at_any_frame_rate() {
        let rect = Rect::from_min_size(Pos2::ZERO, vec2(1000.0, 600.0));
        let corner = Some(rect.right_bottom());
        let run = |fps: u32| {
            let ctx = egui::Context::default();
            let mut path = Vec::new();
            for step in 0..fps * 8 {
                let time = f64::from(step) / f64::from(fps);
                let pointer = corner.filter(|_| time < 4.0);
                let (lean, cursor) = follow(&ctx, rect, pointer, 1.0, time);
                if step % fps == 0 {
                    path.push((lean.x, cursor.near));
                }
            }
            assert!(settled(&ctx, rect, None, 1.0));
            assert!(!settled(&ctx, rect, corner, 1.0));
            path
        };
        let (slow, fast) = (run(10), run(60));
        assert_eq!(slow[0].0, 0.0, "no jump at first");
        assert!(slow[1].0 > 0.004 && slow[3].0 > 0.0078 && slow[3].0 <= 0.0081, "{slow:?}");
        assert!(slow[7].0.abs() < 0.0002, "{slow:?}");
        for (a, b) in slow.iter().zip(&fast) {
            assert!((a.0 - b.0).abs() < 0.0009, "{slow:?} {fast:?}");
        }
    }

    #[test]
    fn no_mouse_movement_means_none() {
        let ctx = egui::Context::default();
        let rect = Rect::from_min_size(Pos2::ZERO, vec2(1000.0, 600.0));
        for step in 0..30 {
            let (lean, cursor) = follow(&ctx, rect, Some(pos2(900.0, 500.0)), 0.0, f64::from(step) * 0.1);
            assert_eq!((lean, cursor.near), (Vec2::ZERO, 0.0));
        }
        assert!(settled(&ctx, rect, Some(pos2(900.0, 500.0)), 0.0));
    }
}
