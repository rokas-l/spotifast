//! The Appearance part of Settings (custom build): theme cards, colour, the
//! player bar's visualizer and the layout.

use egui::{Color32, CornerRadius, Frame, Margin, Rect, Stroke, Vec2, pos2, vec2};

use super::settings::{
    CARD_GAP, RowText, card_layout, filtered_row, filtered_row_sized, frame_rate_dial,
    picture_card, section, section_matches, setting_slider,
};
use super::widgets;
use crate::accent::{AccentColour, SWATCHES, colour_name};
use crate::app::App;
use crate::backdrop::{Backdrop, GradientFrom};
use crate::i18n::{gettext, pgettext};
use crate::model::Action;
use crate::settings::{LanguageChoice, PlayerBarVis, ThemeChoice};
use crate::theme::{self, Icon, Palette};

/// The guide to writing a palette file for the themes folder.
const THEMES_GUIDE_URL: &str = "https://github.com/rokas-l/spotifast/blob/main/docs/_reference/settings-and-files.md#custom-themes";

/// What drawing the tab came to.
#[derive(Default)]
pub(super) struct Shown {
    /// A group matched the search.
    pub any: bool,
    /// A setting changed and wants saving.
    pub changed: bool,
}

/// One titled group of rows. The search finds a whole group by its title or
/// by "Appearance".
struct Group<'a> {
    title: &'a str,
    key: String,
    rows: Vec<RowText<'static>>,
    needle: &'a str,
    palette: Palette,
}

impl<'a> Group<'a> {
    fn new(app: &App, needle: &'a str, title: &'a str, rows: Vec<RowText<'static>>) -> Self {
        let appearance = gettext(app.locale, "Appearance");
        Self {
            title,
            key: format!("{appearance} {title}"),
            rows,
            needle,
            palette: app.palette,
        }
    }

    fn matches(&self, row: usize) -> bool {
        section_matches(self.needle, &self.key, &self.rows[row..=row])
    }

    fn show(&self, ui: &mut egui::Ui, shown: &mut Shown, add: impl FnOnce(&mut egui::Ui, &mut Shown)) {
        if section_matches(self.needle, &self.key, &self.rows) {
            shown.any = true;
            section(ui, &self.palette, self.title, |ui| add(ui, shown));
        }
    }

    fn row(&self, ui: &mut egui::Ui, row: usize, control: impl FnOnce(&mut egui::Ui)) {
        filtered_row(ui, &self.palette, self.needle, &self.key, &self.rows[row], control);
    }

    fn note(&self, ui: &mut egui::Ui, row: usize) {
        widgets::setting_note(ui, &self.palette, &self.rows[row].title, &self.rows[row].description);
    }

    /// A row's description alone, for a group whose title already names it.
    fn lead(&self, ui: &mut egui::Ui, row: usize) {
        theme::text(
            ui,
            self.rows[row].description.as_ref(),
            theme::regular(12.5),
            self.palette.secondary,
        );
        ui.add_space(12.0);
    }

    /// A row with a switch; returns whether it was flipped.
    fn switch(&self, ui: &mut egui::Ui, row: usize, on: &mut bool) -> bool {
        let mut flipped = false;
        self.row(ui, row, |ui| {
            flipped = widgets::switch(ui, &self.palette, &self.rows[row].title, on).changed();
        });
        flipped
    }
}

/// Draws the groups that match `needle`, all of them when it is empty.
pub(super) fn show(app: &mut App, ui: &mut egui::Ui, needle: &str) -> Shown {
    let mut shown = Shown::default();
    theme_group(app, ui, needle, &mut shown);
    colour_group(app, ui, needle, &mut shown);
    visualizer_group(app, ui, needle, &mut shown);
    layout_group(app, ui, needle, &mut shown);
    shown
}

/// Whether the Dynamic theme is colouring the app, not paused by a
/// background.
fn dynamic_shown(app: &App) -> bool {
    app.settings.art_theme && !app.background_on()
}

