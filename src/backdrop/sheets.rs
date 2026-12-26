//! Contact sheets of the backgrounds, drawn in software so that nobody has to
//! open a window to look at them:
//!
//! ```text
//! SPOTIFAST_BACKDROP_SHEETS=folder cargo test --lib ... -- --ignored backdrop::sheets
//! ```
//!
//! Every scene gets a sheet of moments with the change between them made ten
//! times stronger, one frame in the size of a window, and a strip that
//! follows one row and one column of the picture through time.
//! `SPOTIFAST_BACKDROP_ONLY` names the scenes, with commas between.

use super::*;
use egui::ColorImage;

/// The sheets' frames, in the shape of a window.
const SMALL: Vec2 = vec2(960.0, 576.0);
const WINDOW: Vec2 = vec2(1440.0, 864.0);

/// What the graphics card would show of a mesh: triangles blended in order,
/// textured or plain, over what is there. Only `clip` of it is worked out.
struct Screen {
    /// Left, top, right and bottom, in pixels.
    clip: [usize; 4],
    pixels: Vec<[f32; 3]>,
}

impl Screen {
    fn new(clip: [usize; 4]) -> Self {
        Self { clip, pixels: vec![[0.0; 3]; (clip[2] - clip[0]) * (clip[3] - clip[1])] }
    }

    fn mesh(&mut self, mesh: &Mesh, picture: Option<(&ColorImage, bool)>) {
        let [left, top, right, bottom] = self.clip;
        for corners in mesh.indices.chunks_exact(3) {
            // To the 256th of a pixel, as a graphics card does.
            let [a, b, c] = [0, 1, 2].map(|k| {
                let mut corner = mesh.vertices[corners[k] as usize];
                corner.pos = ((corner.pos * 256.0).round() / 256.0).to_vec2().to_pos2();
                corner
            });
            let cross = |a: Vec2, b: Vec2| f64::from(a.x) * f64::from(b.y) - f64::from(a.y) * f64::from(b.x);
            let area = cross(b.pos - a.pos, c.pos - a.pos);
            if area == 0.0 {
                continue;
            }
            let low = a.pos.min(b.pos).min(c.pos);
            let high = a.pos.max(b.pos).max(c.pos);
            let span = |low: f32, high: f32, from: usize, to: usize| {
                let from = ((low - 0.5).ceil().max(0.0) as usize).max(from);
                (from, ((high + 0.5).floor().max(0.0) as usize).min(to).max(from))
            };
            let (x0, x1) = span(low.x, high.x, left, right);
            let (y0, y1) = span(low.y, high.y, top, bottom);
            // Edges shared by two triangles belong to one of them only.
            let edge = |p: Pos2, q: Pos2, at: Pos2| {
                let value = cross(q - p, at - p) * area.signum();
                let along = (q - p) * area.signum() as f32;
                let owned = along.y < 0.0 || (along.y == 0.0 && along.x > 0.0);
                (value > 0.0 || (value == 0.0 && owned)).then_some((value / area.abs()) as f32)
            };
            for y in y0..y1 {
                for x in x0..x1 {
                    let at = pos2(x as f32 + 0.5, y as f32 + 0.5);
                    let (Some(wa), Some(wb), Some(wc)) =
                        (edge(b.pos, c.pos, at), edge(c.pos, a.pos, at), edge(a.pos, b.pos, at))
                    else {
                        continue;
                    };
                    let mut ink = [0, 1, 2, 3].map(|k| {
                        f32::from(a.color[k]) * wa + f32::from(b.color[k]) * wb + f32::from(c.color[k]) * wc
                    });
                    if let Some((picture, tiled)) = picture {
                        let uv = a.uv.to_vec2() * wa + b.uv.to_vec2() * wb + c.uv.to_vec2() * wc;
                        let texel = sample(picture, uv, tiled);
                        for k in 0..4 {
                            ink[k] *= texel[k] / 255.0;
                        }
                    }
                    let under = &mut self.pixels[(y - top) * (right - left) + x - left];
                    for k in 0..3 {
                        // The screen holds whole numbers.
                        under[k] = (ink[k] + under[k] * (1.0 - ink[3] / 255.0)).round().clamp(0.0, 255.0);
                    }
                }
            }
        }
    }

