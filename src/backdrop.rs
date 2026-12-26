//! Custom build: what is drawn behind the whole window. A gradient from the
//! cover's colours, fanned out from a corner or an edge, or a live
//! background that moves; two of them follow the cursor. While one is on,
//! the panels above it are drawn see-through.
//!
//! Everything here is a handful of meshes per frame. The live backgrounds
//! ask for 30 frames a second while the window is focused, 15 when it is
//! not, and none while it is minimized or covered. Each step is one mesh,
//! kept and shown again while the rest of the window redraws.

mod plates;

use egui::{Color32, Mesh, Pos2, Rect, Shape, Vec2, pos2, vec2};
use serde::{Deserialize, Serialize};
use std::f32::consts::TAU;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Backdrop {
    #[default]
    Plain,
    Gradient,
    StarryNight,
    Sky,
    Aurora,
    CursorLight,
    Constellation,
    Sakura,
    PalmBeach,
    OceanSunset,
    AlbumCover,
    SakuraDusk,
    SnowyMountains,
    RainyCity,
    Fireflies,
    MistyPines,
    AboveClouds,
}

impl Backdrop {
    pub const ALL: [Self; 17] = [
        Self::Plain,
        Self::Gradient,
        Self::AlbumCover,
        Self::StarryNight,
        Self::Sky,
        Self::Aurora,
        Self::CursorLight,
        Self::Constellation,
        Self::Sakura,
        Self::SakuraDusk,
        Self::PalmBeach,
        Self::OceanSunset,
        Self::SnowyMountains,
        Self::MistyPines,
        Self::AboveClouds,
        Self::RainyCity,
        Self::Fireflies,
    ];
    pub fn name(self) -> &'static str {
        match self {
            Self::Plain => "Off, use theme",
            Self::Gradient => "Cover gradient",
            Self::StarryNight => "Starry night",
            Self::Sky => "Sunset sky",
            Self::Aurora => "Aurora",
            Self::CursorLight => "Cursor light",
            Self::Constellation => "Constellation",
            Self::Sakura => "Sakura",
            Self::SakuraDusk => "Sakura dusk",
            Self::PalmBeach => "Palm beach",
            Self::OceanSunset => "Ocean sunset",
            Self::AlbumCover => "Album cover",
            Self::SnowyMountains => "Snowy mountains",
            Self::RainyCity => "Rainy city",
            Self::Fireflies => "Fireflies",
            Self::MistyPines => "Misty pines",
            Self::AboveClouds => "Above the clouds",
        }
    }
    /// Whether its colours come from the playing cover.
    pub fn from_cover(self) -> bool {
        matches!(self, Self::Gradient | Self::AlbumCover | Self::CursorLight | Self::Constellation)
    }
    /// Whether it answers the mouse.
    pub fn interactive(self) -> bool {
        matches!(
            self,
            Self::CursorLight | Self::Constellation | Self::SnowyMountains | Self::Fireflies
        )
    }
    pub fn animated(self) -> bool {
        !matches!(self, Self::Plain | Self::Gradient | Self::AlbumCover)
    }
}

/// How much detail the live backgrounds draw: fewer stars, petals, fronds
/// and smoother glows cost less CPU and GPU.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Quality {
    Low,
    #[default]
    Medium,
    High,
}

impl Quality {
    pub const ALL: [Self; 3] = [Self::Low, Self::Medium, Self::High];
    pub fn name(self) -> &'static str {
        match self {
            Self::Low => "Low",
            Self::Medium => "Medium",
            Self::High => "High",
        }
    }
    fn factor(self) -> f32 {
        match self {
            Self::Low => 0.4,
            Self::Medium => 0.7,
            Self::High => 1.0,
        }
    }
}

thread_local! {
    /// The quality factor of the backdrop being painted, 0.4 to 1.0.
    static DETAIL: std::cell::Cell<f32> = const { std::cell::Cell::new(1.0) };
}

/// How much detail to draw, 0.4 (low) to 1.0 (high).
fn detail() -> f32 {
    DETAIL.with(std::cell::Cell::get)
}

/// `n` things at high quality, fewer below it, never none.
fn scaled(n: u32) -> u32 {
    ((n as f32 * detail()).round() as u32).max(1)
}

/// Where the cover gradient comes from.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GradientFrom {
    TopLeft,
    Top,
    #[default]
    TopRight,
    BottomLeft,
    Bottom,
    BottomRight,
}

impl GradientFrom {
    pub const ALL: [Self; 6] = [
        Self::TopLeft,
        Self::Top,
        Self::TopRight,
        Self::BottomLeft,
        Self::Bottom,
        Self::BottomRight,
    ];
    pub fn name(self) -> &'static str {
        match self {
            Self::TopLeft => "Top left",
            Self::Top => "Top",
            Self::TopRight => "Top right",
            Self::BottomLeft => "Bottom left",
            Self::Bottom => "Bottom",
            Self::BottomRight => "Bottom right",
        }
    }
}

/// The colours a backdrop is drawn in: the theme's, and the cover's.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Colours {
    pub window: Color32,
    pub text: Color32,
    pub accent: Color32,
    /// The cover's main colour and its second, toned for a background.
    pub main: Color32,
    pub second: Color32,
    /// The playing cover's edge colours, clockwise from its top left.
    pub edges: Option<[Color32; 16]>,
    /// The Dynamic theme is on: the gradient colours the whole window, not
    /// just the side it comes from.
    pub whole: bool,
}

