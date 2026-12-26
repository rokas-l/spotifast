//! A quiet listening view. Keep the current page intact behind it.
use super::{Action, App, Icon, theme, widgets};
use egui::{Context, Id, Key, Rect, vec2};

pub(crate) fn active(ctx: &Context) -> bool {
    ctx.data(|d| {
        d.get_temp::<bool>(Id::unique("music-only"))
            .unwrap_or_default()
    })
}

pub(crate) fn toggle(ctx: &Context) {
    let next = !active(ctx);
    ctx.data_mut(|d| d.insert_temp(Id::unique("music-only"), next));
    ctx.request_repaint();
}

/// `overlay` says that something was open over the view when the frame began:
/// Esc closes that first.
pub(crate) fn show(app: &mut App, ui: &mut egui::Ui, overlay: bool) -> bool {
    let leave = active(ui.ctx()) && !overlay;
    if ui.input(|i| i.key_pressed(Key::F8) || (i.key_pressed(Key::Escape) && leave)) {
        toggle(ui.ctx());
    }
    if !active(ui.ctx()) {
        return false;
    }
    let p = app.palette;
    let area = ui.max_rect();
    ui.painter().rect_filled(area, 0., p.window);
    let side = (area.height() - 220.)
        .min(area.width() - 64.)
        .clamp(72., 420.);
    let center = area.center();
    let cover = Rect::from_center_size(center - vec2(0., 60.), vec2(side, side));
    let now = app.now_playing();
    let playing = now.as_ref().is_some_and(|n| n.playing);
    let url = now.as_ref().and_then(|n| app.small_art(n, side));
    widgets::playing_cover(ui, &p, app.backend.art(), "music-only", url, cover, 10.);
    let text_box = Rect::from_center_size(
        cover.center_bottom() + vec2(0., 46.),
        vec2((area.width() - 36.).min(580.), 62.),
    );
    ui.scope_builder(egui::UiBuilder::new().max_rect(text_box), |ui| {
        ui.vertical_centered(|ui| {
            let title = now
                .as_ref()
                .map_or("Choose a song in your library", |n| n.title.as_str());
            let artists = now
                .as_ref()
                .map(|n| {
                    n.artists
                        .iter()
                        .map(|a| a.name.as_str())
                        .collect::<Vec<_>>()
                        .join(", ")
                })
                .unwrap_or_default();
            ui.add(
                egui::Label::new(egui::RichText::new(title).size(22.).strong().color(p.text))
                    .truncate(),
            );
            ui.add(
                egui::Label::new(egui::RichText::new(artists).size(15.).color(p.secondary))
                    .truncate(),
            );
        });
    });
    for (x, icon, label, action) in [
        (-60., Icon::SkipBackFilled, "Previous", Action::Previous),
        (
            0.,
            if playing {
                Icon::PauseFilled
            } else {
                Icon::PlayFilled
            },
            if playing { "Pause" } else { "Play" },
            Action::TogglePlay,
        ),
        (60., Icon::SkipForwardFilled, "Next", Action::Next),
    ] {
        let cell = Rect::from_center_size(cover.center_bottom() + vec2(x, 102.), vec2(46., 44.));
        let id = ui.scope_id().with(label);
        if theme::icon_button_in_cell(
            ui,
            id,
            cell,
            icon,
            if x == 0. { 28. } else { 19. },
            p.text,
            p.accent,
            false,
            label,
        )
        .clicked()
        {
            app.actions.push(action);
        }
    }
    if ui
        .put(
            Rect::from_min_size(area.left_top() + vec2(10., 10.), vec2(76., 26.)),
            egui::Button::new("‹  Back").frame(false),
        )
        .on_hover_text("Return · F8 or Esc")
        .clicked()
    {
        toggle(ui.ctx());
    }
    true
}