    fn at(&self, x: usize, y: usize) -> [f32; 3] {
        let [left, top, right, _] = self.clip;
        self.pixels[(y - top) * (right - left) + x - left]
    }
}

fn sample(picture: &ColorImage, uv: Vec2, tiled: bool) -> [f32; 4] {
    let [w, h] = picture.resolution();
    let (x, y) = (uv.x * w as f32 - 0.5, uv.y * h as f32 - 0.5);
    let (fx, fy) = (x - x.floor(), y - y.floor());
    let place = |at: i64, size: usize| {
        if tiled { at.rem_euclid(size as i64) as usize } else { at.clamp(0, size as i64 - 1) as usize }
    };
    let texel = |dx: i64, dy: i64| picture.pixels()[place(y.floor() as i64 + dy, h) * w + place(x.floor() as i64 + dx, w)];
    let (a, b, c, d) = (texel(0, 0), texel(1, 0), texel(0, 1), texel(1, 1));
    [0, 1, 2, 3].map(|k| {
        let top = f32::from(a[k]) * (1.0 - fx) + f32::from(b[k]) * fx;
        let low = f32::from(c[k]) * (1.0 - fx) + f32::from(d[k]) * fx;
        top * (1.0 - fy) + low * fy
    })
}

fn save(size: [usize; 2], path: &std::path::Path, pixel: impl Fn(usize, usize) -> [f32; 3]) {
    let picture = image::RgbImage::from_fn(size[0] as u32, size[1] as u32, |x, y| {
        image::Rgb(pixel(x as usize, y as usize).map(|v| v.round().clamp(0.0, 255.0) as u8))
    });
    picture.save(path).unwrap();
}

/// A scene with its picture read, to be drawn at any moment.
struct Stage {
    ctx: egui::Context,
    backdrop: Backdrop,
    look: Look,
    colours: Colours,
    read: Option<plates::Read>,
    grain: ColorImage,
    /// Where the mouse is, as a share of the window.
    mouse: Option<Vec2>,
}

impl Stage {
    fn new(backdrop: Backdrop, colours: Colours, look: Look) -> Self {
        Self {
            ctx: egui::Context::default(),
            backdrop,
            look,
            colours,
            read: plates::plate(backdrop).and_then(|plate| plates::read(&found(backdrop, plate), 1600)),
            grain: grain_tile(),
            mouse: backdrop.interactive().then_some(vec2(0.65, 0.36)),
        }
    }

    fn meshes(&self, size: Vec2, t: f32) -> [Mesh; 3] {
        let picture = Picture {
            backdrop: self.backdrop,
            colours: self.colours,
            look: self.look,
            rect: Rect::from_min_size(Pos2::ZERO, size),
            texture: self.read.as_ref().map(|_| egui::TextureId::User(1)),
            tick: 0,
        };
        let extra = self.read.as_ref().and_then(|read| read.extra.as_ref()).map(|_| egui::TextureId::User(2));
        let stars = self.read.as_ref().map_or(&[][..], |read| &read.stars);
        let cursor = self
            .mouse
            .map_or_else(Default::default, |at| drift::Cursor { at: (at * size).to_pos2(), near: 1.0 });
        draw(&self.ctx, picture, extra, stars, t, Vec2::ZERO, cursor)
    }

    fn shown(&self, size: Vec2, clip: Option<[usize; 4]>, t: f32) -> Screen {
        let mut screen = Screen::new(clip.unwrap_or([0, 0, size.x as usize, size.y as usize]));
        for mesh in self.meshes(size, t) {
            let read = self.read.as_ref();
            let texture = match mesh.texture_id {
                egui::TextureId::User(1) => read.map(|read| (&read.picture, false)),
                egui::TextureId::User(_) => {
                    let tiled = plates::plate(self.backdrop).is_some_and(|plate| plate.extra == plates::Extra::Fog);
                    read.and_then(|read| read.extra.as_ref()).map(|extra| (extra, tiled))
                }
                id if id != egui::TextureId::default() => Some((&self.grain, true)),
                _ => None,
            };
            screen.mesh(&mesh, texture);
        }
        screen
    }
}