/// The colour the top of each page fades from over a live backdrop, taken
/// from the scene rather than the song: violet starlight, twilight blue,
/// aurora green. The two that follow the cursor are lit by the cover, so
/// their tint is the same glow they draw.
pub fn header_tint(backdrop: Backdrop, colours: Colours) -> Option<Color32> {
    let rgba = Color32::from_rgba_unmultiplied;
    match backdrop {
        Backdrop::Plain | Backdrop::Gradient | Backdrop::AlbumCover => None,
        Backdrop::StarryNight => Some(rgba(0x6a, 0x5c, 0xc8, 0x50)),
        Backdrop::Sky => Some(rgba(0x5a, 0x6f, 0xd8, 0x48)),
        Backdrop::Aurora => Some(rgba(0x3c, 0xff, 0xa6, 0x30)),
        Backdrop::Sakura | Backdrop::SakuraDusk => Some(rgba(0xff, 0x8f, 0xc1, 0x44)),
        Backdrop::PalmBeach => Some(rgba(0x3a, 0xd0, 0xd8, 0x40)),
        Backdrop::OceanSunset => Some(rgba(0xff, 0x8a, 0x4a, 0x44)),
        Backdrop::SnowyMountains => Some(rgba(0x8f, 0xb4, 0xf0, 0x3c)),
        Backdrop::RainyCity => Some(rgba(0x5c, 0x7c, 0xc8, 0x40)),
        Backdrop::Fireflies => Some(rgba(0xe0, 0xa8, 0x6c, 0x34)),
        Backdrop::MistyPines => Some(rgba(0xe8, 0xc4, 0xa0, 0x38)),
        Backdrop::AboveClouds => Some(rgba(0x7c, 0x9c, 0xe0, 0x3c)),
        Backdrop::CursorLight | Backdrop::Constellation => {
            let [r, g, b, _] = colours.main.to_srgba_unmultiplied();
            Some(rgba(r, g, b, 0x60))
        }
    }
}

/// How see-through a panel is over a backdrop.
pub fn panel_fill(fill: Color32, on: bool) -> Color32 {
    if on { fill.gamma_multiply(0.62) } else { fill }
}

/// Frees what a backdrop holds, for when there is none.
pub fn release(ctx: &egui::Context) {
    plates::release(ctx);
}

/// Paints the backdrop over `rect`, under everything drawn after it.
#[allow(clippy::too_many_arguments)]
pub fn paint(
    ui: &egui::Ui,
    rect: Rect,
    backdrop: Backdrop,
    from: GradientFrom,
    colours: Colours,
    fps: u32,
    quality: Quality,
    dim: u32,
) {
    if backdrop == Backdrop::Plain {
        return;
    }
    let ctx = ui.ctx();
    let painter = ui.painter().with_clip_rect(rect);
    let (time, pointer, focused, minimized) = ctx.input(|input| {
        (
            input.time,
            input.pointer.latest_pos().filter(|pos| rect.contains(*pos)),
            input.viewport().focused.unwrap_or(true),
            input.viewport().minimized.unwrap_or(false),
        )
    });
    // Covered by a game or another window: draw nothing that moves, and
    // only look again once a second to see whether it is back in view.
    if backdrop.animated() && !focused && covered(ctx) {
        painter.rect_filled(rect, 0.0, colours.window);
        ctx.request_repaint_after(std::time::Duration::from_secs(1));
        return;
    }
    let every = frame_interval(backdrop, fps, focused, minimized);
    let (tick, at) = every.map_or((0, 0.0), |every| step(time, every));
    let texture = match plates::plate(backdrop) {
        Some(plate) => plates::texture(ctx, plate, quality),
        None => {
            plates::release(ctx);
            None
        }
    };
    let picture = Picture {
        backdrop,
        from,
        colours,
        quality,
        dim,
        rect,
        texture,
        tick,
    };
    let id = egui::Id::unique("backdrop-picture");
    let held = ctx.data(|data| data.get_temp::<(Picture, [std::sync::Arc<Mesh>; 2])>(id));
    let meshes = match held {
        Some((of, meshes)) if of == picture => meshes,
        _ => {
            let lean = if texture.is_some() { plates::lean(ctx, rect, pointer, time) } else { Vec2::ZERO };
            let (under, over) = draw(ctx, picture, at as f32, pointer, lean, false);
            let meshes = [std::sync::Arc::new(under), std::sync::Arc::new(over)];
            ctx.data_mut(|data| data.insert_temp(id, (picture, meshes.clone())));
            meshes
        }
    };
    for mesh in meshes {
        if !mesh.is_empty() {
            painter.add(Shape::Mesh(mesh));
        }
    }
    if let Some(every) = every {
        let every = every.as_secs_f64();
        // When the next step is due, a hair late rather than a hair early.
        let mut wait = (at + every - time).max(0.0) + 0.0005;
        // A visualiser already draws the window at least this often, so the
        // step rides on its frame instead of asking for one between; the
        // later ask only catches the visualiser stopping.
        if crate::theme::visualiser_due(ctx).is_some_and(|due| due <= time + wait) {
            wait += every;
        }
        ctx.request_repaint_after(std::time::Duration::from_secs_f64(wait));
    }
}

/// Which step of an animation `time` falls in, and when that step began.
fn step(time: f64, every: std::time::Duration) -> (i64, f64) {
    let every = every.as_secs_f64();
    let tick = (time / every).floor();
    (tick as i64, tick * every)
}

/// How often a backdrop asks to be drawn again: `fps` frames a second in
/// front, half that behind other windows, never while minimized or
/// standing still.
fn frame_interval(backdrop: Backdrop, fps: u32, focused: bool, minimized: bool) -> Option<std::time::Duration> {
    if !backdrop.animated() || minimized {
        return None;
    }
    let fps = fps.clamp(5, 60) as f32;
    let fps = if plates::slow(backdrop) { (fps / 2.0).max(5.0) } else { fps };
    let fps = if focused { fps } else { (fps / 2.0).max(5.0) };
    Some(std::time::Duration::from_secs_f32(1.0 / fps))
}

