//! Draws frames to pictures in software, so a page can be looked at without
//! opening a window. Only the ignored picture tests use it.

use egui::{Color32, ImageData, TextureId, TexturesDelta, epaint::Primitive};
use std::collections::HashMap;

struct Texture {
    size: [usize; 2],
    pixels: Vec<Color32>,
}

impl Texture {
    /// The texel mix at `u`, `v`, as the GPU's linear filter gives it.
    fn at(&self, u: f32, v: f32) -> [f32; 4] {
        let [w, h] = self.size;
        let x = (u * w as f32 - 0.5).clamp(0.0, (w - 1) as f32);
        let y = (v * h as f32 - 0.5).clamp(0.0, (h - 1) as f32);
        let (x0, y0) = (x as usize, y as usize);
        let (x1, y1) = ((x0 + 1).min(w - 1), (y0 + 1).min(h - 1));
        let (fx, fy) = (x - x0 as f32, y - y0 as f32);
        let mut out = [0.0; 4];
        for (px, py, weight) in [
            (x0, y0, (1.0 - fx) * (1.0 - fy)),
            (x1, y0, fx * (1.0 - fy)),
            (x0, y1, (1.0 - fx) * fy),
            (x1, y1, fx * fy),
        ] {
            if weight > 0.0 {
                let texel = self.pixels[py * w + px].to_array();
                for channel in 0..4 {
                    out[channel] += weight * f32::from(texel[channel]);
                }
            }
        }
        out
    }
}

/// The textures a context has uploaded so far.
#[derive(Default)]
pub struct Canvas(HashMap<TextureId, Texture>);

impl Canvas {
    pub fn upload(&mut self, delta: &mut TexturesDelta) {
        for (id, patch) in delta.set.drain() {
            let patches = patch;
            for patch in patches {
                let ImageData::Color(image) = &patch.image;
                match patch.pos {
                    None => {
                        self.0.insert(
                            id,
                            Texture { size: image.resolution(), pixels: image.pixels().to_vec() },
                        );
                    }
                    Some([left, top]) => {
                        let texture = self.0.get_mut(&id).expect("a patch of a known texture");
                        let [w, h] = image.resolution();
                        for row in 0..h {
                            let at = (top + row) * texture.size[0] + left;
                            texture.pixels[at..at + w]
                                .copy_from_slice(&image.pixels()[row * w..(row + 1) * w]);
                        }
                    }
                }
            }
        }
        delta.clear();
    }

    /// Paints `shapes` over black, blended as egui's painters blend.
    pub fn draw(
        &self,
        ctx: &egui::Context,
        shapes: Vec<egui::epaint::ClippedShape>,
        scale: f32,
        [width, height]: [usize; 2],
    ) -> image::RgbImage {
        let mut out = vec![[0f32; 3]; width * height];
        for clipped in ctx.tessellate(shapes, scale) {
            let Primitive::Mesh(mesh) = &clipped.primitive else {
                continue;
            };
            let Some(texture) = self.0.get(&mesh.texture_id) else {
                continue;
            };
            let clip = clipped.clip_rect;
            let left = (clip.min.x * scale).round().max(0.0) as usize;
            let top = (clip.min.y * scale).round().max(0.0) as usize;
            let right = ((clip.max.x * scale).round().max(0.0) as usize).min(width);
            let bottom = ((clip.max.y * scale).round().max(0.0) as usize).min(height);
            for triangle in mesh.indices.chunks_exact(3) {
                let [a, b, c] = [0, 1, 2].map(|i| mesh.vertices[triangle[i] as usize]);
                // Whole 256ths of a pixel, as a GPU counts them, so that two
                // triangles agree exactly on the edge they share.
                let point = |v: egui::epaint::Vertex| {
                    let part = |at: f32| f64::from((at * scale * 256.0).round()) / 256.0;
                    (part(v.pos.x), part(v.pos.y))
                };
                let ((ax, ay), (bx, by), (cx, cy)) = (point(a), point(b), point(c));
                let area = (bx - ax) * (cy - ay) - (by - ay) * (cx - ax);
                if area == 0.0 {
                    continue;
                }
                let x0 = (ax.min(bx).min(cx).floor().max(0.0) as usize).max(left);
                let x1 = (ax.max(bx).max(cx).ceil().max(0.0) as usize).min(right);
                let y0 = (ay.min(by).min(cy).floor().max(0.0) as usize).max(top);
                let y1 = (ay.max(by).max(cy).ceil().max(0.0) as usize).min(bottom);
                let colours = [a, b, c].map(|v| v.color.to_array().map(f32::from));
                let plain = a.uv == b.uv && b.uv == c.uv;
                let flat = plain.then(|| texture.at(a.uv.x, a.uv.y));
                // An edge shared by two triangles belongs to one of them.
                let owns = |x0: f64, y0: f64, x1: f64, y1: f64| {
                    let (dx, dy) = if area > 0.0 { (x1 - x0, y1 - y0) } else { (x0 - x1, y0 - y1) };
                    dy < 0.0 || (dy == 0.0 && dx > 0.0)
                };
                let edges = [owns(bx, by, cx, cy), owns(cx, cy, ax, ay), owns(ax, ay, bx, by)];
                for y in y0..y1 {
                    let py = y as f64 + 0.5;
                    for x in x0..x1 {
                        let px = x as f64 + 0.5;
                        // Exact: every term is a small number of 65536ths.
                        let wa = ((bx - px) * (cy - py) - (by - py) * (cx - px)) / area;
                        let wb = ((cx - px) * (ay - py) - (cy - py) * (ax - px)) / area;
                        let wc = ((ax - px) * (by - py) - (ay - py) * (bx - px)) / area;
                        if wa < 0.0 || wb < 0.0 || wc < 0.0 {
                            continue;
                        }
                        if (wa == 0.0 && !edges[0])
                            || (wb == 0.0 && !edges[1])
                            || (wc == 0.0 && !edges[2])
                        {
                            continue;
                        }
                        let [wa, wb, wc] = [wa as f32, wb as f32, wc as f32];
                        let texel = flat.unwrap_or_else(|| {
                            texture.at(
                                wa * a.uv.x + wb * b.uv.x + wc * c.uv.x,
                                wa * a.uv.y + wb * b.uv.y + wc * c.uv.y,
                            )
                        });
                        let mix = |i: usize| {
                            (wa * colours[0][i] + wb * colours[1][i] + wc * colours[2][i]) * texel[i]
                                / 255.0
                        };
                        let under = 1.0 - mix(3) / 255.0;
                        let pixel = &mut out[y * width + x];
                        for (i, channel) in pixel.iter_mut().enumerate() {
                            *channel = (mix(i) + *channel * under).min(255.0);
                        }
                    }
                }
            }
        }
        image::RgbImage::from_fn(width as u32, height as u32, |x, y| {
            image::Rgb(out[y as usize * width + x as usize].map(|v| v.round() as u8))
        })
    }
}