fn theme_group(app: &mut App, ui: &mut egui::Ui, needle: &str, shown: &mut Shown) {
    let locale = app.locale;
    let palette = app.palette;
    // Follow system's own light and dark palettes. Omarchy's palette already
    // follows the desktop, so they are offered only without it.
    let show_pair = !app.background_on()
        && !app.settings.art_theme
        && app.settings.custom_theme.is_none()
        && app.settings.theme == ThemeChoice::System
        && !app.custom_themes.follows_omarchy();
    let pair_row = |base: fastframe_theme::Base| {
        let (title, usage) = match base {
            fastframe_theme::Base::Light => (
                gettext(locale, "Light mode theme"),
                gettext(
                    locale,
                    "Used while your computer is in light mode. Only light themes are listed.",
                ),
            ),
            fastframe_theme::Base::Dark => (
                gettext(locale, "Dark mode theme"),
                gettext(
                    locale,
                    "Used while your computer is in dark mode. Only dark themes are listed.",
                ),
            ),
        };
        let detail = theme::pair_detail(&app.custom_themes, locale, &app.settings.theme_pair, base);
        let detail = if detail.is_empty() { usage } else { detail };
        RowText::new(title, detail.into_owned()).when(show_pair)
    };
    let detail = theme::catalog_detail(
        &app.custom_themes,
        locale,
        app.settings.custom_theme.as_deref(),
    );
    let detail = if !detail.is_empty() {
        detail
    } else if app.background_on() {
        "Paused while a background is on. Pick a theme to turn the background off.".into()
    } else if app.custom_themes.follows_omarchy() {
        gettext(locale, "Follow system uses your Omarchy colours.")
    } else {
        gettext(
            locale,
            "Follow system uses your desktop's light or dark appearance.",
        )
    };
    let title = gettext(locale, "Theme");
    let group = Group::new(
        app,
        needle,
        &title,
        vec![
            RowText::new(title.clone(), detail.into_owned()),
            pair_row(fastframe_theme::Base::Light),
            pair_row(fastframe_theme::Base::Dark),
            RowText::new(
                "Make your own theme",
                "Put a theme file in the themes folder and it gets a card here.",
            ),
        ],
    );
    let pairs = |app: &mut App, ui: &mut egui::Ui| {
        for (row, base) in [
            (1, fastframe_theme::Base::Light),
            (2, fastframe_theme::Base::Dark),
        ] {
            group.row(ui, row, |ui| {
                pair_picker(app, ui, base, &group.rows[row].title);
            });
        }
    };
    group.show(ui, shown, |ui, _| {
        if group.matches(0) {
            group.lead(ui, 0);
            theme_picker(app, ui, pairs);
        } else {
            pairs(app, ui);
        }
        if group.matches(3) {
            let guide = gettext(locale, "How to make a theme");
            let folder = gettext(locale, "Open themes folder");
            // Each button's icon and the gap after it take 21 points.
            let width = [&guide, &folder]
                .map(|label| theme::soft_button_width(ui, label) + 21.0)
                .iter()
                .sum::<f32>()
                + 6.0;
            filtered_row_sized(ui, &palette, needle, &group.key, &group.rows[3], width, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    // Laid right to left, so the last goes first.
                    if theme::soft_button(ui, &palette, Some(Icon::Globe), &guide, false).clicked() {
                        app.actions.push(Action::OpenUrl(THEMES_GUIDE_URL.into()));
                    }
                    if theme::soft_button(ui, &palette, Some(Icon::ExternalLink), &folder, false)
                        .clicked()
                    {
                        app.actions.push(Action::OpenThemesFolder);
                    }
                });
            });
        }
    });
}

fn colour_group(app: &mut App, ui: &mut egui::Ui, needle: &str, shown: &mut Shown) {
    let locale = app.locale;
    let dynamic = dynamic_shown(app);
    let gradient = dynamic && app.settings.backdrop == Backdrop::Gradient;
    let group = Group::new(
        app,
        needle,
        "Colour",
        vec![
            RowText::new(
                "Accent colour",
                if dynamic {
                    "Dynamic takes its accent from the song. Pick another theme to choose your own."
                } else {
                    "Buttons, switches and the playing song, over any theme."
                },
            ),
            RowText::new(
                gettext(locale, "Colour from album art"),
                gettext(
                    locale,
                    "Use the current cover's colour on pages and the player bar.",
                ),
            ),
            RowText::new(
                "Theme from album art",
                "The Dynamic theme: colours the whole app from the playing song's cover. Only the cover gradient works with it; other backgrounds turn off.",
            ),
            RowText::new(
                "Cover gradient",
                "Spreads the cover's colours over the whole window, brightest in the corners. Part of the Dynamic theme.",
            )
            .when(dynamic),
            RowText::new("Gradient from", "The brightest side of the cover gradient.").when(gradient),
            RowText::new(
                "Album art vibrance",
                "How colourful the album art theme is. 0% is grey, 100% the default, 200% as bold as it goes.",
            )
            .when(dynamic || app.settings.backdrop.from_cover()),
        ],
    );
    group.show(ui, shown, |ui, shown| {
        if group.matches(0) {
            group.note(ui, 0);
            shown.changed |= accent_picker(app, ui, !dynamic);
            ui.add_space(16.0);
        }
        shown.changed |= group.switch(ui, 1, &mut app.settings.accent_from_art);
        let mut on = dynamic;
        if group.switch(ui, 2, &mut on) {
            if on {
                app.actions.push(Action::SetDynamicTheme);
            } else {
                app.settings.art_theme = false;
                shown.changed = true;
            }
        }
        if !(3..=5).any(|row| group.matches(row)) {
            return;
        }
        // What belongs to the switch above hangs from it.
        let line = Stroke::new(2.0, group.palette.outline);
        let hung = Frame::new()
            .inner_margin(Margin { left: 18, right: 0, top: 2, bottom: 0 })
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                let mut on = app.settings.backdrop == Backdrop::Gradient;
                if group.switch(ui, 3, &mut on) {
                    app.settings.backdrop = if on { Backdrop::Gradient } else { Backdrop::Plain };
                    shown.changed = true;
                }
                if group.matches(4) {
                    group.note(ui, 4);
                    if let Some(from) = gradient_picker(app, ui) {
                        app.settings.gradient_from = from;
                        shown.changed = true;
                    }
                    ui.add_space(8.0);
                }
                group.row(ui, 5, |ui| {
                    let mut percent = (app.settings.art_vibrance * 100.0).round() as u32;
                    if setting_slider(
                        ui,
                        &group.palette,
                        &mut percent,
                        0..=200,
                        |slider| slider.step_by(5.0),
                        |value| value.speed(1.0).suffix("%"),
                    )
                    .changed()
                    {
                        app.settings.art_vibrance = percent as f32 / 100.0;
                        shown.changed = true;
                    }
                });
            })
            .response
            .rect;
        ui.painter().vline(
            hung.left() + 1.0,
            hung.top() + 2.0..=hung.bottom() - 10.0,
            line,
        );
        ui.add_space(2.0);
    });
}