/// Whether another program's window, a game say, covers Spotifast's window
/// on its screen. Asked at most twice a second; the answer is kept between.
pub fn covered(ctx: &egui::Context) -> bool {
    let time = ctx.input(|input| input.time as f32);
    let id = egui::Id::unique("backdrop-covered");
    let (asked, answer) = ctx.data(|data| data.get_temp::<(f32, bool)>(id)).unwrap_or((f32::MIN, false));
    if time - asked < 0.5 {
        return answer;
    }
    let answer = window_covered();
    ctx.data_mut(|data| data.insert_temp(id, (time, answer)));
    answer
}

/// Two corners on the desktop, in pixels.
#[cfg(any(windows, test))]
#[derive(Clone, Copy, Debug)]
struct Area {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

/// The window in front, as [`hides`] judges it.
#[cfg(any(windows, test))]
#[derive(Clone, Copy, Debug)]
struct Front {
    area: Area,
    /// It is over our window, not merely the one being typed in.
    above: bool,
    /// The desktop itself, which is as large as the screens.
    desktop: bool,
    /// An overlay that lets the windows under it show through.
    see_through: bool,
}

/// Whether nothing of our window at `mine` can be seen for `front`. `screen`
/// is given for a maximized window alone: that hangs a few pixels off its
/// screen, while any other may well show on the next one.
#[cfg(any(windows, test))]
fn hides(front: Front, mine: Area, screen: Option<Area>) -> bool {
    const SLACK: i32 = 12;
    if !front.above || front.desktop || front.see_through {
        return false;
    }
    let mine = screen.map_or(mine, |screen| Area {
        left: mine.left.max(screen.left),
        top: mine.top.max(screen.top),
        right: mine.right.min(screen.right),
        bottom: mine.bottom.min(screen.bottom),
    });
    let theirs = front.area;
    theirs.left - SLACK <= mine.left
        && theirs.top - SLACK <= mine.top
        && theirs.right + SLACK >= mine.right
        && theirs.bottom + SLACK >= mine.bottom
}

#[cfg(target_os = "windows")]
fn window_covered() -> bool {
    use windows_sys::Win32::Foundation::{HWND, LPARAM, RECT};
    use windows_sys::Win32::Graphics::Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow};
    use windows_sys::Win32::System::Threading::GetCurrentProcessId;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GW_HWNDPREV, GWL_EXSTYLE, GetClassNameW, GetForegroundWindow, GetLayeredWindowAttributes,
        GetShellWindow, GetWindow, GetWindowLongW, GetWindowRect, GetWindowThreadProcessId, IsIconic, IsWindowVisible,
        IsZoomed, LWA_ALPHA, LWA_COLORKEY, WS_EX_LAYERED, WS_EX_TRANSPARENT,
    };
    struct Ours {
        pid: u32,
        window: HWND,
        area: i64,
    }
    unsafe extern "system" fn each(window: HWND, data: LPARAM) -> windows_sys::core::BOOL {
        // SAFETY: `data` is the `Ours` passed to EnumWindows below, alive for the call.
        let ours = unsafe { &mut *(data as *mut Ours) };
        let mut pid = 0;
        let mut rect: RECT = unsafe { std::mem::zeroed() };
        unsafe {
            GetWindowThreadProcessId(window, &mut pid);
            if pid == ours.pid && IsWindowVisible(window) != 0 && IsIconic(window) == 0 && GetWindowRect(window, &mut rect) != 0 {
                let area = i64::from(rect.right - rect.left) * i64::from(rect.bottom - rect.top);
                if area > ours.area {
                    ours.area = area;
                    ours.window = window;
                }
            }
        }
        1
    }
    /// Whether `front` is somewhere over `ours`. The order can change during
    /// the walk, so it is not followed for ever.
    unsafe fn above(front: HWND, ours: HWND) -> bool {
        let mut window = ours;
        for _ in 0..2000 {
            window = unsafe { GetWindow(window, GW_HWNDPREV) };
            if window.is_null() {
                return false;
            }
            if window == front {
                return true;
            }
        }
        false
    }
    unsafe fn desktop(window: HWND) -> bool {
        let mut name = [0u16; 16];
        let length = unsafe { GetClassNameW(window, name.as_mut_ptr(), name.len() as i32) };
        let name = String::from_utf16_lossy(&name[..length.max(0) as usize]);
        window == unsafe { GetShellWindow() } || matches!(name.as_str(), "WorkerW" | "Progman")
    }
    unsafe fn see_through(window: HWND) -> bool {
        let style = unsafe { GetWindowLongW(window, GWL_EXSTYLE) } as u32;
        if style & WS_EX_LAYERED == 0 {
            return false;
        }
        let (mut alpha, mut how) = (0, 0);
        // The call fails for a window that draws its own transparency.
        let known = unsafe { GetLayeredWindowAttributes(window, std::ptr::null_mut(), &mut alpha, &mut how) } != 0;
        style & WS_EX_TRANSPARENT != 0 || !known || how & LWA_COLORKEY != 0 || (how & LWA_ALPHA != 0 && alpha < 255)
    }
    let area = |rect: RECT| Area { left: rect.left, top: rect.top, right: rect.right, bottom: rect.bottom };
    // SAFETY: plain Win32 queries on window handles; every out-pointer is a
    // live local.
    unsafe {
        let front = GetForegroundWindow();
        if front.is_null() {
            return false;
        }
        let mut pid = 0;
        GetWindowThreadProcessId(front, &mut pid);
        let me = GetCurrentProcessId();
        if pid == me {
            return false;
        }
        let mut ours = Ours { pid: me, window: std::ptr::null_mut(), area: 0 };
        EnumWindows(Some(each), &mut ours as *mut Ours as LPARAM);
        if ours.window.is_null() {
            return false;
        }
        let (mut mine, mut theirs): (RECT, RECT) = (std::mem::zeroed(), std::mem::zeroed());
        if GetWindowRect(ours.window, &mut mine) == 0 || GetWindowRect(front, &mut theirs) == 0 {
            return false;
        }
        let mut info: MONITORINFO = std::mem::zeroed();
        info.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
        let screen = (IsZoomed(ours.window) != 0
            && GetMonitorInfoW(MonitorFromWindow(ours.window, MONITOR_DEFAULTTONEAREST), &mut info) != 0)
            .then(|| area(info.rcMonitor));
        let front = Front {
            area: area(theirs),
            above: above(front, ours.window),
            desktop: desktop(front),
            see_through: see_through(front),
        };
        hides(front, area(mine), screen)
    }
}

