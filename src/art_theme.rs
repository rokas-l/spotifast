//! A whole-app palette taken from the playing song's cover (custom build).
//!
//! The extractor favours a cover's own accent over its background: pixels
//! are weighed by chroma, skin tones count for less, and a cover whose only
//! colour is skin is reported as muted rather than boosted to orange. The
//! palette then pins that colour into readable lightness bands, so text
//! always sits on a dark (or light) enough surface.

use crate::theme::Palette;
use egui::Color32;

/// One colour picked from a cover, in HSL: hue in degrees, the rest 0..=1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ArtColour {
    pub hue: f32,
    pub sat: f32,
    pub light: f32,
}

/// What a cover gives the palette.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ArtTheme {
    /// The colour the interface is built from.
    pub main: ArtColour,
    /// A clearly different second colour, for the header's two-tone wash.
    pub second: Option<ArtColour>,
    /// No colour to speak of: a black-and-white cover.
    pub grey: bool,
    /// The only colour is skin, so the palette stays quiet.
    pub muted: bool,
    /// The colours along the cover's edges, clockwise from the top left:
    /// four along the top, the right, the bottom and the left.
    pub edges: [[u8; 3]; 16],
}

const SIDE: u32 = 64;
const BUCKETS: usize = 36;

/// Reads `image`'s theme colours. Costs a couple of milliseconds; call it
/// off the UI thread, beside the decode.
pub fn extract(image: &image::DynamicImage) -> ArtTheme {
    let small = image.thumbnail_exact(SIDE, SIDE).to_rgba8();
    let edges = edge_colours(&small);

    let mut w = [0f64; BUCKETS];
    let mut x = [0f64; BUCKETS];
    let mut y = [0f64; BUCKETS];
    let mut s = [0f64; BUCKETS];
    let mut l = [0f64; BUCKETS];
    let mut c = [0f64; BUCKETS];
    let mut pop = [0usize; BUCKETS];
    let mut skin_pop = [0usize; BUCKETS];
    let (mut total, mut colourful, mut vivid_warm) = (0usize, 0usize, 0usize);
    let mut grey_light = 0f64;

    for pixel in small.pixels() {
        let [r, g, b, a] = pixel.0;
        if a < 128 {
            continue;
        }
        let (rd, gr, bl) = (r as f64 / 255.0, g as f64 / 255.0, b as f64 / 255.0);
        let mx = rd.max(gr).max(bl);
        let mn = rd.min(gr).min(bl);
        let chroma = mx - mn;
        let lt = (mx + mn) / 2.0;
        total += 1;
        if chroma < 0.10 || !(0.05..=0.97).contains(&lt) {
            grey_light += lt;
            continue;
        }
        colourful += 1;

        let sat = (chroma / (1.0 - (2.0 * lt - 1.0).abs())).min(1.0);
        let mut h = if mx == rd {
            60.0 * (((gr - bl) / chroma) % 6.0)
        } else if mx == gr {
            60.0 * ((bl - rd) / chroma + 2.0)
        } else {
            60.0 * ((rd - gr) / chroma + 4.0)
        };
        if h < 0.0 {
            h += 360.0;
        }

        // Skin: a warm hue at moderate saturation. A glow, flame or painted
        // orange shares the hue but runs well above 0.68.
        let warm = (5.0..=45.0).contains(&h);
        let is_skin = warm && chroma < 0.55 && (0.15..=0.68).contains(&sat);
        if warm && !is_skin {
            vivid_warm += 1;
        }
        let skin = if is_skin { 0.30 } else { 1.0 };
        let wt = chroma.powf(0.7) * (1.0 - (lt - 0.5).abs() * 0.6) * skin;
        let k = (h / 10.0) as usize % BUCKETS;
        let rad = h.to_radians();
        w[k] += wt;
        x[k] += wt * rad.cos();
        y[k] += wt * rad.sin();
        s[k] += wt * sat;
        l[k] += wt * lt;
        c[k] += wt * chroma;
        pop[k] += 1;
        if is_skin {
            skin_pop[k] += 1;
        }
    }

    if total == 0 || (colourful as f64) < total as f64 * 0.04 {
        let greys = total - colourful;
        let light = if greys > 0 { grey_light / greys as f64 } else { 0.5 };
        return ArtTheme {
            main: ArtColour { hue: 0.0, sat: 0.0, light: light as f32 },
            second: None,
            grey: true,
            muted: false,
            edges,
        };
    }

    // Each bucket scored with half of each neighbour, so a hue split across a
    // bucket edge still counts as one region.
    let score = |k: usize, min_pop: usize| -> Option<f64> {
        let (p, n) = ((k + BUCKETS - 1) % BUCKETS, (k + 1) % BUCKETS);
        if pop[p] + pop[k] + pop[n] < min_pop {
            return None;
        }
        let region = w[k] + 0.5 * (w[p] + w[n]);
        let weight = w[p] + w[k] + w[n];
        if weight <= 0.0 {
            return None;
        }
        let mean_chroma = (c[p] + c[k] + c[n]) / weight;
        Some(region * (0.35 + mean_chroma))
    };
    let pick = |exclude: Option<f64>, min_pop: usize| -> Option<(usize, f64)> {
        let mut best: Option<(usize, f64)> = None;
        for k in 0..BUCKETS {
            if let Some(hue) = exclude {
                let centre = k as f64 * 10.0 + 5.0;
                let turn = (centre - hue).rem_euclid(360.0);
                if turn.min(360.0 - turn) < 60.0 {
                    continue;
                }
            }
            if let Some(value) = score(k, min_pop)
                && best.is_none_or(|(_, top)| value > top)
            {
                best = Some((k, value));
            }
        }
        best
    };
    let region = |best: usize| -> (ArtColour, usize, usize) {
        let (mut sw, mut sx, mut sy, mut ss, mut sl) = (0.0, 0.0, 0.0, 0.0, 0.0);
        let (mut rp, mut rs) = (0usize, 0usize);
        for k in [(best + BUCKETS - 1) % BUCKETS, best, (best + 1) % BUCKETS] {
            sw += w[k];
            sx += x[k];
            sy += y[k];
            ss += s[k];
            sl += l[k];
            rp += pop[k];
            rs += skin_pop[k];
        }
        let hue = sy.atan2(sx).to_degrees().rem_euclid(360.0);
        let colour = ArtColour {
            hue: hue as f32,
            sat: (ss / sw) as f32,
            light: (sl / sw) as f32,
        };
        (colour, rp, rs)
    };

    let min_pop = ((total as f64 * 0.02) as usize).max(1);
    let (best, best_score) = pick(None, min_pop)
        .or_else(|| pick(None, 0))
        .expect("a colourful cover has a scoring bucket");
    let (main, rp, rs) = region(best);
    // Muted only when the region is mostly skin and the cover has almost no
    // vivid warm colour: a flame or an orange car has soft skin-like glow but
    // also a solid vivid core (6-30% of the cover); a portrait has under 2%.
    let muted = rp > 0 && rs as f64 > rp as f64 * 0.6 && (vivid_warm as f64) < total as f64 * 0.04;
    let second = pick(Some(main.hue as f64), min_pop)
        .filter(|(_, value)| *value >= best_score * 0.30)
        .map(|(k, _)| region(k).0)
        .filter(|colour| colour.sat >= 0.20);

    ArtTheme {
        main,
        second,
        grey: false,
        muted,
        edges,
    }
}

