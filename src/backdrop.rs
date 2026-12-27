//! Custom build: what is drawn behind the whole window. A gradient from the
//! cover's colours, fanned out from a corner or an edge, or a live
//! background that moves; some of them follow the cursor. While one is on,
//! the panels above it are drawn see-through.
//!
//! Everything here is a handful of meshes per frame. The live backgrounds
//! ask for 30 frames a second while the window is focused, 15 when it is
//! not, and none while it is minimized or covered. Each step is kept and
//! shown again while the rest of the window redraws. Where things are is
//! worked out from the time alone, so the frame rate never changes how they
//! move.

mod drift;
mod motion;
mod plates;
#[cfg(test)]
mod sheets;

use egui::{Color32, Mesh, Pos2, Rect, Shape, Vec2, pos2, vec2};
use serde::{Deserialize, Deserializer, Serialize};

/// The choice among `all` a settings file names. One it does not know, from
/// a newer version or a slip of the hand, is the default: a value that fails
/// to read would take every other setting with it.
fn known<'de, D, T>(deserializer: D, all: &[T]) -> Result<T, D::Error>
where
    D: Deserializer<'de>,
    T: Copy + Default + Serialize,
{
    let saved = serde_json::Value::deserialize(deserializer)?;
    let known = all.iter().find(|choice| serde_json::to_value(choice).is_ok_and(|name| name == saved));
    Ok(known.copied().unwrap_or_default())
}

macro_rules! reads_leniently {
    ($($choice:ty),*) => {$(
        impl<'de> Deserialize<'de> for $choice {
            fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
                known(deserializer, &Self::ALL)
            }
        }
    )*};
}
reads_leniently!(Backdrop, Quality, GradientFrom, TopColour);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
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

/// How the visualizer's bars end.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tip {
    Flat,
    Round,
    Point,
}

/// The player bar's visualizer over a background: its colours from the bass
/// to the treble, how its bars end, how much of their room they fill, and how
/// strongly they glow. The waveform takes the colours and the glow.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bars {
    pub colours: &'static [[u8; 3]],
    pub tip: Tip,
    pub width: f32,
    pub glow: f32,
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
    /// How the player bar's visualizer looks over it, or none where that
    /// takes the cover's or the theme's colours. Written down here rather than
    /// read from the picture, so it costs nothing and changes at once.
    pub fn bars(self) -> Option<&'static Bars> {
        use Tip::{Flat, Point, Round};
        macro_rules! bars {
            ($tip:expr, $width:expr, $glow:expr, $($colour:expr),+) => {{
                const BARS: Bars = Bars { colours: &[$($colour),+], tip: $tip, width: $width, glow: $glow };
                Some(&BARS)
            }};
        }
        match self {
            Self::Plain | Self::Gradient | Self::AlbumCover | Self::CursorLight => None,
            Self::StarryNight => bars!(Point, 0.7, 1.4, [70, 110, 235], [130, 150, 250], [205, 190, 235]),
            Self::Constellation => bars!(Point, 0.45, 1.6, [90, 130, 240], [160, 190, 255], [220, 230, 255]),
            Self::Aurora => bars!(Round, 1.0, 2.0, [30, 220, 130], [25, 205, 185], [95, 140, 235]),
            Self::Sakura => bars!(Round, 0.8, 1.0, [240, 120, 165], [250, 165, 195], [205, 150, 215]),
            Self::SakuraDusk => bars!(Round, 0.8, 1.2, [245, 105, 160], [205, 100, 205], [135, 105, 225]),
            Self::PalmBeach => bars!(Round, 1.0, 1.0, [245, 165, 50], [250, 200, 100], [225, 130, 85]),
            Self::OceanSunset => bars!(Round, 1.0, 1.3, [240, 95, 35], [250, 150, 45], [235, 110, 130]),
            Self::Sky => bars!(Round, 1.0, 1.2, [245, 140, 95], [235, 125, 160], [120, 130, 220]),
            Self::SnowyMountains => bars!(Point, 0.9, 0.7, [135, 165, 200], [185, 205, 225], [225, 235, 245]),
            Self::MistyPines => bars!(Point, 0.9, 0.6, [95, 125, 100], [150, 160, 125], [215, 190, 130]),
            Self::AboveClouds => bars!(Round, 1.0, 1.5, [75, 105, 195], [140, 165, 220], [210, 220, 240]),
            Self::RainyCity => bars!(Flat, 0.4, 0.8, [95, 120, 150], [125, 145, 170], [155, 170, 195]),
            Self::Fireflies => bars!(Round, 0.55, 2.0, [150, 190, 55], [215, 215, 80], [250, 190, 85]),
        }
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
    /// Whether it is a painted scene.
    pub fn is_picture(self) -> bool {
        plates::plate(self).is_some()
    }
    /// What the Amount setting changes in it, if anything.
    pub fn amount_of(self) -> Option<&'static str> {
        Some(match self {
            Self::Sakura | Self::SakuraDusk => "How many petals fall.",
            Self::SnowyMountains => "How much it snows, and how thick the cloud is.",
            Self::RainyCity => "How hard it rains, and how thick the fog is.",
            Self::Fireflies => "How many fireflies there are, and how thick the mist is.",
            Self::MistyPines => "How thick the mist is.",
            Self::StarryNight | Self::Aurora => "How many stars twinkle.",
            Self::AboveClouds => "How many stars twinkle, and how thick the haze is.",
            Self::Constellation => "How many stars the lines join.",
            Self::PalmBeach | Self::OceanSunset => "How much the water sparkles.",
            _ => return None,
        })
    }
}

