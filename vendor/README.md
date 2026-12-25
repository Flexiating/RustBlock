# Changed copies of other people's code

`floem_ui_events_winit` is from Floem at the commit in `Cargo.toml`, under Apache 2.0 or MIT; the licences are in its folder. One thing is changed, in `from_winit_keyboard_event` in `src/keyboard.rs`: a letter that a program sends on Windows, as UniKey does, arrives without a key but with its text, and that text was dropped. When Floem's version changes, copy this crate again, or remove it if Floem handles this by then.

`muda` is version 0.17.2 from crates.io, which makes the native menus, under Apache 2.0 or MIT; the licences are in its folder. One thing is changed, in `remove_for_hwnd` in `src/platform_impl/windows/mod.rs`: a menu that is dropped took away whatever menu the window had, so the menu bar vanished on Windows each time Floem replaced it. Now it only takes away its own. Remove this copy when a newer version does the same.