fn visualizer_group(app: &mut App, ui: &mut egui::Ui, needle: &str, shown: &mut Shown) {
    let locale = app.locale;
    let available = app.visualizers_available();
    let title = gettext(locale, "Player bar visualizer");
    let group = Group::new(
        app,
        needle,
        &title,
        vec![
            RowText::new(
                title.clone(),
                gettext(
                    locale,
                    "Show the song moving behind the player bar's controls while it plays here.",
                ),
            )
            .when(available),
            RowText::new(
                gettext(locale, "Click player bar to change visualizer"),
                gettext(locale, "Allow clicks on empty player bar space to cycle the visualizer."),
            )
            .when(available),
            RowText::new(
                gettext(locale, "Frame rate"),
                gettext(
                    locale,
                    "How often the player bar and mini player visualizers draw. Lower rates use fewer resources. MilkDrop has its own.",
                ),
            )
            .when(available),
        ],
    );
    group.show(ui, shown, |ui, shown| {
        if group.matches(0) {
            group.lead(ui, 0);
            if let Some(mode) = visualizer_picker(app, ui) {
                app.settings.player_bar_vis = mode;
                shown.changed = true;
            }
            ui.add_space(8.0);
        }
        shown.changed |= group.switch(ui, 1, &mut app.settings.player_bar_vis_click);
        group.row(ui, 2, |ui| {
            if let Some(rate) = frame_rate_dial(
                ui,
                &group.palette,
                locale,
                app.visualiser_screen_hz(),
                app.settings.visualizer_fps,
            ) {
                app.settings.visualizer_fps = rate;
                shown.changed = true;
            }
        });
    });
}

fn layout_group(app: &mut App, ui: &mut egui::Ui, needle: &str, shown: &mut Shown) {
    let locale = app.locale;
    let show_titlebar = cfg!(target_os = "linux") || app.windows_controls_visible();
    let group = Group::new(
        app,
        needle,
        "Layout",
        vec![
            RowText::new(
                gettext(locale, "Compact library sidebar"),
                gettext(locale, "Show names without covers in the sidebar."),
            ),
            RowText::new(
                gettext(locale, "Compact track list"),
                gettext(locale, "Show each track on one line without a cover."),
            ),
            RowText::new(
                gettext(locale, "Interface zoom"),
                super::keys::platform_shortcut(
                    &gettext(
                        locale,
                        "Ctrl+Plus and Ctrl+Minus work anywhere; Ctrl+0 resets.",
                    ),
                    &gettext(
                        locale,
                        "Cmd+Plus and Cmd+Minus work anywhere; Cmd+0 resets.",
                    ),
                )
                .to_owned(),
            ),
            RowText::new(
                gettext(locale, "Middle-click autoscroll"),
                gettext(
                    locale,
                    "Middle-click a list, then move the pointer to scroll it. Off by default, because a middle click usually pastes on Linux.",
                ),
            )
            .when(cfg!(target_os = "linux")),
            RowText::new(
                gettext(locale, "Custom title bar"),
                gettext(
                    locale,
                    "Draw Spotifast's own title bar and window buttons instead of the desktop's.",
                ),
            )
            .when(show_titlebar),
            RowText::new(
                gettext(locale, "Language"),
                gettext(
                    locale,
                    "System follows your computer's language. Untranslated text stays in English.",
                ),
            ),
        ],
    );
    group.show(ui, shown, |ui, shown| {
        shown.changed |= group.switch(ui, 0, &mut app.settings.sidebar_compact);
        shown.changed |= group.switch(ui, 1, &mut app.settings.tracklist_compact);
        group.row(ui, 2, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                let mut zoom = app.settings.zoom;
                if theme::soft_button(ui, &group.palette, None, "+", false).clicked() {
                    zoom = (zoom + 0.1).min(2.5);
                }
                theme::text(
                    ui,
                    format!("{:.0}%", zoom * 100.0),
                    theme::medium(13.5),
                    group.palette.text,
                );
                if theme::soft_button(ui, &group.palette, None, "-", false).clicked() {
                    zoom = (zoom - 0.1).max(0.5);
                }
                if (zoom - app.settings.zoom).abs() > 0.001 {
                    app.settings.zoom = zoom;
                    ui.ctx().set_zoom_factor(zoom);
                    app.mark_settings_dirty();
                }
            });
        });
        shown.changed |= group.switch(ui, 3, &mut app.settings.middle_click_autoscroll);
        let mut custom = app.settings.custom_titlebar;
        if group.switch(ui, 4, &mut custom) {
            app.actions.push(Action::SetCustomTitlebar(custom));
        }
        group.row(ui, 5, |ui| language_picker(app, ui));
    });
}

// --- the theme cards --------------------------------------------------------

/// What a theme's picture shows besides the theme's own colours.
#[derive(Clone, Copy, Default)]
struct Scene<'a> {
    /// The playing song's cover, for the Dynamic theme.
    cover: Option<&'a str>,
    /// The cover gradient's colours and side, when it is part of the theme.
    gradient: Option<(crate::backdrop::Colours, GradientFrom)>,
}