/// A made-up album cover for `url`, the same every time: two colours, a
/// horizon and a disc.
pub fn cover(url: &str) -> image::RgbImage {
    let url = url.split('#').next().unwrap_or(url);
    // Every size of one cover shows the same picture.
    let seed = url.split("/seed/").nth(1).and_then(|rest| rest.split('/').next()).unwrap_or(url);
    let hash = seed.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |hash, byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3)
    });
    let hue = (hash % 360) as f32;
    let turn = 40.0 + (hash >> 16 & 0x7f) as f32;
    let sky = crate::art_theme::hsl(hue, 0.72, 0.52).to_array();
    let low = crate::art_theme::hsl(hue + turn, 0.65, 0.24).to_array();
    let disc = crate::art_theme::hsl(hue + 25.0, 0.9, 0.74).to_array();
    image::RgbImage::from_fn(160, 160, |x, y| {
        let (u, v) = (x as f32 / 160.0, y as f32 / 160.0);
        let ground = v > 0.66 + 0.05 * (u * 9.0 + hue).sin();
        let far = ((u - 0.62).powi(2) + (v - 0.38).powi(2)).sqrt();
        let colour = if ground {
            low.map(|c| (f32::from(c) * (1.3 - v)) as u8)
        } else if far < 0.17 {
            disc
        } else {
            std::array::from_fn(|i| {
                (f32::from(sky[i]) * (1.0 - v) + f32::from(low[i]) * v) as u8
            })
        };
        image::Rgb([colour[0], colour[1], colour[2]])
    })
}

/// Answers every cover address with [`cover`]'s picture, so no picture
/// comes from the network.
#[derive(Default)]
pub struct Covers(egui::mutex::Mutex<HashMap<String, egui::TextureHandle>>);

impl egui::load::TextureLoader for Covers {
    fn id(&self) -> &str {
        concat!(module_path!(), "::Covers")
    }

    fn load(
        &self,
        ctx: &egui::Context,
        uri: &str,
        options: egui::TextureOptions,
        _size: egui::SizeHint,
    ) -> egui::load::TextureLoadResult {
        if !uri.starts_with("https://") {
            return Err(egui::load::LoadError::NotSupported);
        }
        let known = self.0.lock().get(uri).cloned();
        let texture = known.unwrap_or_else(|| {
            let cover = cover(uri);
            let image = egui::ColorImage::from_rgb([160, 160], cover.as_raw());
            let texture = ctx.load_texture(uri, image, options);
            self.0.lock().insert(uri.to_owned(), texture.clone());
            texture
        });
        Ok(egui::load::TexturePoll::Ready {
            texture: egui::load::SizedTexture::from_handle(&texture),
        })
    }

    fn forget(&self, _uri: &str) {}

    fn forget_all(&self) {}

    fn byte_size(&self) -> usize {
        0
    }
}
