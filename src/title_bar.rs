//! The bar at the top of the window, which Windows draws, in the colour of the menus under it.

use floem::prelude::Color;

use crate::theme::Palette;

/// Windows 10 has no such colours, and keeps its own.
pub fn paint(c: &Palette) {
    #[cfg(windows)]
    windows::paint(colour_ref(c.bar), colour_ref(c.foreground));
    #[cfg(not(windows))]
    let _ = (colour_ref(c.bar), c);
}

/// As Windows writes it: blue, green, red.
fn colour_ref(colour: Color) -> u32 {
    let [red, green, blue, _] = colour.to_rgba8().to_u8_array();
    u32::from_be_bytes([0, blue, green, red])
}

#[cfg(windows)]
mod windows {
    use std::ffi::c_void;

    type Window = *mut c_void;
    type Visit = extern "system" fn(Window, isize) -> i32;

    #[link(name = "user32")]
    unsafe extern "system" {
        fn EnumThreadWindows(thread: u32, visit: Visit, given: isize) -> i32;
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetCurrentThreadId() -> u32;
    }
    #[link(name = "dwmapi")]
    unsafe extern "system" {
        fn DwmSetWindowAttribute(window: Window, what: u32, value: *const u32, size: u32) -> i32;
    }

    /// DWMWA_CAPTION_COLOR and DWMWA_TEXT_COLOR.
    const BAR: u32 = 35;
    const TEXT: u32 = 36;

    pub fn paint(bar: u32, text: u32) {
        let colours = [(BAR, bar), (TEXT, text)];
        // SAFETY: `visit` is called only during this call, while `colours` lives.
        unsafe { EnumThreadWindows(GetCurrentThreadId(), visit, (&raw const colours) as isize) };
    }

    extern "system" fn visit(window: Window, given: isize) -> i32 {
        // SAFETY: `given` is the address of the colours in `paint`, which waits for this.
        let colours = unsafe { &*(given as *const [(u32, u32); 2]) };
        for (what, colour) in colours {
            // SAFETY: Windows gave the window, and both attributes are four bytes.
            unsafe { DwmSetWindowAttribute(window, *what, colour, 4) };
        }
        1
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn red_is_the_last_byte() {
        assert_eq!(colour_ref(Color::from_rgb8(0x12, 0x34, 0x56)), 0x0056_3412);
    }
}