/// A card for each theme: the app in its colours over its name. `after`
/// draws what belongs to the built-in ones, under them.
fn theme_picker(app: &mut App, ui: &mut egui::Ui, after: impl FnOnce(&mut App, &mut egui::Ui)) {
    enum Look {
        /// Light on the left half, dark on the right.
        Both(Palette, Palette),
        One(Palette),
        Dynamic(Palette),
    }
    struct Card {
        name: String,
        kind: String,
        selected: bool,
        look: Look,
        action: Action,
    }
    let palette = app.palette;
    let background = app.background_on();
    let dynamic = dynamic_shown(app);
    // With a background on, no theme is in use.
    let own = !background && !dynamic;
    let built_in = own && app.settings.custom_theme.is_none();
    // Every picture but Dynamic's shows the accent the theme would get.
    let accent = app.settings.accent_colour;
    let mut cards: Vec<Card> = ThemeChoice::ALL
        .into_iter()
        .map(|choice| {
            let half = |base, plain: Palette| {
                let pair = &app.settings.theme_pair;
                accent.over(if pair.slot(base).is_some() { pair.palette(base) } else { plain })
            };
            let (look, kind) = match choice {
                ThemeChoice::Light => (Look::One(accent.over(Palette::light())), "Spotifast's own"),
                ThemeChoice::Dark => (Look::One(accent.over(Palette::dark())), "Spotifast's own"),
                ThemeChoice::System => (
                    Look::Both(
                        half(fastframe_theme::Base::Light, Palette::light()),
                        half(fastframe_theme::Base::Dark, Palette::dark()),
                    ),
                    "Light or dark, as your PC",
                ),
            };
            Card {
                name: choice.label(app.locale).into_owned(),
                kind: kind.to_owned(),
                selected: built_in && app.settings.theme == choice,
                look,
                action: Action::SetTheme(choice),
            }
        })
        .collect();
    cards.push(Card {
        name: "Dynamic".to_owned(),
        kind: "Follows the song's cover".to_owned(),
        selected: dynamic,
        look: Look::Dynamic(app.dynamic_palette()),
        action: Action::SetDynamicTheme,
    });
    let (mut dark, mut light) = (Vec::new(), Vec::new());
    for theme in app
        .custom_themes
        .picker_themes()
        .filter(|theme| !theme.filename.eq_ignore_ascii_case("dynamic.json"))
    {
        let shown = accent.over(theme.palette);
        let cards = if shown.dark { &mut dark } else { &mut light };
        cards.push(Card {
            name: fastframe_theme::display_name(&theme.filename).to_owned(),
            kind: format!("{} accent", colour_name(shown.accent)),
            selected: own
                && app.settings.custom_theme.as_deref() == Some(theme.filename.as_str()),
            look: Look::One(shown),
            action: Action::SetCustomTheme(theme.filename.clone()),
        });
    }
    let cover = app.now_playing().and_then(|now| now.art_small.or(now.art_url));
    let gradient = (app.settings.backdrop == Backdrop::Gradient).then(|| {
        let mut colours = super::backdrop_colours(app, ui.ctx());
        colours.window = app.dynamic_palette().window;
        colours.whole = true;
        (colours, app.settings.gradient_from)
    });
    let (columns, picture) = card_layout(ui);
    let groups = [("Built in", cards), ("Dark themes", dark), ("Light themes", light)];
    let mut after = Some(after);
    for (title, cards) in groups.into_iter().filter(|(_, cards)| !cards.is_empty()) {
        theme::text(ui, title, theme::semibold(13.0), palette.secondary);
        ui.add_space(6.0);
        let mut cards = cards.into_iter().peekable();
        while cards.peek().is_some() {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = CARD_GAP;
                for card in cards.by_ref().take(columns) {
                    let paint = |ui: &mut egui::Ui, rect: Rect| match &card.look {
                        Look::One(look) => theme_preview(ui, rect, look, Scene::default()),
                        Look::Dynamic(look) => {
                            theme_preview(ui, rect, look, Scene { cover: cover.as_deref(), gradient });
                        }
                        Look::Both(light, dark) => {
                            let (left, right) = rect.split_left_right_at_fraction(0.5);
                            for (half, look) in [(left, light), (right, dark)] {
                                // Not a scope: that would take room in the row.
                                let mut side = ui.new_child(egui::UiBuilder::new().max_rect(rect));
                                side.shrink_clip_rect(half);
                                theme_preview(&side, rect, look, Scene::default());
                            }
                        }
                    };
                    if picture_card(
                        ui,
                        &palette,
                        picture,
                        &card.name,
                        &card.kind,
                        card.selected,
                        paint,
                    ) {
                        app.actions.push(card.action);
                    }
                }
            });
            ui.add_space(6.0);
        }
        ui.add_space(6.0);
        if let Some(after) = after.take() {
            after(app, ui);
        }
    }
}

/// A small made-up cover in two colours: a sky, a sun and a dark ground.
fn little_cover(painter: &egui::Painter, rect: Rect, sky: Color32, ground: Color32) {
    let round = (rect.width() * 0.12).clamp(1.0, 4.0) as u8;
    painter.rect_filled(rect, CornerRadius::same(round), sky);
    painter.circle_filled(
        rect.min + rect.size() * vec2(0.64, 0.36),
        rect.width() * 0.17,
        sky.lerp_to_gamma(Color32::WHITE, 0.55),
    );
    let land = rect.with_min_y(rect.top() + rect.height() * 0.64);
    painter.rect_filled(
        land,
        CornerRadius { nw: 0, ne: 0, sw: round, se: round },
        ground,
    );
}

/// A triangle pointing right, or left when `size` is negative.
fn little_triangle(painter: &egui::Painter, centre: egui::Pos2, size: f32, colour: Color32) {
    painter.add(egui::Shape::convex_polygon(
        vec![
            centre + vec2(-size * 0.42, -size.abs() * 0.5),
            centre + vec2(size * 0.5, 0.0),
            centre + vec2(-size * 0.42, size.abs() * 0.5),
        ],
        colour,
        Stroke::NONE,
    ));
}

