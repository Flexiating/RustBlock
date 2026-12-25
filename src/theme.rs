//! Every colour, from the site's `src/index.css`. If the two differ, the site is right. Only the
//! colours of the toolbar are our own.

use floem::prelude::Color;
use rustblock_core::highlight::Kind;

pub struct Palette {
    pub background: Color,
    pub foreground: Color,
    pub surface: Color,
    pub surface_2: Color,
    pub sidebar: Color,
    /// Behind the toolbar, the heads of panes and the status bar.
    pub bar: Color,
    pub border: Color,
    pub muted: Color,
    pub primary: Color,
    pub on_primary: Color,
    pub success: Color,
    pub warning: Color,
    pub danger: Color,
    pub blue: Color,
    pub logo: Color,
    /// The buttons of the toolbar, which people find by their colour.
    pub tool_yellow: Color,
    pub tool_green: Color,
    pub tool_blue: Color,
    pub tool_red: Color,
    /// Behind selected text.
    pub selection: Color,
    /// Behind text that was searched for, and the match that is current.
    pub found: Color,
    pub found_now: Color,
    /// Behind the line where a debugged program waits.
    pub paused: Color,
    /// Behind a row that the pointer is on.
    pub hover: Color,
    /// Behind the row or option that is chosen.
    pub chosen: Color,
    /// Over the window, behind a dialog.
    pub shade: Color,
}

const fn rgb(hex: u32) -> Color {
    Color::from_rgb8((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

const fn faint(hex: u32, alpha: u8) -> Color {
    Color::from_rgba8((hex >> 16) as u8, (hex >> 8) as u8, hex as u8, alpha)
}

pub static DARK: Palette = Palette {
    background: rgb(0x141415),
    foreground: rgb(0xededed),
    surface: rgb(0x19191b),
    surface_2: rgb(0x232325),
    sidebar: rgb(0x0f0f10),
    bar: rgb(0x19191b),
    border: rgb(0x29292c),
    muted: rgb(0x9b9ba1),
    primary: rgb(0xff751f),
    on_primary: rgb(0x1a0d04),
    success: rgb(0x4cc38a),
    warning: rgb(0xe3b341),
    danger: rgb(0xe5484d),
    blue: rgb(0x6ea8fe),
    logo: rgb(0xff751f),
    tool_yellow: rgb(0xf0bc3c),
    tool_green: rgb(0x4fce6b),
    tool_blue: rgb(0x6fa8f5),
    tool_red: rgb(0xff6b6b),
    selection: rgb(0x3a3a3e),
    found: faint(0xe3b341, 0x40),
    found_now: faint(0xff751f, 0x80),
    paused: faint(0xe3b341, 0x2e),
    hover: faint(0xffffff, 0x0d),
    chosen: rgb(0x232325),
    shade: faint(0x000000, 0x80),
};

pub static LIGHT: Palette = Palette {
    background: rgb(0xfafafa),
    foreground: rgb(0x171717),
    surface: rgb(0xffffff),
    surface_2: rgb(0xf4f4f5),
    sidebar: rgb(0xf5f5f6),
    bar: rgb(0xf4f4f5),
    border: rgb(0xe6e6e8),
    muted: rgb(0x66666c),
    primary: rgb(0xb84a0a),
    on_primary: rgb(0xffffff),
    success: rgb(0x15803d),
    warning: rgb(0x8a6100),
    danger: rgb(0xdc2626),
    blue: rgb(0x2563eb),
    logo: rgb(0xe8690f),
    tool_yellow: rgb(0xd99a00),
    tool_green: rgb(0x1f9d3a),
    tool_blue: rgb(0x2f74d0),
    tool_red: rgb(0xd02b2b),
    selection: rgb(0xd9d9dd),
    found: faint(0xe3b341, 0x59),
    found_now: faint(0xff751f, 0x80),
    paused: faint(0xe3b341, 0x47),
    hover: faint(0x000000, 0x0a),
    chosen: rgb(0xe6e6e8),
    shade: faint(0x000000, 0x40),
};

impl Palette {
    /// The same colours as code on the site.
    pub fn code(&self, kind: Kind) -> Color {
        match kind {
            Kind::Keyword => self.primary,
            Kind::Type => self.blue,
            Kind::Function => self.foreground,
            Kind::Text => self.success,
            Kind::Number => self.warning,
            Kind::Comment => self.muted,
            Kind::Directive => self.danger,
        }
    }
}
