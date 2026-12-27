//! Every colour, from the site's `src/index.css`. The colours of the toolbar are our own, and lines
//! and quiet texts are a little stronger than on the site, because a window has more of them.

use floem::peniko::color::{HueDirection, Oklab};
use floem::prelude::Color;
use rustblock_core::graph::COLOURS;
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
    pub on_success: Color,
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
    /// Behind the line with the cursor.
    pub line: Color,
    /// Behind the line where a debugged program waits.
    pub paused: Color,
    /// Behind a row that the pointer is on.
    pub hover: Color,
    /// Behind the row or option that is chosen.
    pub chosen: Color,
    /// Over the window, behind a dialog.
    pub shade: Color,
    /// The colours that nodes of a graph can be given, 1 to 6.
    nodes: [Color; COLOURS as usize],
    /// How much of such a colour is inside the node.
    node_mix: f32,
    /// Inside a node without which the graph falls apart.
    pub cut: Color,
    /// A node under the pointer.
    pub node_hover: Color,
    /// An edge that an algorithm did not take. Not transparent, or its parts would show.
    pub skipped: Color,
    /// Code has the colours that Code::Blocks gives it, not those of the site.
    classic: bool,
}

const fn rgb(hex: u32) -> Color {
    Color::from_rgb8((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

const fn faint(hex: u32, alpha: u8) -> Color {
    Color::from_rgba8((hex >> 16) as u8, (hex >> 8) as u8, hex as u8, alpha)
}

pub static DARK: Palette = Palette {
    classic: false,
    background: rgb(0x141415),
    foreground: rgb(0xededed),
    surface: rgb(0x19191b),
    surface_2: rgb(0x232325),
    sidebar: rgb(0x0f0f10),
    bar: rgb(0x19191b),
    border: rgb(0x2f2f33),
    muted: rgb(0xa3a3a9),
    primary: rgb(0xff751f),
    on_primary: rgb(0x1a0d04),
    success: rgb(0x4cc38a),
    on_success: rgb(0x0b1f15),
    warning: rgb(0xe3b341),
    danger: rgb(0xf2676b),
    blue: rgb(0x6ea8fe),
    logo: rgb(0xff751f),
    tool_yellow: rgb(0xf0bc3c),
    tool_green: rgb(0x4fce6b),
    tool_blue: rgb(0x6fa8f5),
    tool_red: rgb(0xff6b6b),
    selection: rgb(0x3a3a3e),
    found: faint(0xe3b341, 0x40),
    found_now: faint(0xff751f, 0x80),
    line: rgb(0x1e1e20),
    paused: faint(0xe3b341, 0x2e),
    hover: faint(0xffffff, 0x0d),
    chosen: rgb(0x2a2a2d),
    shade: faint(0x000000, 0x73),
    nodes: [
        rgb(0xef6266),
        rgb(0xe3c04a),
        rgb(0x4cc38a),
        rgb(0x6ea8fe),
        rgb(0xab8cf5),
        rgb(0xec82b4),
    ],
    node_mix: 0.48,
    cut: rgb(0x4a2527),
    node_hover: rgb(0x26262a),
    skipped: rgb(0x434347),
};

pub static LIGHT: Palette = LIGHT_VALUES;

/// The light theme with the colours that Code::Blocks writes code in.
pub static CLASSIC: Palette = Palette {
    classic: true,
    bar: rgb(0xf0f0f0),
    sidebar: rgb(0xf0f0f0),
    selection: rgb(0xc0c0c0),
    line: rgb(0xffffe1),
    ..LIGHT_VALUES
};

const LIGHT_VALUES: Palette = Palette {
    classic: false,
    background: rgb(0xffffff),
    foreground: rgb(0x171717),
    surface: rgb(0xffffff),
    surface_2: rgb(0xf4f4f5),
    sidebar: rgb(0xfafafa),
    bar: rgb(0xf4f4f5),
    border: rgb(0xd9d9dd),
    muted: rgb(0x5f5f65),
    primary: rgb(0xb84a0a),
    on_primary: rgb(0xffffff),
    success: rgb(0x15803d),
    on_success: rgb(0xffffff),
    warning: rgb(0x8a6100),
    danger: rgb(0xc81e1e),
    blue: rgb(0x2563eb),
    logo: rgb(0xe8690f),
    tool_yellow: rgb(0xd99a00),
    tool_green: rgb(0x1f9d3a),
    tool_blue: rgb(0x2f74d0),
    tool_red: rgb(0xd02b2b),
    selection: rgb(0xd9d9dd),
    found: faint(0xe3b341, 0x59),
    found_now: faint(0xff751f, 0x80),
    line: rgb(0xf4f4f5),
    paused: faint(0xe3b341, 0x47),
    hover: faint(0x000000, 0x0a),
    chosen: rgb(0xe4e4e7),
    shade: faint(0x000000, 0x40),
    nodes: [
        rgb(0xdc2626),
        rgb(0xca8a04),
        rgb(0x16a34a),
        rgb(0x2563eb),
        rgb(0x7c3aed),
        rgb(0xdb2777),
    ],
    node_mix: 0.32,
    cut: rgb(0xf8d7d7),
    node_hover: rgb(0xf0f0f2),
    skipped: rgb(0xc9c9ce),
};

impl Palette {
    /// The same colours as code on the site.
    pub fn code(&self, kind: Kind) -> Color {
        if self.classic {
            return match kind {
                Kind::Keyword | Kind::Type => rgb(0x0000a0),
                Kind::Function => self.foreground,
                Kind::Text => rgb(0x0000ff),
                Kind::Number => rgb(0xf000f0),
                Kind::Comment => rgb(0x808080),
                Kind::Directive => rgb(0x008000),
            };
        }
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

    /// The outline of a node with this colour, 1 to 6. Without a colour it is quiet.
    pub fn node_colour(&self, colour: u8) -> Color {
        let own = usize::from(colour).checked_sub(1).and_then(|at| self.nodes.get(at));
        own.copied().unwrap_or(self.muted)
    }

    /// Inside a node with this colour, mixed as on the site.
    pub fn node_fill(&self, colour: u8) -> Color {
        if !(1..=COLOURS).contains(&colour) {
            return self.background;
        }
        let (from, to) = (self.background.convert::<Oklab>(), self.node_colour(colour).convert());
        from.lerp(to, self.node_mix, HueDirection::Shorter).convert()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nodes_have_a_colour_and_a_quieter_one_inside() {
        for palette in [&DARK, &LIGHT] {
            assert_eq!(palette.node_colour(0), palette.muted);
            assert_eq!(palette.node_colour(COLOURS + 1), palette.muted);
            assert_eq!(palette.node_fill(0), palette.background);
            for colour in 1..=COLOURS {
                let (outline, inside) = (palette.node_colour(colour), palette.node_fill(colour));
                assert_ne!(outline, palette.muted);
                assert_ne!(inside.to_rgba8(), outline.to_rgba8());
                assert_ne!(inside.to_rgba8(), palette.background.to_rgba8());
            }
        }
    }
}