/// The app in miniature, in a theme's colours: the sidebar with its
/// playlists, a playlist's page under the header's tint, and the player bar.
fn theme_preview(ui: &egui::Ui, card: Rect, palette: &Palette, scene: Scene<'_>) {
    if !ui.is_rect_visible(card) {
        return;
    }
    let painter = ui.painter().with_clip_rect(card.intersect(ui.clip_rect()));
    // Laid out for a card 180 points wide, then snapped to whole pixels so
    // the small shapes stay sharp.
    let scale = card.width() / 180.0;
    let ppp = ui.ctx().pixels_per_point();
    let snap = |value: f32| (value * ppp).round() / ppp;
    let height = card.height() / scale;
    let at = |x: f32, y: f32| card.min + vec2(x, y) * scale;
    let area = |x: f32, y: f32, w: f32, h: f32| {
        let min = at(x, y);
        let min = pos2(snap(min.x), snap(min.y));
        Rect::from_min_size(
            min,
            vec2(snap(w * scale).max(1.0 / ppp), snap(h * scale).max(1.0 / ppp)),
        )
    };
    let words = |x: f32, y: f32, w: f32, h: f32, colour: Color32| {
        painter.rect_filled(area(x, y, w, h), CornerRadius::same(2), colour);
    };
    let over_art = scene.gradient.is_some();
    let panel = crate::backdrop::panel_fill(palette.panel, over_art);
    const SIDE: f32 = 47.0;
    const BAR: f32 = 19.0;
    let foot = height - BAR;

    painter.rect_filled(card, CornerRadius::ZERO, palette.window);
    if let Some((colours, from)) = scene.gradient {
        crate::backdrop::preview(ui, card, Backdrop::Gradient, from, colours);
    } else {
        // The header's tint, as pages show it, a little stronger than life so
        // it reads at this size.
        let tint = if palette.tint.a() > 0 {
            palette.tint
        } else {
            palette.accent.gamma_multiply(if palette.dark { 0.20 } else { 0.16 })
        };
        let header = Rect::from_min_max(at(SIDE, 0.0), at(180.0, 52.0));
        painter.add(widgets::vertical_gradient(header, tint, Color32::TRANSPARENT));
    }

    // The sidebar.
    painter.rect_filled(
        Rect::from_min_max(card.min, at(SIDE, foot)),
        CornerRadius::ZERO,
        panel,
    );
    for (x, colour) in [(8.5, palette.text), (17.0, palette.dim), (25.5, palette.dim)] {
        painter.circle_filled(at(x, 8.5), 1.9 * scale, colour);
    }
    let shades = [palette.accent, palette.danger, palette.secondary, palette.warning, palette.accent_hover];
    let widths = [(20.0, 12.0), (16.0, 14.0), (22.0, 9.0), (14.0, 12.0), (19.0, 11.0)];
    for (row, ((name, detail), shade)) in widths.into_iter().zip(shades).enumerate() {
        let y = 16.5 + 13.6 * row as f32;
        if y + 10.0 > foot {
            break;
        }
        if row == 1 {
            painter.rect_filled(
                area(3.5, y - 1.8, SIDE - 7.0, 12.6),
                CornerRadius::same(2),
                palette.surface_active,
            );
        }
        little_cover(
            &painter,
            area(6.0, y, 9.0, 9.0),
            shade.lerp_to_gamma(palette.panel, 0.25),
            shade.lerp_to_gamma(palette.panel, 0.70),
        );
        let colour = if row == 1 { palette.accent } else { palette.text };
        words(18.5, y + 1.2, name, 2.4, colour);
        words(18.5, y + 5.6, detail, 2.0, palette.dim);
    }

    // The page: search box and picture, the playlist's head, its songs.
    painter.rect_filled(
        area(SIDE + 8.0, 5.0, 56.0, 7.0),
        CornerRadius::same(4),
        crate::backdrop::panel_fill(palette.surface, over_art),
    );
    words(SIDE + 13.0, 7.5, 18.0, 2.0, palette.dim);
    painter.circle_filled(at(171.0, 8.5), 3.4 * scale, palette.surface_active);
    let art = area(SIDE + 8.0, 17.0, 28.0, 28.0);
    let paint_art = |rect: Rect, radius: f32| match scene.cover {
        Some(url) => {
            widgets::paint_cover(ui, palette, Some(url), rect, radius, Icon::Music, None);
        }
        None => little_cover(
            &painter,
            rect,
            palette.accent.lerp_to_gamma(palette.window, 0.18),
            palette.accent.lerp_to_gamma(palette.window, 0.72),
        ),
    };
    paint_art(art, 3.0);
    words(SIDE + 42.0, 18.5, 22.0, 2.0, palette.secondary);
    words(SIDE + 42.0, 24.0, 62.0, 6.0, palette.text);
    painter.circle_filled(at(SIDE + 46.5, 39.0), 5.4 * scale, palette.accent);
    little_triangle(&painter, at(SIDE + 46.9, 39.0), 5.0 * scale, palette.on_accent);
    words(SIDE + 57.0, 38.0, 26.0, 2.4, palette.secondary);
    let songs = [(30.0, 18.0), (38.0, 22.0), (25.0, 16.0)];
    for (row, (title, artist)) in songs.into_iter().enumerate() {
        let y = 50.5 + 11.4 * row as f32;
        if y + 9.0 > foot {
            break;
        }
        let playing = row == 1;
        if playing {
            painter.rect_filled(
                area(SIDE + 5.0, y - 1.0, 180.0 - SIDE - 10.0, 10.8),
                CornerRadius::same(2),
                crate::backdrop::panel_fill(palette.surface_hover, over_art),
            );
        }
        let shade = shades[(row + 2) % shades.len()];
        little_cover(
            &painter,
            area(SIDE + 8.0, y + 0.6, 7.6, 7.6),
            shade.lerp_to_gamma(palette.window, 0.25),
            shade.lerp_to_gamma(palette.window, 0.70),
        );
        let colour = if playing { palette.accent } else { palette.text };
        words(SIDE + 19.0, y + 1.3, title, 2.4, colour);
        words(SIDE + 19.0, y + 5.4, artist, 2.0, palette.dim);
        words(SIDE + 74.0, y + 3.2, 24.0, 2.0, palette.dim);
        words(180.0 - 18.0, y + 3.2, 8.0, 2.0, palette.dim);
    }

    // The player bar.
    let bar = Rect::from_min_max(at(0.0, foot), card.max);
    painter.rect_filled(bar, CornerRadius::ZERO, panel);
    painter.hline(card.x_range(), snap(bar.top()), Stroke::new(1.0 / ppp, palette.outline));
    paint_art(area(5.0, foot + 3.5, 12.0, 12.0), 1.5);
    words(20.0, foot + 6.0, 20.0, 2.4, palette.text);
    words(20.0, foot + 10.6, 13.0, 2.0, palette.dim);
    let middle = 95.0;
    painter.circle_filled(at(middle, foot + 7.0), 3.7 * scale, palette.text);
    little_triangle(&painter, at(middle + 0.3, foot + 7.0), 3.5 * scale, palette.window);
    little_triangle(&painter, at(middle - 9.5, foot + 7.0), -3.6 * scale, palette.secondary);
    little_triangle(&painter, at(middle + 9.5, foot + 7.0), 3.6 * scale, palette.secondary);
    words(middle - 33.0, foot + 13.6, 66.0, 1.8, palette.surface_active);
    words(middle - 33.0, foot + 13.6, 27.0, 1.8, palette.accent);
    painter.circle_filled(at(middle - 6.0, foot + 14.5), 1.7 * scale, palette.text);
    words(152.0, foot + 8.6, 21.0, 1.8, palette.surface_active);
    words(152.0, foot + 8.6, 13.0, 1.8, palette.secondary);
}