#[cfg(not(target_os = "windows"))]
fn window_covered() -> bool {
    false
}

#[cfg(test)]
mod covered_tests {
    use super::{Area, Front, hides};

    fn at(left: i32, top: i32, right: i32, bottom: i32) -> Area {
        Area { left, top, right, bottom }
    }

    #[test]
    fn only_an_opaque_window_over_all_of_ours_hides_it() {
        let screen = at(0, 0, 1920, 1080);
        let game = Front { area: screen, above: true, desktop: false, see_through: false };
        let small = at(200, 100, 1200, 800);
        assert!(hides(game, small, None));
        assert!(!hides(Front { above: false, ..game }, small, None), "ours is on top of it");
        assert!(!hides(Front { desktop: true, ..game }, small, None), "the desktop is behind everything");
        assert!(!hides(Front { see_through: true, ..game }, small, None), "an overlay hides nothing");
        assert!(!hides(Front { area: at(300, 100, 1200, 800), ..game }, small, None));

        // A maximized window hangs off its screen by its borders.
        let maximized = at(-20, -20, 1940, 1060);
        assert!(hides(game, maximized, Some(screen)));
        // One across two screens still shows on the other.
        assert!(!hides(game, at(1500, 100, 2500, 800), None));
        assert!(!hides(game, at(-1000, 100, 1000, 800), None));
    }
}

// --- the canvas ------------------------------------------------------------

/// What a scene is drawn on: one mesh, in order. Holding the whole picture
/// as a single mesh lets it be kept and shown again, so the scene is worked
/// out only as often as the Background FPS setting says, however often the
/// rest of the window redraws (the player bar's visualizer asks for 60).
struct Canvas {
    mesh: std::cell::RefCell<Mesh>,
    /// A small still for the picker, which must not disturb what the window's
    /// own backdrop keeps between frames.
    preview: bool,
}

impl Canvas {
    fn new(preview: bool) -> Self {
        Self {
            mesh: std::cell::RefCell::new(Mesh::default()),
            preview,
        }
    }

    fn append(&self, mesh: Mesh) {
        self.mesh.borrow_mut().append(mesh);
    }

    /// A disc with a soft rim a pixel wide.
    fn circle_filled(&self, centre: Pos2, radius: f32, colour: Color32) {
        let mut mesh = self.mesh.borrow_mut();
        let sides = (radius * 1.6 + 6.0).clamp(8.0, 40.0) as u32;
        let base = mesh.vertices.len() as u32;
        let (inner, outer) = ((radius - 0.5).max(0.0), radius + 0.5);
        mesh.colored_vertex(centre, colour);
        for side in 0..sides {
            let (sin, cos) = (side as f32 / sides as f32 * TAU).sin_cos();
            mesh.colored_vertex(centre + vec2(cos, sin) * inner, colour);
            mesh.colored_vertex(centre + vec2(cos, sin) * outer, Color32::TRANSPARENT);
        }
        for side in 0..sides {
            let a = base + 1 + side * 2;
            let b = base + 1 + (side + 1) % sides * 2;
            mesh.add_triangle(base, a, b);
            mesh.add_triangle(a, a + 1, b);
            mesh.add_triangle(b, a + 1, b + 1);
        }
    }
}

/// Everything a finished picture depends on.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Picture {
    backdrop: Backdrop,
    from: GradientFrom,
    colours: Colours,
    quality: Quality,
    dim: u32,
    rect: Rect,
    /// The scene's picture, once it has been read.
    texture: Option<egui::TextureId>,
    /// Which step of the animation this is; still pictures stay at 0.
    tick: i64,
}

/// Works a picture out.
fn draw(
    ctx: &egui::Context,
    picture: Picture,
    time: f32,
    pointer: Option<Pos2>,
    lean: Vec2,
    preview: bool,
) -> (Mesh, Mesh) {
    let Picture { backdrop, from, colours, rect, .. } = picture;
    DETAIL.with(|detail| detail.set(picture.quality.factor()));
    let left = 1.0 - picture.dim.min(80) as f32 / 100.0;
    if let (Some(plate), Some(texture)) = (plates::plate(backdrop), picture.texture) {
        return plates::scene(backdrop, plate, texture, rect, time, pointer, lean, colours, left);
    }
    let canvas = &Canvas::new(preview);
    let mut mesh = Mesh::default();
    match backdrop {
        Backdrop::Plain => fill(&mut mesh, rect, colours.window),
        Backdrop::Gradient => gradient(&mut mesh, rect, from, colours),
        Backdrop::AlbumCover => album_cover(&mut mesh, rect, colours),
        Backdrop::CursorLight => cursor_light(ctx, &mut mesh, canvas, rect, time, pointer, colours),
        // A picture still being read.
        _ => fill(&mut mesh, rect, rgb(plates::plate(backdrop).map_or(0, |plate| plate.tone))),
    }
    if picture.dim > 0 {
        let alpha = picture.dim.min(80) as f32 / 100.0 * 255.0;
        fill(&mut mesh, rect, Color32::from_black_alpha(alpha as u8));
    }
    flush(canvas, &mut mesh);
    (canvas.mesh.take(), Mesh::default())
}

