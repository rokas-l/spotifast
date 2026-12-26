//! Custom build: an accent colour of the reader's own, over any theme.

use crate::theme::Palette;
use egui::Color32;
use serde::{Deserialize, Serialize};

/// Where the accent comes from. Stored as `"theme"` or `"#rrggbb"`; anything
/// else reads as the theme's own, so no value makes a settings file
/// unreadable.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AccentColour {
    /// The theme's own accent.
    #[default]
    Theme,
    Own([u8; 3]),
}

/// The ready-made colours, by name.
pub const SWATCHES: [(&str, [u8; 3]); 10] = [
    ("Green", [0x1e, 0xd7, 0x60]),
    ("Teal", [0x2d, 0xd4, 0xbf]),
    ("Sky", [0x38, 0xbd, 0xf8]),
    ("Blue", [0x5b, 0x8d, 0xff]),
    ("Purple", [0xa7, 0x7b, 0xff]),
    ("Pink", [0xff, 0x6f, 0xb5]),
    ("Red", [0xff, 0x5c, 0x5c]),
    ("Orange", [0xff, 0x92, 0x3f]),
    ("Gold", [0xff, 0xc9, 0x4d]),
    ("Silver", [0xc9, 0xd1, 0xdc]),
];

/// The least contrast an accent keeps against the window: it colours names
/// and small marks, not only buttons.
const LEAST_CONTRAST: f32 = 3.0;

impl AccentColour {
    /// Whether the colour was mixed by hand rather than picked from
    /// [`SWATCHES`].
    pub fn custom(self) -> bool {
        matches!(self, Self::Own(rgb) if SWATCHES.iter().all(|(_, swatch)| *swatch != rgb))
    }

    /// `palette` with this accent, its hover shade, and text that reads on
    /// it. A colour too close to the window is moved toward the text's
    /// lightness until it stands out.
    pub fn over(self, mut palette: Palette) -> Palette {
        let Self::Own([r, g, b]) = self else {
            return palette;
        };
        let wanted = Color32::from_rgb(r, g, b);
        let end = if palette.dark { Color32::WHITE } else { Color32::BLACK };
        palette.accent = (0..=20)
            .map(|step| wanted.lerp_to_gamma(end, step as f32 / 20.0))
            .find(|colour| contrast(*colour, palette.window) >= LEAST_CONTRAST)
            .unwrap_or(end);
        palette.accent_hover = palette.accent.lerp_to_gamma(end, 0.16);
        palette.on_accent = crate::art_theme::text_on(palette.accent);
        palette
    }
}

/// How far apart two colours are in lightness, 1 to 21, as WCAG counts it.
pub fn contrast(a: Color32, b: Color32) -> f32 {
    let (a, b) = (crate::art_theme::luminance(a), crate::art_theme::luminance(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

/// A plain word for `colour`, for the line under a theme's name.
pub fn colour_name(colour: Color32) -> &'static str {
    // The hue as people name it, of the colour as written: egui's own is of
    // linear light, which turns gold into orange.
    let [r, g, b] = [colour.r(), colour.g(), colour.b()].map(f32::from);
    let high = r.max(g).max(b);
    let spread = high - r.min(g).min(b);
    if spread < high * 0.12 || spread < 1.0 {
        return "Neutral";
    }
    let sixth = if high == r {
        ((g - b) / spread).rem_euclid(6.0)
    } else if high == g {
        (b - r) / spread + 2.0
    } else {
        (r - g) / spread + 4.0
    };
    match (sixth * 60.0) as u32 {
        0..=11 => "Red",
        12..=33 => "Orange",
        34..=62 => "Gold",
        63..=155 => "Green",
        156..=185 => "Teal",
        186..=236 => "Blue",
        237..=289 => "Purple",
        290..=344 => "Pink",
        _ => "Red",
    }
}

impl Serialize for AccentColour {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            Self::Theme => serializer.serialize_str("theme"),
            Self::Own([r, g, b]) => serializer.collect_str(&format_args!("#{r:02x}{g:02x}{b:02x}")),
        }
    }
}