// --- colour -----------------------------------------------------------------

/// The theme's own accent, the ready-made colours, and one to mix. Returns
/// whether it changed.
fn accent_picker(app: &mut App, ui: &mut egui::Ui, enabled: bool) -> bool {
    let palette = app.palette;
    let current = app.settings.accent_colour;
    let mut picked = None;
    ui.add_enabled_ui(enabled, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
            let theme_own = theme::soft_button(
                ui,
                &palette,
                None,
                "From the theme",
                current == AccentColour::Theme,
            );
            theme_own.widget_info(|| {
                let mut info = egui::WidgetInfo::labeled(
                    egui::Role::RadioButton,
                    ui.is_enabled(),
                    "Accent from the theme",
                );
                info.selected = Some(current == AccentColour::Theme);
                info
            });
            if theme_own.clicked() {
                picked = Some(AccentColour::Theme);
            }
            ui.add_space(4.0);
            for (name, rgb) in SWATCHES {
                let choice = AccentColour::Own(rgb);
                let shown = choice.over(palette);
                if swatch(ui, &palette, name, current == choice, |painter, rect| {
                    painter.circle_filled(rect.center(), rect.width() / 2.0, shown.accent);
                    shown.on_accent
                })
                .clicked()
                {
                    picked = Some(choice);
                }
            }
            let mine = swatch(ui, &palette, "Your own colour", current.custom(), |painter, rect| {
                if current.custom() {
                    painter.circle_filled(rect.center(), rect.width() / 2.0, palette.accent);
                } else {
                    colour_wheel(painter, rect);
                }
                palette.on_accent
            });
            egui::Popup::from_toggle_button_response(&mine)
                .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
                .show(|ui| {
                    ui.spacing_mut().slider_width = 200.0;
                    let mut colour = match current {
                        AccentColour::Theme => palette.accent,
                        AccentColour::Own([r, g, b]) => Color32::from_rgb(r, g, b),
                    };
                    if egui::color_picker::color_picker_color32(
                        ui,
                        &mut colour,
                        egui::color_picker::Alpha::Opaque,
                    ) {
                        picked = Some(AccentColour::Own([colour.r(), colour.g(), colour.b()]));
                    }
                });
        });
    });
    let changed = picked.is_some_and(|picked| picked != current);
    if let Some(picked) = picked {
        app.settings.accent_colour = picked;
    }
    changed
}

/// One round colour to pick, ticked when it is the one in use. `paint` fills
/// it and answers with the colour of the tick.
fn swatch(
    ui: &mut egui::Ui,
    palette: &Palette,
    name: &str,
    selected: bool,
    paint: impl FnOnce(&egui::Painter, Rect) -> Color32,
) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(30.0), egui::Sense::click());
    response.widget_info(|| {
        let mut info = egui::WidgetInfo::labeled(egui::Role::RadioButton, ui.is_enabled(), name);
        info.selected = Some(selected);
        info
    });
    if ui.is_rect_visible(rect) {
        let dot = rect.shrink(4.0);
        let tick = paint(ui.painter(), dot);
        let ring = if selected {
            Some((2.0, palette.accent))
        } else if response.hovered() || response.has_focus() {
            Some((1.5, palette.text))
        } else {
            None
        };
        if let Some((width, colour)) = ring {
            ui.painter().circle_stroke(rect.center(), 14.0, Stroke::new(width, colour));
        }
        if selected {
            theme::paint_icon(ui, Icon::Check, dot, 14.0, tick);
        }
    }
    response.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(name)
}

/// Every hue round a circle, for the colour the reader mixes.
fn colour_wheel(painter: &egui::Painter, rect: Rect) {
    const STEPS: u32 = 48;
    let radius = rect.width() / 2.0;
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(rect.center(), Color32::from_gray(245));
    for step in 0..=STEPS {
        let turn = step as f32 / STEPS as f32;
        let colour = crate::art_theme::hsl(turn * 360.0, 0.85, 0.60);
        let out = Vec2::angled(turn * std::f32::consts::TAU);
        mesh.colored_vertex(rect.center() + out * (radius - 0.5), colour);
        mesh.colored_vertex(rect.center() + out * (radius + 0.5), Color32::TRANSPARENT);
        if step > 0 {
            let at = 1 + step * 2;
            mesh.add_triangle(0, at - 2, at);
            mesh.add_triangle(at - 2, at - 1, at);
            mesh.add_triangle(at - 1, at + 1, at);
        }
    }
    painter.add(egui::Shape::mesh(mesh));
}