fn song(main: u32, second: u32) -> Colours {
    Colours {
        window: rgb(0x121216),
        text: Color32::WHITE,
        accent: rgb(0x1ed760),
        main: rgb(main),
        second: rgb(second),
        edges: Some([rgb(main); 16]),
        whole: false,
    }
}

fn folder() -> Option<std::path::PathBuf> {
    let folder = std::path::PathBuf::from(std::env::var_os("SPOTIFAST_BACKDROP_SHEETS")?);
    std::fs::create_dir_all(&folder).unwrap();
    Some(folder)
}

/// The plate, or one that is still being painted: `SPOTIFAST_BACKDROP_PICTURES`
/// names a folder of pictures to use instead.
fn found(backdrop: Backdrop, plate: &plates::Plate) -> plates::Plate {
    let name = match backdrop {
        Backdrop::Sky => "sunset_sky".to_string(),
        Backdrop::Constellation => "starry_night".to_string(),
        _ => name_of(backdrop),
    };
    let other = std::env::var_os("SPOTIFAST_BACKDROP_PICTURES")
        .and_then(|folder| std::fs::read(std::path::Path::new(&folder).join(format!("{name}.jpg"))).ok());
    let mut plate = *plate;
    if let Some(file) = other {
        plate.file = Box::leak(file.into_boxed_slice());
    }
    plate
}

fn name_of(backdrop: Backdrop) -> String {
    serde_json::to_string(&backdrop).unwrap().trim_matches('"').to_string()
}

fn wanted(backdrop: Backdrop) -> bool {
    std::env::var("SPOTIFAST_BACKDROP_ONLY").map_or(true, |only| only.split(',').any(|only| name_of(backdrop) == only))
}

#[test]
#[ignore = "writes pictures to look at"]
fn contact_sheets() {
    let Some(folder) = folder() else { return };
    let tint = std::env::var("SPOTIFAST_BACKDROP_TINT").ok().and_then(|tint| tint.parse().ok()).unwrap_or(0);
    let look = Look { tint, ..Look::default() };
    for backdrop in Backdrop::ALL.into_iter().filter(|b| b.animated() && wanted(*b)) {
        let name = name_of(backdrop);
        let stage = Stage::new(backdrop, song(0x6a2b3b, 0x2b3b6a), look);
        let start = 300.0;
        let full = stage.shown(WINDOW, None, start + 2.0);
        let window = [WINDOW.x as usize, WINDOW.y as usize];
        save(window, &folder.join(format!("{name}_full.png")), |x, y| full.at(x, y));
        let frames: Vec<Screen> =
            [0.0, 1.0, 4.0, 12.0].map(|t| stage.shown(SMALL, None, start + t)).into();
        let (w, h) = (SMALL.x as usize, SMALL.y as usize);
        save([w * 2, h * 3], &folder.join(format!("{name}.png")), |x, y| {
            let (tile, x, y) = (x / w + y / h * 2, x % w, y % h);
            let shown = |i: usize| frames[i].at(x, y);
            match tile {
                0..=3 => shown(tile),
                _ => {
                    let (a, b) = (shown(0), shown(if tile == 4 { 1 } else { 3 }));
                    std::array::from_fn(|k| (a[k] - b[k]).abs() * 10.0)
                }
            }
        });
        // Twenty seconds of one row (left) and one column (right), time
        // running down.
        let row = match backdrop {
            Backdrop::Sakura | Backdrop::PalmBeach | Backdrop::Sky | Backdrop::MistyPines => 200,
            Backdrop::Aurora => 280,
            _ => 470,
        };
        let steps = 300;
        let through: Vec<[Screen; 2]> = (0..steps)
            .map(|i| start + i as f32 / 15.0)
            .map(|t| {
                [stage.shown(SMALL, Some([0, row, w, row + 1]), t), stage.shown(SMALL, Some([w / 5, 0, w / 5 + 1, h]), t)]
            })
            .collect();
        save([w + h, steps * 2], &folder.join(format!("{name}_time.png")), |x, y| {
            if x < w { through[y / 2][0].at(x, row) } else { through[y / 2][1].at(w / 5, x - w) }
        });
    }
}