/// The average colour of 16 strips around the edge of `small`, clockwise
/// from the top left corner, each a quarter of a side long and a tenth of
/// the cover deep.
fn edge_colours(small: &image::RgbaImage) -> [[u8; 3]; 16] {
    let (w, h) = small.dimensions();
    let depth_x = (w / 10).max(1);
    let depth_y = (h / 10).max(1);
    let mut edges = [[0u8; 3]; 16];
    for (j, edge) in edges.iter_mut().enumerate() {
        let (side, part) = (j / 4, (j % 4) as u32);
        let span = |length: u32, reversed: bool| {
            let part = if reversed { 3 - part } else { part };
            (length * part / 4, length * (part + 1) / 4)
        };
        let (xs, ys) = match side {
            0 => (span(w, false), (0, depth_y)),
            1 => ((w - depth_x, w), span(h, false)),
            2 => (span(w, true), (h - depth_y, h)),
            _ => ((0, depth_x), span(h, true)),
        };
        let mut sum = [0u64; 3];
        let mut count = 0u64;
        for y in ys.0..ys.1 {
            for x in xs.0..xs.1 {
                let pixel = small.get_pixel(x, y).0;
                for c in 0..3 {
                    sum[c] += u64::from(pixel[c]);
                }
                count += 1;
            }
        }
        if count > 0 {
            *edge = sum.map(|total| (total / count) as u8);
        }
    }
    edges
}