impl<'de> Deserialize<'de> for AccentColour {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let value = serde_json::Value::deserialize(deserializer)?;
        let digits = value
            .as_str()
            .and_then(|text| text.trim().strip_prefix('#'))
            .filter(|digits| digits.len() == 6 && digits.bytes().all(|b| b.is_ascii_hexdigit()));
        Ok(digits
            .and_then(|digits| u32::from_str_radix(digits, 16).ok())
            .map_or(Self::Theme, |rgb| {
                Self::Own([(rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8])
            }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::Settings;

    #[test]
    fn an_accent_is_saved_as_a_colour_and_a_damaged_one_reads_as_the_themes() {
        for accent in [AccentColour::Theme, AccentColour::Own([0x0a, 0xff, 0x03])] {
            let settings = Settings { accent_colour: accent, ..Settings::default() };
            let text = settings.encode().unwrap();
            assert_eq!(serde_json::from_str::<Settings>(&text).unwrap().accent_colour, accent);
        }
        let read = |value: serde_json::Value| {
            let settings: Settings =
                serde_json::from_value(serde_json::json!({"accent_colour": value, "volume": 37}))
                    .unwrap();
            assert_eq!(settings.volume, 37, "the rest of the file is kept");
            settings.accent_colour
        };
        use serde_json::json;
        for damaged in [json!("mauve"), json!("#12"), json!("#+12345"), json!(7), json!(null), json!(["#ffffff"])] {
            assert_eq!(read(damaged.clone()), AccentColour::Theme, "{damaged}");
        }
        assert_eq!(read(json!("#1ED760")), AccentColour::Own([0x1e, 0xd7, 0x60]));
        let older: Settings = serde_json::from_value(json!({"volume": 37})).unwrap();
        assert_eq!(older.accent_colour, AccentColour::Theme);
    }

    #[test]
    fn any_accent_stays_readable_on_its_window_and_under_its_text() {
        for base in [Palette::dark(), Palette::light()] {
            assert_eq!(AccentColour::Theme.over(base), base);
            let steps = [0, 51, 102, 153, 204, 255];
            for r in steps {
                for g in steps {
                    for b in steps {
                        let shown = AccentColour::Own([r, g, b]).over(base);
                        assert!(contrast(shown.accent, shown.window) >= 3.0, "{r} {g} {b}");
                        assert!(contrast(shown.accent, shown.on_accent) >= 4.3, "{r} {g} {b}");
                        let rest = Palette {
                            accent: base.accent,
                            accent_hover: base.accent_hover,
                            on_accent: base.on_accent,
                            ..shown
                        };
                        assert_eq!(rest, base, "only the accent changes");
                    }
                }
            }
        }
    }

    #[test]
    fn an_accent_is_named_as_people_see_it() {
        let name = |rgb: u32| {
            colour_name(Color32::from_rgb((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8))
        };
        for (rgb, wanted) in [
            (0xffc94d, "Gold"),
            (0xff7a3d, "Orange"),
            (0xff5c5c, "Red"),
            (0xa6e36b, "Green"),
            (0x2dd4bf, "Teal"),
            (0x85a5c5, "Blue"),
            (0xc4a7e7, "Purple"),
            (0xff4fd8, "Pink"),
            (0xe6e6e6, "Neutral"),
            (0x000000, "Neutral"),
        ] {
            assert_eq!(name(rgb), wanted, "{rgb:06x}");
        }
    }

    #[test]
    fn a_colour_mixed_by_hand_is_no_swatch() {
        assert!(!AccentColour::Theme.custom());
        assert!(SWATCHES.iter().all(|(_, rgb)| !AccentColour::Own(*rgb).custom()));
        assert!(AccentColour::Own([1, 2, 3]).custom());
    }
}