/// What a step of each scene costs: time in this build, triangles, and how
/// many times over the window is painted.
#[test]
#[ignore = "prints timings"]
fn costs() {
    let size = vec2(1400.0, 850.0);
    for backdrop in Backdrop::ALL.into_iter().filter(|b| b.animated()) {
        for quality in [Quality::Medium, Quality::High] {
            let stage = Stage::new(backdrop, song(0x6a2b3b, 0x2b3b6a), Look { quality, ..Look::default() });
            let (mut triangles, mut best, mut painted) = (0, f64::MAX, 0.0_f32);
            for round in 0..5 {
                let from = std::time::Instant::now();
                for i in 0..60 {
                    let meshes = stage.meshes(size, 300.0 + (round * 60 + i) as f32 / 15.0);
                    triangles = triangles.max(meshes.iter().map(|mesh| mesh.indices.len()).sum::<usize>() / 3);
                }
                best = best.min(from.elapsed().as_secs_f64() * 1e6 / 60.0);
            }
            for mesh in stage.meshes(size, 300.0) {
                for corners in mesh.indices.chunks_exact(3) {
                    let [a, b, c] = [0, 1, 2].map(|k| mesh.vertices[corners[k] as usize].pos);
                    painted += ((b - a).x * (c - a).y - (b - a).y * (c - a).x).abs() / 2.0;
                }
            }
            println!("COST {backdrop:?} {quality:?} {best:.0}us {triangles} triangles {:.2} layers", painted / (size.x * size.y));
        }
    }
}

/// The cover gradient with the Dynamic theme, for covers of many colours.
#[test]
#[ignore = "writes pictures to look at"]
fn gradient_sheet() {
    let Some(folder) = folder() else { return };
    let covers = [
        [200, 30, 40, 90, 20, 60],
        [30, 60, 210, 20, 150, 200],
        [240, 210, 40, 200, 120, 20],
        [128, 126, 130, 90, 92, 96],
        [24, 14, 30, 12, 20, 26],
        [40, 170, 90, 230, 220, 210],
    ];
    let (w, h) = (SMALL.x as usize, SMALL.y as usize);
    let shown: Vec<Screen> = covers
        .into_iter()
        .map(|[r, g, b, r2, g2, b2]| {
            let stage = Stage::new(Backdrop::Gradient, covered_in([r, g, b], [r2, g2, b2]), Look::default());
            let screen = stage.shown(SMALL, None, 0.0);
            let words = channels(stage.colours.text);
            let worst = screen.pixels.iter().map(|at| contrast(*at, words)).fold(f32::MAX, f32::min);
            let light = |x: usize, y: usize| luminance(screen.at(x, y));
            println!(
                "GRADIENT {r},{g},{b}: contrast {worst:.2}, corners {:.3} {:.3} {:.3} {:.3}, middle {:.3}",
                light(4, 4),
                light(w - 5, 4),
                light(w - 5, h - 5),
                light(4, h - 5),
                light(w / 2, h / 2)
            );
            screen
        })
        .collect();
    save([w * 2, h * 3], &folder.join("whole_gradient.png"), |x, y| shown[x / w + y / h * 2].at(x % w, y % h));
}

/// The colours the app would hand over for a cover of two colours, with the
/// Dynamic theme on.
fn covered_in(first: [u8; 3], second: [u8; 3]) -> Colours {
    let cover = image::RgbImage::from_fn(64, 64, |x, _| image::Rgb(if x < 40 { first } else { second }));
    let art = crate::art_theme::extract(&image::DynamicImage::ImageRgb8(cover));
    let palette = crate::art_theme::palette(&crate::theme::Palette::dark(), &art, 1.0);
    let plain = if art.grey { palette.text } else { palette.accent };
    let (main, second) = crate::art_theme::wash(&art, true, 1.0).unwrap_or((
        crate::ui::blend(palette.window, plain, 0.36),
        crate::ui::blend(palette.window, plain, 0.25),
    ));
    Colours { window: palette.window, text: palette.text, accent: palette.accent, main, second, edges: None, whole: true }
}