/// A small picture for each side the cover gradient can come from.
fn gradient_picker(app: &mut App, ui: &mut egui::Ui) -> Option<GradientFrom> {
    let palette = app.palette;
    let colours = super::backdrop_colours(app, ui.ctx());
    // All six side by side where there is room.
    let columns = if ui.available_width() >= 500.0 { 6 } else { 3 };
    let gap = 10.0;
    let width = ((ui.available_width() - gap * (columns - 1) as f32) / columns as f32).floor();
    let picture = vec2(width.min(150.0), (width.min(150.0) * 0.58).round());
    let mut picked = None;
    for row in GradientFrom::ALL.chunks(columns) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for from in row.iter().copied() {
                let selected = app.settings.gradient_from == from;
                if picture_card(ui, &palette, picture, from.name(), "", selected, |ui, card| {
                    crate::backdrop::preview(ui, card, Backdrop::Gradient, from, colours);
                    point_out(ui, card, from, colours.main);
                }) {
                    picked = Some(from);
                }
            }
        });
        ui.add_space(-6.0);
    }
    picked
}

/// Lifts the side `from` names and shades the far one: a cover's gradient
/// can be too even for a small picture to show which side is brightest.
fn point_out(ui: &egui::Ui, card: Rect, from: GradientFrom, main: Color32) {
    let towards = match from {
        GradientFrom::TopLeft => vec2(-1.0, -1.0),
        GradientFrom::Top => vec2(0.0, -1.0),
        GradientFrom::TopRight => vec2(1.0, -1.0),
        GradientFrom::BottomLeft => vec2(-1.0, 1.0),
        GradientFrom::Bottom => vec2(0.0, 1.0),
        GradientFrom::BottomRight => vec2(1.0, 1.0),
    };
    let light = main.lerp_to_gamma(Color32::WHITE, 0.25);
    const STEPS: u32 = 8;
    let mut mesh = egui::Mesh::default();
    for y in 0..=STEPS {
        for x in 0..=STEPS {
            let at = vec2(x as f32, y as f32) / STEPS as f32;
            // 0 at the bright side, 1 at the far one.
            let far = ((at - (towards + Vec2::splat(1.0)) / 2.0) * towards.abs()).length()
                / towards.length();
            let colour = if far < 0.5 {
                light.gamma_multiply((0.5 - far) * 1.3)
            } else {
                Color32::from_black_alpha(((far - 0.5) * 170.0) as u8)
            };
            mesh.colored_vertex(card.min + at * card.size(), colour);
            if x > 0 && y > 0 {
                let here = y * (STEPS + 1) + x;
                let above = here - STEPS - 1;
                mesh.add_triangle(above - 1, above, here - 1);
                mesh.add_triangle(above, here, here - 1);
            }
        }
    }
    ui.painter().add(egui::Shape::mesh(mesh));
}

// --- the visualizer ---------------------------------------------------------

/// A picture of the player bar for each visualizer.
fn visualizer_picker(app: &App, ui: &mut egui::Ui) -> Option<PlayerBarVis> {
    let locale = app.locale;
    let palette = app.palette;
    let colours = super::player_bar::vis_colours(app.now_playing_palette(), palette.accent, palette.dark);
    let choices = [
        (PlayerBarVis::Off, gettext(locale, "Off"), "Just the player bar"),
        (PlayerBarVis::Spectrum, gettext(locale, "Spectrum"), "Bars from bass to treble"),
        (PlayerBarVis::Waveform, gettext(locale, "Waveform"), "The sound as a line"),
    ];
    let columns = if ui.available_width() >= 420.0 { 3 } else { 1 };
    let width = ((ui.available_width() - CARD_GAP * (columns - 1) as f32) / columns as f32).floor();
    let picture = vec2(width, 72.0);
    let mut picked = None;
    for row in choices.chunks(columns) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = CARD_GAP;
            for (mode, name, kind) in row {
                let selected = app.settings.player_bar_vis == *mode;
                if picture_card(ui, &palette, picture, name, kind, selected, |ui, card| {
                    player_bar_preview(ui, card, &palette, *mode, &colours);
                }) {
                    picked = Some(*mode);
                }
            }
        });
        ui.add_space(6.0);
    }
    picked
}

