---
name: floem-ui
description: Use when writing or changing RustBlock's windows, panels, editor view, colours, fonts, icons, texts or keyboard shortcuts, or any code that calls Floem.
---

# Floem UI

## Check the Floem version first
Floem 0.3 changed most of the API that 0.2 examples use, so examples from memory or old blog posts are often wrong. Look at the version in `Cargo.lock`, then read the source and docs of that version.

- RustBlock uses 0.3 from Git at a fixed `rev`, never a branch. The source of that version is in `~/.cargo/git/checkouts/floem-*`.
- Changing the version is a task of its own, never part of another change.
- Differences are listed in [upgrading-to-0.3.md](https://github.com/lapce/floem/blob/main/docs/upgrading-to-0.3.md). The ones you meet first:

| 0.2 | 0.3 |
|---|---|
| tuples and `Vec` as views | `Stack::new().children(..)` |
| `create_rw_signal`, `create_effect` | `RwSignal::new`, `Effect::new` |
| `EventListener::Click` | `listener::Click` |
| `create_ext_action(scope, action)` | `scope.create_sender(action)` |

## Threads
Signals and effects belong to the UI thread and are not `Send` in 0.3. Do slow work on another thread and bring the result back with a sender or `ChannelSignal` (both in `floem::reactive`).

## Drawing
- Floem draws with the processor when setting up the graphics card fails. A weak card that starts successfully stays in use. When only a software driver is found, it changes to the processor without any message, so a missing `[Floem]` line proves nothing.
- `FLOEM_FORCE_TINY_SKIA=1` forces drawing with the processor. Check every visual change both ways.
- Drawing with the processor repaints the whole window for every change, also for each blink of the cursor (see [the step 1 results](../../../docs/step-1-results.md)). Stop the blinking after a few seconds without typing.
- Avoid blur, large shadows, and animation that never stops: they are costly without a graphics card.
- Draw only the rows that are visible in lists and in the editor.

## Surprises in Floem
- A text field uses Enter and Escape before the views around it hear them. Listen in the capture phase: `keys_first` in `src/ui/widgets.rs`.
- A pointer position is relative to the view. When the view itself moves, as a divider does, turn it into a window position with `visual_transform` first.
- Long labels run out of their box unless they have `text_wrap()` or `text_ellipsis()`.
- In tests, `HeadlessHarness` reports each signal that is freed before its reader. Closing an editor does that inside Floem and is harmless.
- An editor whose text the app changes measures and draws itself again only when the lines in view change. After such a change call `doc_signal().update(|_| ())`, which also takes the view to the cursor: `show_output` in `src/jobs.rs`.
- `TextDocument` keeps every edit for undo. Text that a program writes needs a document without a history: `OutputText` in `src/output.rs`.
- A wheel's scroll glides, so the place right after the event is not where it ends.
- Dropping a `Timer` does not stop it. Cancel it, as `start_again` in `src/graph.rs` does.
- `add_on_update` of a document does not always say which editor changed it: pasting does not. Read the text from the document.
- vger, which draws with the graphics card, has no dashed lines, rounds the width of lines to whole pixels, and draws cubic curves wrong. `path` in `src/ui/graph_canvas.rs` makes quadratic ones.
- UniKey sends letters without a key on Windows. `vendor/` has a changed copy of a small Floem crate that keeps them; do not drop it in an update without testing.

## Look
Use the site's colours, through named theme values in one module. Never write a colour in a view.

| Name | Dark (default) | Light |
|---|---|---|
| background | `#141415` | `#fafafa` |
| foreground | `#ededed` | `#171717` |
| surface | `#19191b` | `#ffffff` |
| surface-2 | `#232325` | `#f4f4f5` |
| sidebar | `#0f0f10` | `#f5f5f6` |
| border | `#29292c` | `#e6e6e8` |
| muted text | `#9b9ba1` | `#66666c` |
| primary | `#ff751f` | `#b84a0a` |
| text on primary | `#1a0d04` | `#ffffff` |
| success | `#4cc38a` | `#15803d` |
| warning | `#e3b341` | `#8a6100` |
| danger | `#e5484d` | `#dc2626` |

- The source is `src/index.css` in the Minhfxb CP repo. If the two differ, the site is right.
- Orange marks only the main button of a pane and the tab in front. Warnings are yellow. The toolbar has colours of its own (`tool_*` in `src/theme.rs`), because people find its buttons by colour: build yellow, run green, debug and abort red.
- Text is IBM Plex Sans and code is IBM Plex Mono, shipped with the app. Check that Vietnamese letters such as `ế`, `ữ` and `ặ` draw correctly.
- Spacing is on a 4 px grid.
- The logo is a wireframe globe in an open ring. Its paths are in `src/components/shared/logoPaths.ts` in the site's repo; use the small version for icons.

## Designing a screen
Use the [unslop](../unslop/SKILL.md) skill for every new or restyled screen: audit, direction, then its passes in order. It is written for web pages, so here:

- The direction is already set: a quiet tool for students who write contest code, from the same family as Minhfxb CP. Keep the site's logo, colours and fonts above; they win over the values in unslop.
- The code is the content. Bars and panels stay quiet, and the richest thing on the screen is the coloured code.
- Skip hero pictures, generated images, snapshots and story videos.
- Its CSS and Tailwind examples show the intent. Do the same with Floem styles, and leave out shadows and motion that cost too much on slow computers.
- Show the owner the audit and a picture of the result before restyling a screen that is already approved.

## Texts and typing
- Each text has a key with a Vietnamese and an English version. A missing one must fail the build or a test.
- Labels and errors of one sentence have no final period.
- After any change to text input, test Vietnamese typing: Telex with the system keyboard on Mac, and UniKey on Windows. No letter may be lost or doubled, and undo must not split a letter.

## Shortcuts
The list is in [docs/design.md](../../../docs/design.md). On Mac, Cmd replaces Ctrl. Keep them in one table in the code, so the menus and the key handler cannot disagree.

Undo, cut, copy, paste and select all are `Own` keys in that table: they are shown, but the field that has the keyboard handles them. A menu on Mac takes a key before the window hears it, so they must not become shortcuts there.

The menus are native only on Mac, at the top of the screen. Everywhere else `src/ui/menu_bar.rs` draws them in the window and `src/ui/drop_down.rs` opens them, because the native menus of Windows stay white in the dark theme. So never use `popout_menu` or `set_menu` for Windows: give `drop_down::opens` a list of items. The letter of each menu for Alt is in `commands::groups`.

A click on something that cannot have the keyboard takes it from the code. `Menus::leave` gives it back. `src/title_bar.rs` paints the title bar on Windows 11 in the colour of the menus.