/// `hsl` as a colour. Hue in degrees, saturation and lightness 0..=1.
pub fn hsl(hue: f32, sat: f32, light: f32) -> Color32 {
    let rgb = hsl_rgb(hue, sat, light);
    Color32::from_rgb(rgb[0], rgb[1], rgb[2])
}

fn hsl_rgb(hue: f32, sat: f32, light: f32) -> [u8; 3] {
    let s = sat.clamp(0.0, 1.0);
    let l = light.clamp(0.0, 1.0);
    let h = hue.rem_euclid(360.0) / 360.0;
    let channel = |p: f32, q: f32, mut t: f32| {
        t = t.rem_euclid(1.0);
        if t < 1.0 / 6.0 {
            p + (q - p) * 6.0 * t
        } else if t < 0.5 {
            q
        } else if t < 2.0 / 3.0 {
            p + (q - p) * (2.0 / 3.0 - t) * 6.0
        } else {
            p
        }
    };
    let (r, g, b) = if s == 0.0 {
        (l, l, l)
    } else {
        let q = if l < 0.5 { l * (1.0 + s) } else { l + s - l * s };
        let p = 2.0 * l - q;
        (
            channel(p, q, h + 1.0 / 3.0),
            channel(p, q, h),
            channel(p, q, h - 1.0 / 3.0),
        )
    };
    [r, g, b].map(|v| (v * 255.0).round() as u8)
}