/// A still of a backdrop for the picker in Settings, drawn as the whole
/// window would be and shrunk into `rect`. Worked out once, then kept.
pub fn preview(ui: &egui::Ui, rect: Rect, backdrop: Backdrop, from: GradientFrom, colours: Colours) {
    // The painted scenes look the same whatever plays, so a new song must
    // not have their stills worked out again.
    let colours = match backdrop {
        Backdrop::Plain
        | Backdrop::Gradient
        | Backdrop::AlbumCover
        | Backdrop::CursorLight
        | Backdrop::Constellation => colours,
        _ => Colours {
            window: Color32::BLACK,
            text: Color32::WHITE,
            accent: Color32::WHITE,
            main: Color32::WHITE,
            second: Color32::WHITE,
            edges: None,
            whole: false,
        },
    };
    let full = Rect::from_min_size(Pos2::ZERO, vec2(1120.0, 1120.0 * rect.height() / rect.width()));
    let picture = Picture {
        backdrop,
        from,
        colours,
        quality: Quality::Low,
        dim: 0,
        rect: full,
        texture: plates::plate(backdrop).and_then(|plate| plates::thumb(ui.ctx(), plate)),
        tick: 0,
    };
    let id = egui::Id::unique(("backdrop-preview", backdrop.name()));
    let held = ui.data(|data| data.get_temp::<(Picture, [std::sync::Arc<Mesh>; 2])>(id));
    let still = match held {
        Some((of, meshes)) if of == picture => meshes,
        _ => {
            let pointer = (backdrop == Backdrop::Constellation).then(|| full.center());
            let (under, over) = draw(ui.ctx(), picture, 4.6, pointer, Vec2::ZERO, true);
            let meshes = [std::sync::Arc::new(under), std::sync::Arc::new(over)];
            ui.data_mut(|data| data.insert_temp(id, (picture, meshes.clone())));
            meshes
        }
    };
    let scale = rect.width() / full.width();
    let painter = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
    for mesh in still.iter().filter(|mesh| !mesh.is_empty()) {
        let mut mesh = (**mesh).clone();
        for vertex in &mut mesh.vertices {
            vertex.pos = rect.min + vertex.pos.to_vec2() * scale;
        }
        painter.add(Shape::mesh(mesh));
    }
}

// --- building blocks -------------------------------------------------------

/// A repeatable random number in 0..1 for item `i`, field `k`.
fn rand(i: u32, k: u32) -> f32 {
    let mut x = i.wrapping_mul(0x9E37_79B1) ^ k.wrapping_mul(0x85EB_CA77).rotate_left(13);
    x ^= x >> 15;
    x = x.wrapping_mul(0x2C1B_3C6D);
    x ^= x >> 12;
    x = x.wrapping_mul(0x297A_2D39);
    x ^= x >> 15;
    x as f32 / u32::MAX as f32
}

fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn rgb(hex: u32) -> Color32 {
    Color32::from_rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

/// Light added on top of what is there, rather than painted over it.
fn additive(colour: Color32, strength: f32) -> Color32 {
    let [r, g, b, _] = colour.to_array();
    let s = strength.clamp(0.0, 1.0);
    Color32::from_rgba_premultiplied(
        (f32::from(r) * s) as u8,
        (f32::from(g) * s) as u8,
        (f32::from(b) * s) as u8,
        0,
    )
}

/// A soft elliptical glow: `colour` at the centre fading to nothing at the
/// rim.
fn glow(mesh: &mut Mesh, centre: Pos2, radius: Vec2, colour: Color32) {
    // Fewer rings and sides at lower quality: a glow covers a lot of screen,
    // so its triangles are where the GPU's time goes.
    let rings = (4.0 + 6.0 * detail()).round() as u32;
    let segments = (20.0 + 36.0 * detail()).round() as u32;
    let base = mesh.vertices.len() as u32;
    mesh.colored_vertex(centre, colour);
    for ring in 1..=rings {
        let t = ring as f32 / rings as f32;
        let fade = 1.0 - smooth(t);
        let ring_colour = colour.gamma_multiply(fade * fade);
        for segment in 0..segments {
            let angle = segment as f32 / segments as f32 * TAU;
            mesh.colored_vertex(
                centre + vec2(angle.cos() * radius.x * t, angle.sin() * radius.y * t),
                ring_colour,
            );
        }
    }
    for segment in 0..segments {
        let next = (segment + 1) % segments;
        mesh.add_triangle(base, base + 1 + segment, base + 1 + next);
    }
    for ring in 1..rings {
        let inner = base + 1 + (ring - 1) * segments;
        let outer = inner + segments;
        for segment in 0..segments {
            let next = (segment + 1) % segments;
            mesh.add_triangle(inner + segment, outer + segment, outer + next);
            mesh.add_triangle(inner + segment, outer + next, inner + next);
        }
    }
}

/// A top-to-bottom gradient through `stops` (position 0..1, colour).
fn vertical(mesh: &mut Mesh, rect: Rect, stops: &[(f32, Color32)]) {
    for pair in stops.windows(2) {
        let (top, bottom) = (pair[0], pair[1]);
        let y0 = rect.top() + rect.height() * top.0;
        let y1 = rect.top() + rect.height() * bottom.0;
        let base = mesh.vertices.len() as u32;
        mesh.colored_vertex(pos2(rect.left(), y0), top.1);
        mesh.colored_vertex(pos2(rect.right(), y0), top.1);
        mesh.colored_vertex(pos2(rect.right(), y1), bottom.1);
        mesh.colored_vertex(pos2(rect.left(), y1), bottom.1);
        mesh.add_triangle(base, base + 1, base + 2);
        mesh.add_triangle(base, base + 2, base + 3);
    }
}

fn fill(mesh: &mut Mesh, rect: Rect, colour: Color32) {
    vertical(mesh, rect, &[(0.0, colour), (1.0, colour)]);
}

fn flush(painter: &Canvas, mesh: &mut Mesh) {
    if !mesh.is_empty() {
        painter.append(std::mem::take(mesh));
    }
}

// --- the backdrops ---------------------------------------------------------

/// The cover gradient under the Dynamic theme: the cover's colour over the
/// whole window, every corner brighter than the middle, and the side chosen
/// the brightest.
fn whole_gradient(mesh: &mut Mesh, rect: Rect, from: GradientFrom, colours: Colours) {
    fill(mesh, rect, colours.window.lerp_to_gamma(colours.main, 0.42));
    let reach = rect.size().length();
    use GradientFrom::{Bottom, BottomLeft, BottomRight, Top, TopLeft, TopRight};
    // The brightest last, over the others.
    let mut corners = [
        (rect.left_top(), colours.main, matches!(from, TopLeft | Top)),
        (rect.right_top(), colours.second, matches!(from, TopRight | Top)),
        (rect.right_bottom(), colours.main, matches!(from, BottomRight | Bottom)),
        (rect.left_bottom(), colours.second, matches!(from, BottomLeft | Bottom)),
    ];
    corners.sort_by_key(|(_, _, chosen)| *chosen);
    for (at, colour, chosen) in corners {
        let (size, strength) = if chosen { (0.62, 1.0) } else { (0.46, 0.85) };
        let bright = colour.lerp_to_gamma(Color32::WHITE, if chosen { 0.08 } else { 0.0 });
        glow(mesh, at, Vec2::splat(reach * size), bright.gamma_multiply(strength));
    }
}

fn gradient(mesh: &mut Mesh, rect: Rect, from: GradientFrom, colours: Colours) {
    if colours.whole {
        whole_gradient(mesh, rect, from, colours);
        return;
    }
    fill(mesh, rect, colours.window);
    let (w, h) = (rect.width(), rect.height());
    let reach = rect.size().length();
    let (main_at, second_at, main_r, second_r) = match from {
        GradientFrom::TopLeft => (
            rect.left_top(),
            pos2(rect.left() + w * 0.62, rect.top()),
            vec2(reach * 0.72, reach * 0.72),
            vec2(reach * 0.42, reach * 0.42),
        ),
        GradientFrom::TopRight => (
            rect.right_top(),
            pos2(rect.right() - w * 0.62, rect.top()),
            vec2(reach * 0.72, reach * 0.72),
            vec2(reach * 0.42, reach * 0.42),
        ),
        GradientFrom::Top => (
            pos2(rect.center().x - w * 0.2, rect.top()),
            pos2(rect.center().x + w * 0.25, rect.top()),
            vec2(w * 0.65, h * 0.8),
            vec2(w * 0.5, h * 0.62),
        ),
        GradientFrom::Bottom => (
            pos2(rect.center().x - w * 0.2, rect.bottom()),
            pos2(rect.center().x + w * 0.25, rect.bottom()),
            vec2(w * 0.65, h * 0.8),
            vec2(w * 0.5, h * 0.62),
        ),
        GradientFrom::BottomLeft => (
            rect.left_bottom(),
            pos2(rect.left() + w * 0.62, rect.bottom()),
            vec2(reach * 0.72, reach * 0.72),
            vec2(reach * 0.42, reach * 0.42),
        ),
        GradientFrom::BottomRight => (
            rect.right_bottom(),
            pos2(rect.right() - w * 0.62, rect.bottom()),
            vec2(reach * 0.72, reach * 0.72),
            vec2(reach * 0.42, reach * 0.42),
        ),
    };
    glow(mesh, second_at, second_r, colours.second.gamma_multiply(0.75));
    glow(mesh, main_at, main_r, colours.main.gamma_multiply(0.95));
}

/// Where the light is, kept between frames.
#[derive(Clone, Default)]
struct Light {
    at: Option<Pos2>,
    last: f32,
}

fn cursor_light(
    ctx: &egui::Context,
    mesh: &mut Mesh,
    painter: &Canvas,
    rect: Rect,
    time: f32,
    pointer: Option<Pos2>,
    colours: Colours,
) {
    let id = egui::Id::unique("backdrop-cursor-light");
    let mut light: Light = if painter.preview {
        Light::default()
    } else {
        ctx.data(|data| data.get_temp(id)).unwrap_or_default()
    };
    let dt = (time - light.last).clamp(0.0, 0.1);
    light.last = time;
    // With the cursor away, the light wanders slowly about the middle.
    let target = pointer.unwrap_or_else(|| {
        rect.center()
            + vec2((time * 0.21).sin() * rect.width() * 0.25, (time * 0.17).cos() * rect.height() * 0.2)
    });
    let at = light.at.unwrap_or(target);
    let next = at + (target - at) * (1.0 - (-dt * 4.0).exp());
    light.at = Some(next);

    fill(mesh, rect, colours.window);
    let small = rect.width().min(rect.height());
    glow(mesh, rect.right_bottom(), Vec2::splat(small * 0.9), colours.second.gamma_multiply(0.45));
    glow(mesh, next, Vec2::splat(small * 0.70), colours.main.gamma_multiply(0.75));
    glow(mesh, next, Vec2::splat(small * 0.34), additive(colours.main, 0.22));
    flush(painter, mesh);
    if !painter.preview {
        ctx.data_mut(|data| data.insert_temp(id, light));
    }
}

// --- the album cover, its edges spread to the window's -----------------------

/// Where the cover sits: a square in the middle of the window.
pub fn cover_rect(rect: Rect) -> Rect {
    Rect::from_center_size(rect.center(), Vec2::splat(rect.width().min(rect.height()) * 0.46))
}

/// `colour` made darker by `amount` (1.0 keeps it, 0.0 is black), opaque.
fn shade(colour: Color32, amount: f32) -> Color32 {
    let [r, g, b, _] = colour.to_srgba_unmultiplied();
    let k = amount.clamp(0.0, 1.0);
    Color32::from_rgb(
        (f32::from(r) * k) as u8,
        (f32::from(g) * k) as u8,
        (f32::from(b) * k) as u8,
    )
}

/// The point `j` of 16 around `rect`'s edge, clockwise from the top left
/// corner, as the cover's edge colours are.
fn around(rect: Rect, j: usize) -> Pos2 {
    let t = (j % 4) as f32 / 4.0;
    let (from, to) = match (j / 4) % 4 {
        0 => (rect.left_top(), rect.right_top()),
        1 => (rect.right_top(), rect.right_bottom()),
        2 => (rect.right_bottom(), rect.left_bottom()),
        _ => (rect.left_bottom(), rect.left_top()),
    };
    from + (to - from) * t
}

/// Each stretch of the cover's edge carried out to the window's edge in
/// its own colour, darkening as it goes. Neighbouring stretches meet in the
/// colour between them, so there are no seams. The cover itself is drawn
/// over the middle afterwards, by the page.
fn album_cover(mesh: &mut Mesh, rect: Rect, colours: Colours) {
    fill(mesh, rect, colours.window);
    let Some(edges) = colours.edges else {
        glow(mesh, rect.center(), rect.size() * 0.6, colours.main);
        return;
    };
    let cover = cover_rect(rect);
    // Rings from the cover out to the window's edge, and how bright each is.
    let rings: [(f32, f32); 4] = [(0.0, 0.9), (0.25, 0.7), (0.6, 0.45), (1.0, 0.28)];
    let corner = |j: usize| {
        let (a, b) = (edges[(j + 15) % 16], edges[j % 16]);
        a.lerp_to_gamma(b, 0.5)
    };
    let base = mesh.vertices.len() as u32;
    for (reach, bright) in rings {
        for j in 0..16 {
            let inner = around(cover, j);
            let outer = around(rect, j);
            mesh.colored_vertex(inner + (outer - inner) * reach, shade(corner(j), bright));
        }
    }
    for ring in 0..(rings.len() - 1) as u32 {
        for j in 0..16u32 {
            let next = (j + 1) % 16;
            let (a, b) = (base + ring * 16 + j, base + ring * 16 + next);
            let (c, d) = (a + 16 - j + next, a + 16);
            mesh.add_triangle(a, b, c);
            mesh.add_triangle(a, c, d);
        }
    }
}


#[cfg(test)]
mod tests {
    use super::*;

    fn colours() -> Colours {
        Colours {
            window: rgb(0x101018),
            text: Color32::WHITE,
            accent: rgb(0x1ed760),
            main: rgb(0x6a1b2b),
            second: rgb(0x1b2b6a),
            edges: Some([rgb(0xc03030); 16]),
            whole: false,
        }
    }

    #[test]
    fn every_backdrop_draws() {
        for backdrop in Backdrop::ALL {
            let ctx = egui::Context::default();
            let mut drew = false;
            let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
                let rect = Rect::from_min_size(Pos2::ZERO, vec2(1200.0, 800.0));
                paint(ui, rect, backdrop, GradientFrom::TopRight, colours(), 30, Quality::High, 0);
                drew = true;
            });
            output.textures_delta.clear();
            assert!(drew, "{backdrop:?}");
        }
    }

    #[test]
    fn only_live_backdrops_ask_for_frames_and_fewer_behind_other_windows() {
        use std::time::Duration;
        for backdrop in Backdrop::ALL {
            let front = frame_interval(backdrop, 30, true, false);
            assert_eq!(front.is_some(), backdrop.animated(), "{backdrop:?}");
            assert_eq!(frame_interval(backdrop, 30, true, true), None, "minimized {backdrop:?}");
            if let (Some(front), Some(behind)) = (front, frame_interval(backdrop, 30, false, false)) {
                assert!(front <= Duration::from_millis(67) && behind >= front * 2);
            }
        }
    }

    #[test]
    fn the_album_cover_carries_its_edge_colours_to_the_window_edges() {
        let rect = Rect::from_min_size(Pos2::ZERO, vec2(1200.0, 800.0));
        let mut mesh = Mesh::default();
        album_cover(&mut mesh, rect, colours());
        let at_corner = mesh
            .vertices
            .iter()
            .filter(|v| v.pos == rect.right_bottom())
            .map(|v| v.color.to_array())
            .find(|[r, g, b, _]| r > g && r > b);
        assert!(at_corner.is_some(), "the window corner takes the cover's red");
        let cover = cover_rect(rect);
        assert!(mesh.vertices.iter().any(|v| v.pos == cover.left_top()));
        assert!((cover.center() - rect.center()).length() < 0.5);
    }

    #[test]
    fn a_painted_backdrop_reaches_the_screen() {
        let ctx = egui::Context::default();
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            let rect = Rect::from_min_size(Pos2::ZERO, vec2(1200.0, 800.0));
            paint(ui, rect, Backdrop::Gradient, GradientFrom::TopRight, colours(), 30, Quality::High, 0);
        });
        output.textures_delta.clear();
        let meshes = output
            .shapes
            .iter()
            .filter(|clipped| matches!(clipped.shape, Shape::Mesh(_)))
            .count();
        assert!(meshes > 0, "the gradient's mesh was built and never drawn");
    }

    #[test]
    fn the_fps_setting_paces_live_backdrops_within_bounds() {
        use std::time::Duration;
        let every = |fps, focused| frame_interval(Backdrop::Sakura, fps, focused, false).unwrap();
        assert_eq!(every(20, true), Duration::from_secs_f32(1.0 / 20.0));
        assert_eq!(every(20, false), Duration::from_secs_f32(1.0 / 10.0));
        assert_eq!(every(1, true), Duration::from_secs_f32(1.0 / 5.0), "never below 5 fps");
        assert_eq!(every(240, true), Duration::from_secs_f32(1.0 / 60.0), "never above 60 fps");
        assert_eq!(frame_interval(Backdrop::AlbumCover, 60, true, false), None);
        assert_eq!(
            frame_interval(Backdrop::Aurora, 30, true, false),
            Some(Duration::from_secs_f32(1.0 / 15.0)),
            "drifting scenes run at half"
        );
    }

    #[test]
    fn lower_quality_draws_less() {
        let rect = Rect::from_min_size(Pos2::ZERO, vec2(1400.0, 850.0));
        let vertices = |quality: Quality| {
            DETAIL.with(|detail| detail.set(quality.factor()));
            let mut mesh = Mesh::default();
            glow(&mut mesh, rect.center(), Vec2::splat(300.0), Color32::WHITE);
            mesh.vertices.len()
        };
        let (low, medium, high) = (vertices(Quality::Low), vertices(Quality::Medium), vertices(Quality::High));
        assert!(low < medium && medium < high, "{low} {medium} {high}");
        assert!(low * 2 < high);
        assert_eq!(Quality::default(), Quality::Medium);
    }

    /// With the music display running, the background asks for no frames of
    /// its own: only for one a step later, in case the display stops.
    #[test]
    fn a_background_rides_on_the_visualisers_frames() {
        let asked = |visualiser: bool| {
            let ctx = egui::Context::default();
            for time in [10.0, 10.01] {
                let input = egui::RawInput { time: Some(time), ..Default::default() };
                let mut output = ctx.run_ui(input, |ui| {
                    let rect = Rect::from_min_size(Pos2::ZERO, vec2(1200.0, 800.0));
                    paint(ui, rect, Backdrop::CursorLight, GradientFrom::TopRight, colours(), 20, Quality::High, 0);
                    if visualiser {
                        crate::theme::visualiser_frame(ui.ctx(), Some(60));
                    }
                });
                output.textures_delta.clear();
            }
            let wait = std::sync::Arc::new(std::sync::Mutex::new(None));
            let seen = wait.clone();
            ctx.set_request_repaint_callback(move |info| {
                seen.lock().unwrap().get_or_insert(info.delay);
            });
            let mut output = ctx.run_ui(egui::RawInput { time: Some(10.02), ..Default::default() }, |ui| {
                let rect = Rect::from_min_size(Pos2::ZERO, vec2(1200.0, 800.0));
                paint(ui, rect, Backdrop::CursorLight, GradientFrom::TopRight, colours(), 20, Quality::High, 0);
            });
            output.textures_delta.clear();
            let wait = wait.lock().unwrap().expect("a frame was asked for");
            wait.as_secs_f64()
        };
        let (alone, riding) = (asked(false), asked(true));
        assert!(alone < 0.051, "{alone}");
        assert!(riding > 0.05 && riding < 0.101, "{riding}");
    }

    /// The rest of the window may redraw far more often than the background
    /// moves; the picture is worked out again only when it moves.
    #[test]
    fn a_picture_is_kept_until_the_background_next_moves() {
        let ctx = egui::Context::default();
        let shown = |time: f64, dim: u32| {
            let input = egui::RawInput { time: Some(time), ..Default::default() };
            let mut output = ctx.run_ui(input, |ui| {
                let rect = Rect::from_min_size(Pos2::ZERO, vec2(1200.0, 800.0));
                paint(ui, rect, Backdrop::Aurora, GradientFrom::TopRight, colours(), 20, Quality::High, dim);
            });
            output.textures_delta.clear();
            output
                .shapes
                .iter()
                .find_map(|shape| match &shape.shape {
                    Shape::Mesh(mesh) => Some(mesh.clone()),
                    _ => None,
                })
                .expect("a picture")
        };
        let first = shown(10.11, 0);
        assert!(std::sync::Arc::ptr_eq(&first, &shown(10.16, 0)), "same step, same picture");
        assert!(!std::sync::Arc::ptr_eq(&first, &shown(10.21, 0)), "the next step moves");
        let bright = shown(10.22, 0);
        assert!(!std::sync::Arc::ptr_eq(&bright, &shown(10.23, 40)), "dimming shows at once");
    }

    #[test]
    fn every_backdrop_has_a_preview_inside_its_card() {
        let card = Rect::from_min_size(pos2(40.0, 60.0), vec2(150.0, 92.0));
        for backdrop in Backdrop::ALL {
            let ctx = egui::Context::default();
            let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
                preview(ui, card, backdrop, GradientFrom::TopRight, colours());
            });
            output.textures_delta.clear();
            let drawn = output.shapes.iter().any(|shape| {
                matches!(&shape.shape, Shape::Mesh(mesh) if !mesh.is_empty()) && card.contains_rect(shape.clip_rect)
            });
            assert!(drawn, "{backdrop:?}");
        }
    }

    #[test]
    fn saved_names_are_stable() {
        assert_eq!(serde_json::to_string(&Backdrop::StarryNight).unwrap(), "\"starry_night\"");
        assert_eq!(serde_json::to_string(&Backdrop::MistyPines).unwrap(), "\"misty_pines\"");
        assert_eq!(serde_json::to_string(&Backdrop::AboveClouds).unwrap(), "\"above_clouds\"");
        assert_eq!(serde_json::to_string(&GradientFrom::TopRight).unwrap(), "\"top_right\"");
        assert_eq!(Backdrop::default(), Backdrop::Plain);
    }

    #[test]
    fn only_live_backdrops_set_their_own_header_tint() {
        for backdrop in Backdrop::ALL {
            assert_eq!(header_tint(backdrop, colours()).is_some(), backdrop.animated(), "{backdrop:?}");
        }
        // The scenes keep their own colour whatever the song.
        let mut other = colours();
        other.main = rgb(0xffee00);
        assert_eq!(
            header_tint(Backdrop::StarryNight, colours()),
            header_tint(Backdrop::StarryNight, other)
        );
    }

    #[test]
    fn panels_turn_see_through_only_over_a_backdrop() {
        let panel = rgb(0x202020);
        assert_eq!(panel_fill(panel, false), panel);
        assert!(panel_fill(panel, true).a() < 255);
    }
}