/// How much detail the live backgrounds draw: fewer stars, petals, fronds
/// and smoother glows cost less CPU and GPU.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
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
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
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

/// What the colour at the top of every page comes from.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum TopColour {
    #[default]
    Song,
    Picture,
    None,
}

impl TopColour {
    pub const ALL: [Self; 3] = [Self::Song, Self::Picture, Self::None];
    pub fn name(self) -> &'static str {
        match self {
            Self::Song => "From the song",
            Self::Picture => "From the picture",
            Self::None => "None",
        }
    }
}

/// How the listener wants the backgrounds, as the settings have it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Look {
    /// Where the cover gradient spreads from.
    pub from: GradientFrom,
    pub fps: u32,
    pub quality: Quality,
    /// All in percent. Movement at 0 stands still.
    pub dim: u32,
    pub speed: u32,
    pub amount: u32,
    pub mouse: u32,
    pub tint: u32,
}

impl Default for Look {
    fn default() -> Self {
        Self {
            from: GradientFrom::TopRight,
            fps: 30,
            quality: Quality::Medium,
            dim: 0,
            speed: 100,
            amount: 100,
            mouse: 100,
            tint: 0,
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

/// The colour at the top of each page over a live backdrop. One rule for all
/// of them: the song's colour, so that a song looks the same over every
/// scene; or the sky of the picture, the same for scenes that share one; or
/// none. The cursor's light has no picture and keeps the song's.
pub fn header_tint(ctx: &egui::Context, backdrop: Backdrop, choice: TopColour, colours: Colours) -> Option<Color32> {
    if !backdrop.animated() {
        return None;
    }
    let colour = match (choice, plates::plate(backdrop)) {
        (TopColour::None, _) => return None,
        (TopColour::Picture, Some(plate)) => plates::top_colour(ctx, plate),
        _ => colours.main,
    };
    let [r, g, b, _] = colour.to_srgba_unmultiplied();
    Some(Color32::from_rgba_unmultiplied(r, g, b, HEADER))
}

/// How strong the colour at the top of a page is, of 255.
const HEADER: u8 = 0x60;

/// That colour, fading out down `rect`: slowly at first and at the end, so
/// that no line shows where it stops.
pub fn header_wash(ui: &egui::Ui, rect: Rect, top: Color32) {
    const ROWS: usize = 10;
    let stops: [(f32, Color32); ROWS + 1] = std::array::from_fn(|row| {
        let down = row as f32 / ROWS as f32;
        (down, top.gamma_multiply((1.0 - smooth(down)) * (1.0 - 0.35 * down)))
    });
    let mut mesh = Mesh::default();
    vertical(&mut mesh, rect, &stops);
    ui.painter().add(Shape::mesh(mesh));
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
pub fn paint(ui: &egui::Ui, rect: Rect, backdrop: Backdrop, colours: Colours, look: Look) {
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
    let ready = match plates::plate(backdrop) {
        Some(plate) => plates::ready(ctx, plate, look.quality),
        None => {
            plates::release(ctx);
            None
        }
    };
    let mouse = look.mouse.min(200) as f32 / 100.0;
    // Standing still costs nothing, but for the mouse while it is followed.
    let still = look.speed == 0 && plates::settled(ctx, rect, pointer, mouse);
    let slow = plates::slow(backdrop, clock(ctx, None));
    let every = frame_interval(backdrop, look.fps, focused, minimized, slow).filter(|_| !still);
    let (tick, at) = every.map_or((0, time), |every| step(time, every));
    let picture = Picture {
        backdrop,
        colours,
        look,
        rect,
        texture: ready.as_ref().map(|ready| ready.picture.id()),
        tick,
    };
    let id = egui::Id::unique("backdrop-picture");
    let held = ctx.data(|data| data.get_temp::<Kept>(id));
    let kept = match held {
        Some(kept) if kept.of == picture => kept,
        _ => {
            let (lean, cursor) = if backdrop.animated() {
                plates::follow(ctx, rect, pointer, mouse, at)
            } else {
                Default::default()
            };
            let t = clock(ctx, Some((at, look.speed)));
            let extra = ready.as_ref().and_then(|ready| ready.extra.as_ref()).map(|extra| extra.id());
            let stars = ready.as_ref().map_or(&[][..], |ready| &ready.stars);
            let meshes = draw(ctx, picture, extra, stars, t, lean, cursor);
            let kept = Kept { of: picture, meshes: meshes.map(std::sync::Arc::new) };
            ctx.data_mut(|data| data.insert_temp(id, kept.clone()));
            kept
        }
    };
    for mesh in kept.meshes {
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

/// The scenes' own time, which runs as fast as the movement setting says.
/// It only ever runs on: changing the speed, or coming back to a window that
/// was covered, moves nothing to another place. `to` is the time now and the
/// speed in percent; none only reads the clock.
fn clock(ctx: &egui::Context, to: Option<(f64, u32)>) -> f32 {
    let id = egui::Id::unique("backdrop-clock");
    // It starts well in, so that no scene opens on its first moment.
    let (last, own) = ctx.data(|data| data.get_temp::<(f64, f64)>(id)).unwrap_or((f64::MAX, 100.0));
    let Some((now, speed)) = to else { return own as f32 };
    let own = own + (now - last).clamp(0.0, 0.25) * f64::from(speed.min(200)) / 100.0;
    ctx.data_mut(|data| data.insert_temp(id, (now, own)));
    own as f32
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
fn frame_interval(
    backdrop: Backdrop,
    fps: u32,
    focused: bool,
    minimized: bool,
    slow: bool,
) -> Option<std::time::Duration> {
    if !backdrop.animated() || minimized {
        return None;
    }
    let fps = fps.clamp(5, 60) as f32;
    let fps = if slow { (fps / 2.0).max(5.0) } else { fps };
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

// --- the picture --------------------------------------------------------------

/// Everything a finished picture depends on.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Picture {
    backdrop: Backdrop,
    colours: Colours,
    look: Look,
    rect: Rect,
    /// The scene's picture, once it has been read.
    texture: Option<egui::TextureId>,
    /// Which step of the animation this is; still pictures stay at 0.
    tick: i64,
}

/// A finished picture, shown again until what it depends on changes. Holding
/// it lets the scene be worked out only as often as the Background FPS
/// setting says, however often the rest of the window redraws (the player
/// bar's visualizer asks for 60).
#[derive(Clone)]
struct Kept {
    of: Picture,
    meshes: [std::sync::Arc<Mesh>; 3],
}

/// Works a picture out, bottom layer first.
fn draw(
    ctx: &egui::Context,
    picture: Picture,
    extra: Option<egui::TextureId>,
    stars: &[plates::Star],
    t: f32,
    lean: Vec2,
    cursor: drift::Cursor,
) -> [Mesh; 3] {
    let Picture { backdrop, colours, look, rect, .. } = picture;
    DETAIL.with(|detail| detail.set(look.quality.factor()));
    if let Some(texture) = picture.texture {
        let view = motion::View::new(rect, lean);
        return plates::scene(
            backdrop,
            &plates::Set { view, t, cursor, colours, look, picture: texture, extra, stars },
        );
    }
    let mut mesh = Mesh::default();
    match backdrop {
        Backdrop::Plain => fill(&mut mesh, rect, colours.window),
        Backdrop::Gradient => mesh = gradient(ctx, rect, look.from, colours),
        Backdrop::AlbumCover => album_cover(&mut mesh, rect, colours),
        Backdrop::CursorLight => mesh = cursor_light(ctx, rect, t, cursor, colours),
        // A picture still being read.
        _ => fill(&mut mesh, rect, rgb(plates::plate(backdrop).map_or(0, |plate| plate.tone))),
    }
    let mut over = Mesh::default();
    if look.dim > 0 {
        let alpha = look.dim.min(80) as f32 / 100.0 * 255.0;
        fill(&mut over, rect, Color32::from_black_alpha(alpha as u8));
    }
    [mesh, over, Mesh::default()]
}

/// Where a still is kept. Settings can show one background many times over at
/// once, by where its colour comes from and with the Dynamic theme or without
/// it: each has its own place, or they would push each other out every frame.
fn preview_id(backdrop: Backdrop, from: GradientFrom, whole: bool, full: Rect) -> egui::Id {
    egui::Id::unique(("backdrop-preview", backdrop.name(), from.name(), whole, full.height() as u32))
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
        colours,
        look: Look { from, quality: Quality::Low, ..Look::default() },
        rect: full,
        texture: plates::plate(backdrop).and_then(|plate| plates::thumb(ui.ctx(), plate)),
        tick: 0,
    };
    let id = preview_id(backdrop, from, colours.whole, full);
    let held = ui.data(|data| data.get_temp::<Kept>(id));
    let still = match held {
        Some(kept) if kept.of == picture => kept,
        _ => {
            let near = if backdrop == Backdrop::Constellation { 1.0 } else { 0.0 };
            let cursor = drift::Cursor { at: full.center(), near };
            let meshes = draw(ui.ctx(), picture, None, &[], 4.6, Vec2::ZERO, cursor);
            let kept = Kept { of: picture, meshes: meshes.map(std::sync::Arc::new) };
            ui.data_mut(|data| data.insert_temp(id, kept.clone()));
            kept
        }
    };
    let scale = rect.width() / full.width();
    let painter = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
    for mesh in still.meshes.iter().filter(|mesh| !mesh.is_empty()) {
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

/// A tile of near-white specks, one to a point. Multiplied into a wide
/// gradient it breaks up the steps between one shade and the next, which
/// would otherwise show as rings. Made once and kept.
fn grain(ctx: &egui::Context) -> egui::TextureId {
    let id = egui::Id::unique("backdrop-grain");
    if let Some(handle) = ctx.data(|data| data.get_temp::<egui::TextureHandle>(id)) {
        return handle.id();
    }
    let handle = ctx.load_texture("backdrop-grain", grain_tile(), egui::TextureOptions::NEAREST_REPEAT);
    let texture = handle.id();
    ctx.data_mut(|data| data.insert_temp(id, handle));
    texture
}

const GRAIN: u32 = 128;

fn grain_tile() -> egui::ColorImage {
    let specks = (0..GRAIN * GRAIN).map(|i| Color32::from_gray(255 - (rand(i, 90) * 7.0) as u8)).collect();
    egui::ColorImage::new([GRAIN as usize; 2], specks)
}

/// `rect` coloured by `at`, which is asked at the corners of a grid; the
/// graphics card blends between them. One opaque layer, however many lights
/// shine on it.
fn shaded(ctx: &egui::Context, rect: Rect, at: impl Fn(Pos2) -> [f32; 3]) -> Mesh {
    let (columns, rows) = (scaled(40).max(24), scaled(26).max(16));
    let mut mesh = Mesh::with_texture(grain(ctx));
    for row in 0..=rows {
        for column in 0..=columns {
            let pos = rect.min + vec2(column as f32 / columns as f32, row as f32 / rows as f32) * rect.size();
            let [r, g, b] = at(pos).map(|channel| channel.round().clamp(0.0, 255.0) as u8);
            mesh.vertices.push(egui::epaint::Vertex {
                pos,
                uv: ((pos - rect.min) / GRAIN as f32).to_pos2(),
                color: Color32::from_rgb(r, g, b),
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

fn channels(colour: Color32) -> [f32; 3] {
    let [r, g, b, _] = colour.to_array();
    [r, g, b].map(f32::from)
}

fn mix(a: [f32; 3], b: [f32; 3], much: f32) -> [f32; 3] {
    std::array::from_fn(|k| a[k] + (b[k] - a[k]) * much)
}

/// How bright `colour` is to the eye, as contrast is reckoned from.
fn luminance(colour: [f32; 3]) -> f32 {
    let [r, g, b] = colour.map(|channel| {
        let c = channel / 255.0;
        if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
    });
    0.2126 * r + 0.7152 * g + 0.0722 * b
}

fn contrast(a: [f32; 3], b: [f32; 3]) -> f32 {
    let (a, b) = (luminance(a) + 0.05, luminance(b) + 0.05);
    a.max(b) / a.min(b)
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

// --- the backdrops ---------------------------------------------------------

/// The least contrast text has with the brightest place of a gradient.
const READABLE: f32 = 4.7;

/// `colour` moved away from the text's shade until that can be read on it.
fn readable(colour: [f32; 3], text: [f32; 3]) -> [f32; 3] {
    let away = if luminance(text) > 0.3 { [0.0; 3] } else { [255.0; 3] };
    let mut out = colour;
    for step in 1..=40 {
        if contrast(out, text) >= READABLE {
            break;
        }
        out = mix(colour, away, step as f32 / 40.0);
    }
    out
}

/// The cover gradient under the Dynamic theme: the cover's colour over the
/// whole window, every corner brighter than the middle, and the side chosen
/// the brightest.
fn whole_gradient(ctx: &egui::Context, rect: Rect, from: GradientFrom, colours: Colours) -> Mesh {
    use GradientFrom::{Bottom, BottomLeft, BottomRight, Top, TopLeft, TopRight};
    let text = channels(colours.text);
    let dark = luminance(text) > 0.3;
    let lift = |colour: Color32, chosen: bool| {
        // Brighter, but for a light theme paler, and never past reading.
        let white = if chosen { 0.16 } else { 0.03 };
        let mut colour = mix(channels(colour), [255.0; 3], if dark { white } else { white * 2.0 });
        // A nearly black cover still lights its corners.
        while dark && luminance(colour) < 0.045 {
            colour = mix(colour, [255.0; 3], 0.03);
        }
        readable(colour, text)
    };
    let corners = [
        (rect.left_top(), colours.main, matches!(from, TopLeft | Top)),
        (rect.right_top(), colours.second, matches!(from, TopRight | Top)),
        (rect.right_bottom(), colours.main, matches!(from, BottomRight | Bottom)),
        (rect.left_bottom(), colours.second, matches!(from, BottomLeft | Bottom)),
    ]
    .map(|(at, colour, chosen)| (at, lift(colour, chosen), if chosen { 0.60 } else { 0.42 }));
    let light = |at: Pos2, middle: [f32; 3]| {
        // Every corner's light where it falls, none of it ending anywhere.
        let lights = corners.map(|(corner, colour, reach)| {
            let far = ((at - corner) / rect.size()).length() / reach;
            (colour, (-far * far * 1.5).exp())
        });
        let all: f32 = lights.iter().map(|(_, light)| light).sum();
        let mut lit = [0.0; 3];
        for (colour, light) in lights {
            for k in 0..3 {
                lit[k] += colour[k] * light / all.max(1e-6);
            }
        }
        mix(middle, lit, all.min(1.0))
    };
    let mut middle = mix(channels(colours.window), readable(channels(colours.main), text), 0.46);
    if dark {
        // Nor is the middle of a dark cover black.
        for _ in 0..40 {
            if luminance(light(rect.center(), middle)) >= 0.015 {
                break;
            }
            middle = mix(middle, [255.0; 3], 0.01);
        }
        // One of the cover's colours can be far lighter than the other. The
        // middle stays under the dimmest corner, whichever that is.
        let dimmest = corners.iter().map(|(_, colour, _)| luminance(*colour)).fold(f32::MAX, f32::min);
        for _ in 0..40 {
            if luminance(light(rect.center(), middle)) * 1.6 <= dimmest {
                break;
            }
            middle = mix(middle, [0.0; 3], 0.05);
        }
    }
    shaded(ctx, rect, |at| light(at, middle))
}

fn gradient(ctx: &egui::Context, rect: Rect, from: GradientFrom, colours: Colours) -> Mesh {
    if colours.whole {
        return whole_gradient(ctx, rect, from, colours);
    }
    let (w, h) = (rect.width(), rect.height());
    let reach = rect.size().length();
    let (big, small) = (Vec2::splat(reach * 0.72), Vec2::splat(reach * 0.42));
    let edge = |x: f32, y: f32| pos2(rect.left() + w * x, rect.top() + h * y);
    let wide = (vec2(w * 0.65, h * 0.8), vec2(w * 0.5, h * 0.62));
    let (main_at, second_at, (main_r, second_r)) = match from {
        GradientFrom::TopLeft => (edge(0.0, 0.0), edge(0.62, 0.0), (big, small)),
        GradientFrom::TopRight => (edge(1.0, 0.0), edge(0.38, 0.0), (big, small)),
        GradientFrom::Top => (edge(0.3, 0.0), edge(0.75, 0.0), wide),
        GradientFrom::Bottom => (edge(0.3, 1.0), edge(0.75, 1.0), wide),
        GradientFrom::BottomLeft => (edge(0.0, 1.0), edge(0.62, 1.0), (big, small)),
        GradientFrom::BottomRight => (edge(1.0, 1.0), edge(0.38, 1.0), (big, small)),
    };
    let [window, main, second] = [colours.window, colours.main, colours.second].map(channels);
    shaded(ctx, rect, |at| {
        let under = mix(window, second, 0.75 * falloff(at, second_at, second_r));
        mix(under, main, 0.95 * falloff(at, main_at, main_r))
    })
}

/// How much of a light at `from`, reaching `reach`, falls at `at`: all of it
/// in the middle, and none, without an edge, at its rim.
fn falloff(at: Pos2, from: Pos2, reach: Vec2) -> f32 {
    let fade = 1.0 - smooth(((at - from) / reach).length());
    fade * fade
}

/// The song's colours as a light behind the page. It follows the mouse; with
/// none it wanders slowly about the middle.
fn cursor_light(ctx: &egui::Context, rect: Rect, t: f32, cursor: drift::Cursor, colours: Colours) -> Mesh {
    let roam = rect.center()
        + vec2(
            ((t * 0.21).sin() + 0.35 * (t * 0.13 + 1.0).sin()) * rect.width() * 0.22,
            ((t * 0.17).cos() + 0.35 * (t * 0.29).sin()) * rect.height() * 0.18,
        );
    let at = roam + (cursor.at - roam) * smooth(cursor.near.min(1.0));
    let small = rect.width().min(rect.height());
    // It breathes a little.
    let breath = 1.0 + 0.05 * (t * 0.37).sin();
    let [window, main, second] = [colours.window, colours.main, colours.second].map(channels);
    // At its lightest it can still be read on, and so can all the rest.
    let text = channels(colours.text);
    let (main, second) = (readable(main, text), readable(second, text));
    let middle = readable(mix(main, [255.0; 3], 0.07), text);
    shaded(ctx, rect, |pos| {
        let corner = falloff(pos, rect.right_bottom(), Vec2::splat(small * 1.1));
        let far = falloff(pos, rect.left_top(), Vec2::splat(small * 0.9));
        let wide = falloff(pos, at, Vec2::splat(small * 0.85 * breath));
        let close = falloff(pos, at, Vec2::splat(small * 0.40 * breath));
        let under = mix(mix(window, second, 0.50 * corner), main, 0.16 * far);
        mix(mix(under, main, 0.85 * wide), middle, close)
    })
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
                paint(ui, rect, backdrop, colours(), Look::default());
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
            let front = frame_interval(backdrop, 30, true, false, false);
            assert_eq!(front.is_some(), backdrop.animated(), "{backdrop:?}");
            assert_eq!(frame_interval(backdrop, 30, true, true, false), None, "minimized {backdrop:?}");
            if let (Some(front), Some(behind)) = (front, frame_interval(backdrop, 30, false, false, false)) {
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
            paint(ui, rect, Backdrop::Gradient, colours(), Look::default());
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
        let every = |fps, focused| frame_interval(Backdrop::Sakura, fps, focused, false, false).unwrap();
        assert_eq!(every(20, true), Duration::from_secs_f32(1.0 / 20.0));
        assert_eq!(every(20, false), Duration::from_secs_f32(1.0 / 10.0));
        assert_eq!(every(1, true), Duration::from_secs_f32(1.0 / 5.0), "never below 5 fps");
        assert_eq!(every(240, true), Duration::from_secs_f32(1.0 / 60.0), "never above 60 fps");
        assert_eq!(frame_interval(Backdrop::AlbumCover, 60, true, false, false), None);
        assert_eq!(
            frame_interval(Backdrop::Sky, 30, true, false, plates::slow(Backdrop::Sky, 0.0)),
            Some(Duration::from_secs_f32(1.0 / 15.0)),
            "drifting scenes run at half"
        );
        assert!(!plates::slow(Backdrop::Sakura, 0.0));
    }

    #[test]
    fn lower_quality_draws_less() {
        let ctx = egui::Context::default();
        let rect = Rect::from_min_size(Pos2::ZERO, vec2(1400.0, 850.0));
        for backdrop in Backdrop::ALL.into_iter().filter(|b| b.is_picture()) {
            let count = |quality: Quality| {
                let picture = Picture {
                    backdrop,
                    colours: colours(),
                    look: Look { quality, ..Look::default() },
                    rect,
                    texture: Some(egui::TextureId::User(1)),
                    tick: 0,
                };
                let meshes = draw(&ctx, picture, Some(egui::TextureId::User(2)), &[], 100.0, Vec2::ZERO, drift::Cursor::default());
                meshes.iter().map(|mesh| mesh.indices.len()).sum::<usize>() / 3
            };
            let (low, medium, high) = (count(Quality::Low), count(Quality::Medium), count(Quality::High));
            assert!(low < medium && medium < high, "{backdrop:?} {low} {medium} {high}");
            assert!(high < 9_000, "{backdrop:?} {high} triangles");
        }
        assert_eq!(Quality::default(), Quality::Medium);
    }

    #[test]
    fn the_amount_sets_how_much_there_is() {
        let ctx = egui::Context::default();
        let rect = Rect::from_min_size(Pos2::ZERO, vec2(1400.0, 850.0));
        for backdrop in Backdrop::ALL.into_iter().filter(|b| b.amount_of().is_some()) {
            let count = |amount: u32| {
                let picture = Picture {
                    backdrop,
                    colours: colours(),
                    look: Look { amount, ..Look::default() },
                    rect,
                    texture: Some(egui::TextureId::User(1)),
                    tick: 0,
                };
                let cursor = drift::Cursor { at: rect.center(), near: 1.0 };
                let meshes = draw(&ctx, picture, Some(egui::TextureId::User(2)), &[], 100.0, Vec2::ZERO, cursor);
                meshes.iter().flat_map(|mesh| &mesh.vertices).map(|v| u64::from(v.color.a()) + u64::from(v.color.g())).sum::<u64>()
            };
            assert!(count(0) < count(100) && count(100) < count(200), "{backdrop:?}");
        }
    }

    /// Whatever the cover, the window is coloured to its corners, those are
    /// brighter than the middle, and the text can be read everywhere.
    #[test]
    fn the_dynamic_gradient_is_bright_in_the_corners_and_readable() {
        let ctx = egui::Context::default();
        let rect = Rect::from_min_size(Pos2::ZERO, vec2(1400.0, 850.0));
        let covers = [0x8c1420, 0x142c8c, 0x91790a, 0x4c4c4e, 0x1c1424, 0x0a8c4a, 0xd0d0d0];
        for (window, text) in [(0x121216, 0xffffff), (0x140a0c, 0xf4e8ea), (0xf6f2f2, 0x201818)] {
            for main in covers {
                for from in GradientFrom::ALL {
                    let colours = Colours {
                        window: rgb(window),
                        text: rgb(text),
                        main: rgb(main),
                        second: rgb(covers[(main as usize) % covers.len()]),
                        whole: true,
                        ..colours()
                    };
                    let mesh = whole_gradient(&ctx, rect, from, colours);
                    let words = channels(rgb(text));
                    for vertex in &mesh.vertices {
                        let much = contrast(channels(vertex.color), words);
                        assert!(much >= 4.5, "{main:06x} on {window:06x}: {much}");
                    }
                    // Every corner is clearly brighter than the middle, and
                    // the middle is no black.
                    if luminance(words) > 0.3 {
                        let near = |at: Pos2| {
                            let nearest = mesh.vertices.iter().min_by(|a, b| a.pos.distance(at).total_cmp(&b.pos.distance(at)));
                            luminance(channels(nearest.unwrap().color))
                        };
                        let middle = near(rect.center());
                        assert!(middle > 0.012, "{main:06x} {middle}");
                        for corner in [rect.left_top(), rect.right_top(), rect.left_bottom(), rect.right_bottom()] {
                            assert!(near(corner) > middle * 1.4, "{main:06x} {from:?} {} {middle}", near(corner));
                        }
                    }
                }
            }
        }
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
                    paint(ui, rect, Backdrop::CursorLight, colours(), Look { fps: 20, ..Look::default() });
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
                paint(ui, rect, Backdrop::CursorLight, colours(), Look { fps: 20, ..Look::default() });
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
                paint(ui, rect, Backdrop::CursorLight, colours(), Look { fps: 10, dim, ..Look::default() });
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

    /// The Appearance page shows every cover gradient at once, and none is
    /// worked out again while it is open.
    #[test]
    fn each_still_has_its_own_place() {
        let ctx = egui::Context::default();
        let rect = Rect::from_min_size(Pos2::ZERO, vec2(160.0, 90.0));
        let cards: Vec<(GradientFrom, bool)> =
            GradientFrom::ALL.into_iter().map(|from| (from, false)).chain([(GradientFrom::TopRight, true)]).collect();
        let shown = || {
            let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
                for (from, whole) in &cards {
                    preview(ui, rect, Backdrop::Gradient, *from, Colours { whole: *whole, ..colours() });
                }
            });
            output.textures_delta.clear();
            let full = Rect::from_min_size(Pos2::ZERO, vec2(1120.0, 630.0));
            cards
                .iter()
                .map(|(from, whole)| {
                    let id = preview_id(Backdrop::Gradient, *from, *whole, full);
                    ctx.data(|data| data.get_temp::<Kept>(id)).expect("a kept still").meshes[0].clone()
                })
                .collect::<Vec<_>>()
        };
        let (first, again) = (shown(), shown());
        assert!(first.iter().zip(&again).all(|(a, b)| std::sync::Arc::ptr_eq(a, b)));
    }

    /// At no speed it stands still, asks for no frames of its own and keeps
    /// its picture; changing the speed moves nothing to another place.
    #[test]
    fn at_no_speed_a_background_stands_still() {
        let ctx = egui::Context::default();
        let asked = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let seen = asked.clone();
        ctx.set_request_repaint_callback(move |info| seen.lock().unwrap().push(info.delay));
        let shown = |time: f64, speed: u32| {
            let input = egui::RawInput { time: Some(time), ..Default::default() };
            let mut output = ctx.run_ui(input, |ui| {
                let rect = Rect::from_min_size(Pos2::ZERO, vec2(1200.0, 800.0));
                paint(ui, rect, Backdrop::CursorLight, colours(), Look { speed, ..Look::default() });
            });
            output.textures_delta.clear();
            let mesh = output.shapes.iter().find_map(|shape| match &shape.shape {
                Shape::Mesh(mesh) => Some(mesh.clone()),
                _ => None,
            });
            mesh.expect("a picture")
        };
        for step in 0..40 {
            shown(1.0 + f64::from(step) * 0.05, 0);
        }
        asked.lock().unwrap().clear();
        let first = shown(3.2, 0);
        assert!(std::sync::Arc::ptr_eq(&first, &shown(4.7, 0)));
        assert!(asked.lock().unwrap().is_empty(), "{:?}", asked.lock().unwrap());
        // Sixty minutes on and the speed up again: it goes on from there.
        let next = shown(3600.0, 100);
        let moved = first
            .vertices
            .iter()
            .zip(&next.vertices)
            .map(|(a, b)| a.color.r().abs_diff(b.color.r()))
            .max()
            .unwrap();
        assert!(moved < 12, "it jumped: {moved}");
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
    fn a_choice_the_file_does_not_know_is_the_default_one() {
        for (text, backdrop) in [("\"sakura\"", Backdrop::Sakura), ("\"volcano\"", Backdrop::Plain), ("7", Backdrop::Plain), ("null", Backdrop::Plain)] {
            assert_eq!(serde_json::from_str::<Backdrop>(text).unwrap(), backdrop, "{text}");
        }
        assert_eq!(serde_json::from_str::<Quality>("\"ultra\"").unwrap(), Quality::Medium);
        assert_eq!(serde_json::from_str::<GradientFrom>("\"middle\"").unwrap(), GradientFrom::TopRight);
        assert_eq!(serde_json::from_str::<TopColour>("[]").unwrap(), TopColour::Song);
        for choice in TopColour::ALL {
            let text = serde_json::to_string(&choice).unwrap();
            assert_eq!(serde_json::from_str::<TopColour>(&text).unwrap(), choice);
        }
        for backdrop in Backdrop::ALL {
            let text = serde_json::to_string(&backdrop).unwrap();
            assert_eq!(serde_json::from_str::<Backdrop>(&text).unwrap(), backdrop);
        }
    }

    /// One song, one colour at the top, over every live background; one
    /// picture, one colour, whichever scene shows it.
    #[test]
    fn the_top_colour_follows_one_rule() {
        let ctx = egui::Context::default();
        let song = header_tint(&ctx, Backdrop::StarryNight, TopColour::Song, colours());
        assert!(song.is_some());
        let mut other = colours();
        other.main = rgb(0xffee00);
        for backdrop in Backdrop::ALL {
            let tint = |choice, colours| header_tint(&ctx, backdrop, choice, colours);
            assert_eq!(tint(TopColour::Song, colours()), song.filter(|_| backdrop.animated()), "{backdrop:?}");
            assert_eq!(tint(TopColour::None, colours()), None);
            if backdrop.is_picture() {
                let own = tint(TopColour::Picture, colours());
                assert!(own.is_some());
                assert_eq!(own, tint(TopColour::Picture, other), "{backdrop:?} took the song's");
            }
        }
        let picture = |backdrop| header_tint(&ctx, backdrop, TopColour::Picture, colours());
        assert_eq!(picture(Backdrop::StarryNight), picture(Backdrop::Constellation));
        assert_ne!(picture(Backdrop::StarryNight), picture(Backdrop::Sakura));
    }

    #[test]
    fn panels_turn_see_through_only_over_a_backdrop() {
        let panel = rgb(0x202020);
        assert_eq!(panel_fill(panel, false), panel);
        assert!(panel_fill(panel, true).a() < 255);
    }
}