pub(crate) fn luminance(colour: Color32) -> f32 {
    let lin = |v: u8| {
        let v = v as f32 / 255.0;
        if v <= 0.03928 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * lin(colour.r()) + 0.7152 * lin(colour.g()) + 0.0722 * lin(colour.b())
}

/// Text on `accent`: near-black or white, whichever contrasts more; the two
/// tie at a relative luminance of about 0.19.
pub(crate) fn text_on(accent: Color32) -> Color32 {
    if luminance(accent) > 0.19 {
        Color32::from_rgb(0x10, 0x10, 0x14)
    } else {
        Color32::WHITE
    }
}

/// The saturation the interface uses for `colour` at `vibrance` (1.0 is the
/// default look, 0.0 grey, 2.0 as colourful as it goes).
fn tuned_sat(colour: &ArtColour, grey: bool, muted: bool, vibrance: f32) -> f32 {
    let s = if grey {
        0.0
    } else if muted {
        // Only skin tones to go on: a quiet warm neutral is the truthful answer.
        colour.sat.clamp(0.30, 0.48)
    } else {
        // Lift saturation towards full, more for dusty colours; the hue never moves.
        (colour.sat + (1.0 - colour.sat) * 0.58).clamp(0.65, 0.95)
    };
    if vibrance < 1.0 {
        s * vibrance.max(0.0)
    } else {
        s + (1.0 - s) * (vibrance.min(2.0) - 1.0)
    }
}

/// `base` recoloured from `art`. Danger and warning stay `base`'s, so they
/// keep reading as warnings whatever the cover.
pub fn palette(base: &Palette, art: &ArtTheme, vibrance: f32) -> Palette {
    let h = art.main.hue;
    let s = tuned_sat(&art.main, art.grey, art.muted, vibrance);
    // Backgrounds take proportionally more colour above 100%.
    let bs = s * vibrance.clamp(1.0, 2.0);
    let bg = |factor: f32, light: f32| hsl(h, (bs * factor).min(1.0), light);
    let mut p = *base;
    if base.dark {
        let al = art.main.light.clamp(0.52, 0.64);
        p.window = bg(0.68, 0.135);
        p.panel = bg(0.72, 0.095);
        p.surface = bg(0.58, 0.190);
        p.surface_hover = bg(0.61, 0.235);
        p.surface_active = bg(0.70, 0.285);
        p.outline = bg(0.49, 0.335);
        p.text = hsl(h, s * 0.14, 0.950);
        p.secondary = hsl(h, s * 0.22, 0.750);
        p.dim = hsl(h, s * 0.20, 0.550);
        p.accent = hsl(h, s, al);
        p.accent_hover = hsl(h, s, (al + 0.08).min(0.78));
        let tint = hsl_rgb(h, s, 0.50);
        p.tint = Color32::from_rgba_unmultiplied(tint[0], tint[1], tint[2], 0x70);
        p.overlay = p.window.lerp_to_gamma(p.text, 0.08);
    } else {
        let al = art.main.light.clamp(0.32, 0.45);
        p.window = bg(0.45, 0.965);
        p.panel = bg(0.55, 0.930);
        p.surface = bg(0.50, 0.910);
        p.surface_hover = bg(0.55, 0.870);
        p.surface_active = bg(0.65, 0.820);
        p.outline = bg(0.52, 0.750);
        p.text = hsl(h, s * 0.30, 0.120);
        p.secondary = hsl(h, s * 0.25, 0.340);
        p.dim = hsl(h, s * 0.20, 0.520);
        p.accent = hsl(h, s, al);
        p.accent_hover = hsl(h, s, (al - 0.08).max(0.22));
        let tint = hsl_rgb(h, s, 0.55);
        p.tint = Color32::from_rgba_unmultiplied(tint[0], tint[1], tint[2], 0x30);
        p.overlay = p.panel;
    }
    p.on_accent = text_on(p.accent);
    p
}

/// `from` blended towards `to` by `t` (0..=1), eased so the change starts and
/// settles gently. Light or dark follows `to`.
pub fn lerp(from: &Palette, to: &Palette, t: f32) -> Palette {
    let t = t.clamp(0.0, 1.0);
    let t = t * t * (3.0 - 2.0 * t);
    let mix = |a: Color32, b: Color32| a.lerp_to_gamma(b, t);
    Palette {
        dark: to.dark,
        window: mix(from.window, to.window),
        panel: mix(from.panel, to.panel),
        surface: mix(from.surface, to.surface),
        surface_hover: mix(from.surface_hover, to.surface_hover),
        surface_active: mix(from.surface_active, to.surface_active),
        outline: mix(from.outline, to.outline),
        text: mix(from.text, to.text),
        secondary: mix(from.secondary, to.secondary),
        dim: mix(from.dim, to.dim),
        accent: mix(from.accent, to.accent),
        accent_hover: mix(from.accent_hover, to.accent_hover),
        on_accent: mix(from.on_accent, to.on_accent),
        danger: mix(from.danger, to.danger),
        warning: mix(from.warning, to.warning),
        overlay: mix(from.overlay, to.overlay),
        shadow: mix(from.shadow, to.shadow),
        tint: mix(from.tint, to.tint),
    }
}

/// The header's two-tone wash for `art` at `vibrance`: the main colour on the
/// left fading to the second colour (or the main one again) on the right,
/// both at the palette's wash lightness. `None` for a colourless cover.
pub fn wash(art: &ArtTheme, dark: bool, vibrance: f32) -> Option<(Color32, Color32)> {
    if art.grey || vibrance <= 0.0 {
        return None;
    }
    let light = if dark { 0.30 } else { 0.72 };
    let s = tuned_sat(&art.main, false, art.muted, vibrance);
    let left = hsl(art.main.hue, s, light);
    let right = match art.second.filter(|_| !art.muted) {
        Some(second) => hsl(second.hue, tuned_sat(&second, false, false, vibrance), light),
        None => left,
    };
    Some((left, right))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn solid(rgb: [u8; 3]) -> image::DynamicImage {
        image::DynamicImage::ImageRgb8(image::RgbImage::from_pixel(64, 64, image::Rgb(rgb)))
    }

    #[test]
    fn edge_colours_go_clockwise_from_the_top_left() {
        // Red on the left half, blue on the right.
        let image = image::RgbaImage::from_fn(64, 64, |x, _| {
            if x < 32 { image::Rgba([255, 0, 0, 255]) } else { image::Rgba([0, 0, 255, 255]) }
        });
        let edges = edge_colours(&image);
        let (red, blue) = ([255, 0, 0], [0, 0, 255]);
        assert_eq!(edges[0..4], [red, red, blue, blue], "top, left to right");
        assert_eq!(edges[4..8], [blue; 4], "right side");
        assert_eq!(edges[8..12], [blue, blue, red, red], "bottom, right to left");
        assert_eq!(edges[12..16], [red; 4], "left side");
    }

    #[test]
    fn a_blue_cover_gives_a_blue_palette_with_readable_text() {
        let art = extract(&solid([30, 60, 200]));
        assert!(!art.grey && !art.muted);
        assert!((art.main.hue - 230.0).abs() < 6.0, "hue {}", art.main.hue);
        let p = palette(&Palette::dark(), &art, 1.0);
        assert!(p.accent.b() > p.accent.r() && p.accent.b() > p.accent.g());
        assert!(luminance(p.window) < 0.05 && luminance(p.text) > 0.8);
        assert_eq!(p.danger, Palette::dark().danger);
    }

    #[test]
    fn a_grey_cover_stays_grey_and_zero_vibrance_is_grey() {
        let art = extract(&solid([120, 120, 120]));
        assert!(art.grey);
        let p = palette(&Palette::dark(), &art, 1.0);
        assert_eq!(p.accent.r(), p.accent.g());
        let blue = extract(&solid([30, 60, 200]));
        let p = palette(&Palette::dark(), &blue, 0.0);
        assert_eq!(p.window.r(), p.window.b());
    }

    #[test]
    fn more_vibrance_means_more_colour() {
        let art = extract(&solid([180, 80, 120]));
        let chroma = |c: Color32| c.r().max(c.g()).max(c.b()) - c.r().min(c.g()).min(c.b());
        let at = |v| palette(&Palette::dark(), &art, v);
        assert!(chroma(at(0.5).window) < chroma(at(1.0).window));
        assert!(chroma(at(1.0).window) < chroma(at(1.5).window));
    }

    #[test]
    fn two_colour_covers_get_a_second_colour() {
        let mut img = image::RgbImage::from_pixel(64, 64, image::Rgb([200, 40, 40]));
        for (x, _, px) in img.enumerate_pixels_mut() {
            if x >= 32 {
                *px = image::Rgb([40, 60, 210]);
            }
        }
        let art = extract(&image::DynamicImage::ImageRgb8(img));
        let second = art.second.expect("a second colour");
        let turn = (art.main.hue - second.hue).rem_euclid(360.0);
        assert!(turn.min(360.0 - turn) > 90.0);
    }
}