/// The player bar in miniature with a still of `mode` behind its controls,
/// drawn by the bar's own visualizer.
fn player_bar_preview(ui: &egui::Ui, card: Rect, palette: &Palette, mode: PlayerBarVis, colours: &[Color32]) {
    if !ui.is_rect_visible(card) {
        return;
    }
    let painter = ui.painter().with_clip_rect(card.intersect(ui.clip_rect()));
    painter.rect_filled(card, CornerRadius::ZERO, palette.panel);
    let strength = if palette.dark { 1.0 } else { super::player_bar::LIGHT_STRENGTH };
    match mode {
        PlayerBarVis::Off => {}
        PlayerBarVis::Spectrum => {
            // Loud bass falling off to the treble, uneven as music is.
            let bands = (card.width() / 7.0) as usize;
            let levels: Vec<f32> = (0..bands)
                .map(|band| {
                    let x = band as f32 / bands as f32;
                    let wave = (x * 19.0).sin() * 0.16 + (x * 43.0 + 1.0).sin() * 0.12;
                    (0.86 - 0.55 * x + wave).clamp(0.06, 1.0)
                })
                .collect();
            let peaks: Vec<f32> = levels.iter().map(|level| (level + 0.08).min(1.0)).collect();
            super::player_bar::spectrum(&painter, card, &levels, &peaks, colours, strength);
        }
        PlayerBarVis::Waveform => {
            let points = (card.width() / 2.5) as usize;
            let trace: Vec<f32> = (0..points)
                .map(|point| {
                    let x = point as f32 / points as f32;
                    let swell = 0.45 + 0.4 * (x * 7.0 + 0.6).sin().abs();
                    ((x * 41.0).sin() * 0.7 + (x * 97.0).sin() * 0.3) * swell
                })
                .collect();
            super::player_bar::waveform(&painter, card, &trace, colours, strength);
        }
    }
    let (left, middle) = (card.left() + 12.0, card.center());
    let cover = Rect::from_min_size(pos2(left, middle.y - 13.0), Vec2::splat(26.0));
    little_cover(
        &painter,
        cover,
        palette.accent.lerp_to_gamma(palette.window, 0.18),
        palette.accent.lerp_to_gamma(palette.window, 0.72),
    );
    let words = |x: f32, y: f32, width: f32, height: f32, colour| {
        painter.rect_filled(
            Rect::from_min_size(pos2(x, y), vec2(width, height)),
            CornerRadius::same(2),
            colour,
        );
    };
    let play = pos2(middle.x + 14.0, middle.y - 7.0);
    // The name stops short of the buttons on a narrow card.
    let name = (play.x - 34.0 - cover.right() - 7.0).clamp(6.0, 30.0);
    words(cover.right() + 7.0, middle.y - 6.0, name, 4.0, palette.text);
    words(cover.right() + 7.0, middle.y + 2.5, name * 0.67, 3.0, palette.secondary);
    painter.circle_filled(play, 9.0, palette.text);
    little_triangle(&painter, play + vec2(0.8, 0.0), 8.5, palette.window);
    little_triangle(&painter, play - vec2(21.0, 0.0), -8.0, palette.secondary);
    little_triangle(&painter, play + vec2(21.0, 0.0), 8.0, palette.secondary);
    let track = (card.right() - 14.0 - (play.x - 34.0)).min(96.0);
    words(play.x - 34.0, middle.y + 11.0, track, 3.0, palette.surface_active);
    words(play.x - 34.0, middle.y + 11.0, track * 0.4, 3.0, palette.accent);
    painter.circle_filled(pos2(play.x - 34.0 + track * 0.4, middle.y + 12.5), 3.5, palette.text);
}

// --- menus ------------------------------------------------------------------

/// Follow system's palette for light or dark mode: Spotifast's own, or a
/// palette file of that base.
fn pair_picker(app: &mut App, ui: &mut egui::Ui, base: fastframe_theme::Base, name: &str) {
    let locale = app.locale;
    let own = match base {
        fastframe_theme::Base::Light => ThemeChoice::Light,
        fastframe_theme::Base::Dark => ThemeChoice::Dark,
    }
    .label(locale);
    let current = app.settings.theme_pair.filename(base).map(str::to_owned);
    let selected = current.as_deref().map_or_else(
        || own.clone(),
        |filename| fastframe_theme::display_name(filename).to_owned().into(),
    );
    let salt = match base {
        fastframe_theme::Base::Light => "appearance_light_theme",
        fastframe_theme::Base::Dark => "appearance_dark_theme",
    };
    let response = egui::ComboBox::from_id_salt(salt)
        .selected_text(selected.as_ref())
        .width(200.0_f32.min(ui.available_width()))
        .show_ui(ui, |ui| {
            if ui
                .selectable_label(current.is_none(), own.as_ref())
                .clicked()
                && current.is_some()
            {
                app.actions.push(Action::SetPairTheme(base, None));
            }
            let mut themes = app.custom_themes.pair_themes(base)
                .filter(|theme| !theme.filename.eq_ignore_ascii_case("dynamic.json"))
                .peekable();
            if themes.peek().is_some() {
                ui.separator();
            }
            for theme in themes {
                let chosen = current.as_deref() == Some(theme.filename.as_str());
                if ui
                    .selectable_label(chosen, fastframe_theme::display_name(&theme.filename))
                    .clicked()
                    && !chosen
                {
                    app.actions
                        .push(Action::SetPairTheme(base, Some(theme.filename.clone())));
                }
            }
        });
    response.response.widget_info(|| {
        let mut info = egui::WidgetInfo::labeled(egui::Role::ComboBox, ui.is_enabled(), name);
        info.current_text_value = Some(selected.to_string());
        info
    });
}

/// The interface language: System first, then each language by its own name,
/// so a reader can find theirs whatever language the app is showing.
fn language_picker(app: &mut App, ui: &mut egui::Ui) {
    let locale = app.locale;
    let system = pgettext(locale, "language", "System");
    let current = app.settings.language;
    let selected = match current {
        LanguageChoice::System => system.clone(),
        LanguageChoice::Locale(chosen) => chosen.native_name().into(),
    };
    let response = egui::ComboBox::from_id_salt("interface_language")
        .selected_text(selected.as_ref())
        .width(200.0_f32.min(ui.available_width()))
        // As many languages as a menu holds before it scrolls, not five.
        .height(1000.0)
        .show_ui(ui, |ui| {
            let choices = std::iter::once((LanguageChoice::System, system.clone())).chain(
                crate::i18n::LOCALES
                    .iter()
                    .map(|&each| (LanguageChoice::Locale(each), each.native_name().into())),
            );
            for (choice, label) in choices {
                if ui
                    .selectable_label(current == choice, label.as_ref())
                    .clicked()
                    && current != choice
                {
                    app.actions.push(Action::SetLanguage(choice));
                }
            }
        });
    let name = gettext(locale, "Language");
    response.response.widget_info(|| {
        let mut info =
            egui::WidgetInfo::labeled(egui::Role::ComboBox, ui.is_enabled(), name.as_ref());
        info.current_text_value = Some(selected.to_string());
        info
    });
}

