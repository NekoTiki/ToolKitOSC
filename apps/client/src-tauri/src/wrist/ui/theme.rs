//! The panel's look, in one place: the app's dark Aurora colors with your primary and secondary,
//! and the sizes everything is laid out with. Everything is big: it's poked with a controller tip
//! or hit with a laser.
use egui::{Color32, FontData, FontDefinitions, FontFamily};

use crate::wrist::protocol;

pub struct Theme {
    pub base: Color32,
    pub glass: f32,
    pub well: Color32,
    pub line: Color32,
    pub raised: Color32,
    pub sheen: [Color32; 2],
    pub fg: Color32,
    pub muted: Color32,
    /// On states, the current page.
    pub primary: Color32,
    /// Levels.
    pub secondary: Color32,
    /// Touch is driving a toy.
    pub hot: Color32,
    pub ok: Color32,
    pub stop: Color32
}

fn white(alpha: u8) -> Color32 {
    Color32::from_rgba_premultiplied(alpha, alpha, alpha, alpha)
}

impl Theme {
    pub fn new(colors: &protocol::Theme) -> Self {
        let rgb = |[r, g, b]: [u8; 3]| Color32::from_rgb(r, g, b);
        Self {
            base: Color32::from_rgb(10, 13, 24),
            glass: protocol::State::default().panel.opacity,
            well: Color32::from_black_alpha(110),
            line: white(28),
            raised: white(26),
            sheen: [white(34), white(5)],
            fg: Color32::from_rgb(0xee, 0xf0, 0xf7),
            muted: Color32::from_rgb(0xb4, 0xba, 0xcb),
            primary: rgb(colors.primary),
            secondary: rgb(colors.secondary),
            hot: Color32::from_rgb(0xfb, 0xbf, 0x24),
            ok: Color32::from_rgb(0x4a, 0xde, 0x80),
            stop: Color32::from_rgb(0xf4, 0x3f, 0x5e)
        }
    }
}

impl Default for Theme {
    fn default() -> Self {
        Self::new(&protocol::Theme::default())
    }
}

pub const SLOT_INK: Color32 = Color32::from_rgb(0x04, 0x21, 0x1f);

const RAINBOW: [Color32; 8] = [
    Color32::from_rgb(0xff, 0x6b, 0x6b),
    Color32::from_rgb(0xff, 0x9f, 0x43),
    Color32::from_rgb(0xff, 0xd9, 0x3d),
    Color32::from_rgb(0x6b, 0xdc, 0x6b),
    Color32::from_rgb(0x2d, 0xd4, 0xbf),
    Color32::from_rgb(0x54, 0xa8, 0xff),
    Color32::from_rgb(0xa7, 0x8b, 0xfa),
    Color32::from_rgb(0xff, 0x7a, 0xc6)
];

pub fn slot_color(n: u32) -> Color32 {
    RAINBOW[n.saturating_sub(1) as usize % RAINBOW.len()]
}

pub const BOLD: &str = "bold";
pub const ICONS: &str = "icons";

pub mod icon {
    pub const USERS: &str = "\u{e1a4}";
    pub const CONTROLS: &str = "\u{e0ff}";
    pub const DEVICES: &str = "\u{e057}";
    pub const ACTIVITY: &str = "\u{e038}";
    pub const OVERLAY: &str = "\u{e29a}";
    pub const BACK: &str = "\u{e06e}";
    pub const NEXT: &str = "\u{e06f}";
    pub const LOCK: &str = "\u{e10b}";
    pub const SHOCK: &str = "\u{e1b4}";
    pub const PROFILE: &str = "\u{e342}";
    pub const CONTROLLER: &str = "\u{e0df}";
    pub const TOY: &str = "\u{e223}";
    pub const TRACKER: &str = "\u{e345}";
    pub const PIN: &str = "\u{e111}";
    pub const FRIEND: &str = "\u{e1a0}";
    pub const WEBSITE: &str = "\u{e0e8}";
    pub const APP: &str = "\u{e11d}";
    pub const AVATARS: &str = "\u{e1ca}";
    pub const FOLDER: &str = "\u{e0d7}";
    #[cfg(test)]
    pub const ALL: [&str; 19] = [USERS, CONTROLS, DEVICES, ACTIVITY, OVERLAY, BACK, NEXT, LOCK, SHOCK, PROFILE, CONTROLLER, TOY, TRACKER, PIN, FRIEND, WEBSITE, APP, AVATARS, FOLDER];
}

pub fn fonts() -> FontDefinitions {
    let mut fonts = FontDefinitions::default();
    let files: [(&str, &'static [u8]); 3] = [
        ("outfit", include_bytes!("../../../fonts/Outfit-Medium.ttf")),
        ("outfit-semibold", include_bytes!("../../../fonts/Outfit-SemiBold.ttf")),
        ("lucide", include_bytes!("../../../fonts/lucide-subset.ttf"))
    ];
    for (name, bytes) in files {
        fonts.font_data.insert(name.into(), FontData::from_static(bytes).into());
    }
    let fallback = fonts.families[&FontFamily::Proportional].clone();
    let with_fallback = |first: &str| std::iter::once(first.to_owned()).chain(fallback.iter().cloned()).collect::<Vec<_>>();
    let (regular, bold) = (with_fallback("outfit"), with_fallback("outfit-semibold"));
    fonts.families.insert(FontFamily::Proportional, regular);
    fonts.families.insert(FontFamily::Name(BOLD.into()), bold);
    fonts.families.insert(FontFamily::Name(ICONS.into()), vec!["lucide".into()]);
    fonts
}

pub const PANE: egui::Vec2 = egui::Vec2::new(560.0, 388.0);
pub const SPACE: f32 = 10.0;
pub const BAR_HEIGHT: f32 = 68.0;
pub const STRIP_HEIGHT: f32 = 64.0;
/// The panel's layout size in points, all three panes; it's drawn at a multiple of it.
pub const SIZE: egui::Vec2 = egui::Vec2::new(PANE.x, PANE.y + BAR_HEIGHT + STRIP_HEIGHT + 2.0 * SPACE);
/// Around the page, inside its pane.
pub const MARGIN: f32 = 16.0;
/// Between the blocks of a page.
pub const GAP: f32 = 8.0;
/// Between the rows of a list.
pub const LIST_GAP: f32 = 6.0;

pub const HEADER_HEIGHT: f32 = 42.0;
/// A row with a title and a line under it.
pub const ROW_HEIGHT: f32 = 56.0;
/// A row with one line.
pub const LINE_HEIGHT: f32 = 44.0;
pub const FADER_HEIGHT: f32 = 76.0;

pub const PANE_ROUND: f32 = 26.0;
pub const TILE_ROUND: f32 = 18.0;
pub const PILL: f32 = 255.0;

pub const TITLE: f32 = 21.0;
pub const TEXT: f32 = 15.0;
pub const SMALL: f32 = 12.5;
