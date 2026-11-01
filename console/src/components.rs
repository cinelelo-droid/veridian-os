//! Reusable scene components. Geometry, action metadata and colours are inputs.
use crate::actions::{self, Icon};
use crate::canvas::{self, Paint, Pixels, label, rect, rounded, shadow, stroke};
use crate::fonts::UI;
use crate::layout::{Layout, Rect, WIDTH};
use crate::theme::Theme;

fn fill(pixels: &mut dyn Pixels, area: Rect, paint: Paint) {
    rect(pixels, area.x, area.y, area.width, area.height, paint);
}

#[inline(never)]
pub fn scene(pixels: &mut dyn Pixels, theme: &Theme, layout: &Layout) {
    scene_with_hint(
        pixels,
        theme,
        layout,
        b"Ctrl+L limpa. Ctrl+U apaga a linha.",
    );
}

#[inline(never)]
pub fn scene_with_hint(pixels: &mut dyn Pixels, theme: &Theme, layout: &Layout, hint: &[u8]) {
    base(pixels, theme, layout);
    frame(pixels, theme, layout, hint);
}

#[inline(never)]
pub fn base(pixels: &mut dyn Pixels, theme: &Theme, layout: &Layout) {
    let p = &theme.palette;
    let wallpaper = Paint::Wallpaper(theme.wallpaper);
    fill(
        pixels,
        Rect::new(0, 0, WIDTH, crate::layout::HEIGHT),
        wallpaper,
    );
    if crate::layout::aqua_shell() {
        return; // AQ07: the Aqua menu bar is painted by aqua_shell.
    }
    fill(pixels, layout.menu, canvas::vibrant(Paint::Solid(p.menu)));
    rect(
        pixels,
        layout.menu.x,
        layout.menu.height - 1,
        layout.menu.width,
        1,
        Paint::Solid(p.menu_border),
    );
    let menu = canvas::vibrant(Paint::Solid(p.menu));
    stroke(pixels, (17, 10), (22, 19), 2, p.accent, menu);
    stroke(pixels, (22, 19), (27, 10), 2, p.accent, menu);
    label(
        pixels,
        layout.brand.0,
        layout.brand.1,
        b"VeridianOS",
        UI,
        p.ink,
        menu,
    );
    label(
        pixels,
        layout.keyboard.0,
        layout.keyboard.1,
        b"Teclado US",
        UI,
        p.muted,
        menu,
    );
    label(
        pixels,
        crate::actions::SEARCH_MENU.x + 4,
        4,
        b"F8 Pesquisar",
        UI,
        p.muted,
        menu,
    );
    label(
        pixels,
        crate::workbench::MENU.x + 4,
        4,
        crate::workbench::MENU_LABEL,
        UI,
        p.muted,
        menu,
    );
    label(
        pixels,
        crate::personalization::MENU.x + 4,
        4,
        b"Ajustes",
        UI,
        p.muted,
        menu,
    );
    let (x, y) = layout.theme_label;
    label(pixels, x, y, b"F5 ", UI, p.muted, menu);
    label(
        pixels,
        x + UI.measure(b"F5 "),
        y,
        theme.name,
        UI,
        p.muted,
        menu,
    );
}

fn frame(pixels: &mut dyn Pixels, theme: &Theme, layout: &Layout, hint: &[u8]) {
    let p = &theme.palette;
    let wallpaper = Paint::Wallpaper(theme.wallpaper);
    let area = layout.window;
    let radius = layout.window_radius;
    shadow(
        pixels,
        area.x,
        area.y,
        area.width,
        area.height,
        radius,
        theme.wallpaper,
        p.shadow,
    );
    let cutout = area.inset(radius);
    canvas::rounded_border(
        pixels,
        area.x,
        area.y,
        area.width,
        area.height,
        radius,
        Paint::Solid(p.window_border),
        wallpaper,
        Some((cutout.x, cutout.y, cutout.width, cutout.height)),
    );
    let inside = area.inset(1);
    let title = theme.title(layout);
    rounded(
        pixels,
        inside.x,
        inside.y,
        inside.width,
        inside.height,
        radius - 1,
        title,
        Paint::Solid(p.window_border),
    );
    rect(
        pixels,
        inside.x,
        area.y + layout.title_height - 1,
        inside.width,
        1,
        Paint::Solid(p.window_rule),
    );
    for (index, colour) in p.frame_markers.iter().enumerate().filter(|_| !crate::layout::aqua_shell()) {
        rounded(
            pixels,
            area.x + 16 + index * 19,
            area.y + 15,
            11,
            11,
            5,
            Paint::Solid(*colour),
            title,
        );
    }
    label(
        pixels,
        (WIDTH - UI.measure(hint)) / 2,
        layout.hint_y,
        hint,
        UI,
        p.hint,
        if layout.hint_y < area.y + area.height {
            Paint::Solid(p.paper)
        } else {
            wallpaper
        },
    );
    if crate::layout::aqua_shell() {
        return; // AQ08: the Aqua Dock paints its own shadow.
    }
    let dock = layout.dock(crate::desktop_style::dock_actions(theme).count());
    shadow(
        pixels,
        dock.x,
        dock.y,
        dock.width,
        dock.height,
        layout.dock_radius,
        theme.wallpaper,
        p.shadow,
    );
}

#[inline(never)]
pub fn toolbar(pixels: &mut dyn Pixels, theme: &Theme, layout: &Layout, active: u8) {
    if crate::layout::aqua_shell() {
        // AQ07-09: bar title, window title and Dock belong to aqua_shell.
        // Only a change of the active app re-damages the bar: this runs per
        // painted strip, and an unconditional flag made every bar/Dock paint
        // damage the bar again (compose never idled; aqs4).
        static LAST: core::sync::atomic::AtomicU16 = core::sync::atomic::AtomicU16::new(u16::MAX);
        if LAST.swap(u16::from(active), core::sync::atomic::Ordering::AcqRel) != u16::from(active) {
            crate::layout::AQUA_BAR_DIRTY.store(true, core::sync::atomic::Ordering::Release);
        }
        return;
    }
    let p = &theme.palette;
    let title = if active == 255 {
        "Secretária".as_bytes()
    } else {
        actions::title(active)
    };
    fill(pixels, layout.active_menu, canvas::vibrant(Paint::Solid(p.menu)));
    label(
        pixels,
        layout.active_menu.x + 15,
        4,
        title,
        UI,
        p.ink,
        canvas::vibrant(Paint::Solid(p.menu)),
    );
    if active != 255 {
        fill(pixels, layout.window_title, theme.title(layout));
        label(
            pixels,
            (WIDTH - UI.measure(title)) / 2,
            layout.window_title.y + 4,
            title,
            UI,
            p.title_ink,
            theme.title(layout),
        );
    }
    let dock = layout.dock(crate::desktop_style::dock_actions(theme).count());
    rounded(
        pixels,
        dock.x,
        dock.y,
        dock.width,
        dock.height,
        layout.dock_radius,
        canvas::vibrant(theme.dock()),
        Paint::Wallpaper(theme.wallpaper),
    );
    for (index, action) in crate::desktop_style::dock_actions(theme).enumerate() {
        let entry = action.dock.as_ref().expect("dock iterator");
        let x = layout.icon_x(dock, index);
        let selected = active == action.id || (active == 0 && action.id == actions::TERMINAL);
        let behind = if selected {
            rounded(
                pixels,
                x - 4,
                dock.y + 1,
                layout.icon_size + 8,
                layout.icon_size + 8,
                12,
                theme.selection(),
                theme.dock(),
            );
            theme.selection()
        } else {
            theme.dock()
        };
        icon(pixels, x, dock.y + 5, entry.icon, behind, theme, layout);
        if selected {
            rounded(
                pixels,
                x + 16,
                dock.y + 42,
                4,
                3,
                1,
                Paint::Solid(p.accent),
                behind,
            );
        }
        label(
            pixels,
            x + layout.icon_size / 2 - UI.measure(entry.label) / 2,
            dock.y + 45,
            entry.label,
            UI,
            if selected { p.dock_ink } else { p.dock_muted },
            theme.dock(),
        );
    }
}

#[inline(never)]
pub fn readiness(pixels: &mut dyn Pixels, theme: &Theme, layout: &Layout, ready: bool) {
    if crate::layout::aqua_shell() {
        // Re-damage the bar only when readiness flips (see `toolbar`).
        static LAST: core::sync::atomic::AtomicU8 = core::sync::atomic::AtomicU8::new(u8::MAX);
        if LAST.swap(u8::from(ready), core::sync::atomic::Ordering::AcqRel) != u8::from(ready) {
            crate::layout::AQUA_BAR_DIRTY.store(true, core::sync::atomic::Ordering::Release);
        }
        return;
    }
    let p = &theme.palette;
    let area = layout.readiness;
    let menu = Paint::Solid(p.menu);
    fill(pixels, area, menu);
    rounded(
        pixels,
        area.x + 7,
        11,
        6,
        6,
        3,
        Paint::Solid(if ready { p.ready } else { p.waiting }),
        menu,
    );
    label(
        pixels,
        area.x + 21,
        4,
        if ready { b"Pronto" } else { b"A iniciar" },
        UI,
        p.muted,
        menu,
    );
}

#[inline(never)]
pub fn icon(
    pixels: &mut dyn Pixels,
    x: usize,
    y: usize,
    app: Icon,
    behind: Paint,
    theme: &Theme,
    layout: &Layout,
) {
    // AQ06: anti-aliased squircle app icons with vector glyphs.
    if crate::app_icons::draw_index(pixels, x, y, layout.icon_size, app as usize, behind) {
        return;
    }
    let colours = &theme.icons;
    let (top, bottom) = colours.faces[app as usize];
    let face = Paint::Gradient(top, bottom, y, layout.icon_size);
    rounded(
        pixels,
        x,
        y,
        layout.icon_size,
        layout.icon_size,
        layout.icon_radius,
        face,
        behind,
    );
    match app {
        Icon::Calculator => {
            rect(
                pixels,
                x + 8,
                y + 6,
                20,
                8,
                Paint::Solid(theme.palette.paper),
            );
            for row in 0..3 {
                for col in 0..3 {
                    rect(
                        pixels,
                        x + 8 + col * 8,
                        y + 19 + row * 7,
                        4,
                        4,
                        Paint::Solid(theme.palette.paper),
                    );
                }
            }
        }
        Icon::Notes => {
            rounded(
                pixels,
                x + 9,
                y + 7,
                20,
                25,
                2,
                Paint::Solid(colours.ink),
                face,
            );
            for offset in [13, 19, 25] {
                rect(pixels, x + 13, y + offset, 12, 2, Paint::Solid(bottom));
            }
        }
        Icon::Preferences => {
            for offset in [10, 18, 26] {
                stroke(
                    pixels,
                    (x + 7, y + offset),
                    (x + 29, y + offset),
                    2,
                    colours.ink,
                    face,
                );
                let knob = if offset == 18 { 23 } else { 13 };
                rounded(
                    pixels,
                    x + knob - 2,
                    y + offset - 3,
                    5,
                    7,
                    2,
                    Paint::Solid(colours.ink),
                    face,
                );
            }
        }
        Icon::Terminal => {
            stroke(
                pixels,
                (x + 9, y + 12),
                (x + 15, y + 18),
                2,
                colours.ink,
                face,
            );
            stroke(
                pixels,
                (x + 15, y + 18),
                (x + 9, y + 24),
                2,
                colours.ink,
                face,
            );
            stroke(
                pixels,
                (x + 19, y + 24),
                (x + 26, y + 24),
                2,
                colours.terminal_line,
                face,
            );
        }
        Icon::Files => {
            rounded(
                pixels,
                x + 6,
                y + 9,
                11,
                7,
                2,
                Paint::Solid(colours.folder_tab),
                face,
            );
            rounded(
                pixels,
                x + 6,
                y + 13,
                24,
                15,
                3,
                Paint::Gradient(colours.folder_top, colours.folder_bottom, y + 13, 15),
                face,
            );
            rect(
                pixels,
                x + 10,
                y + 18,
                16,
                1,
                Paint::Solid(colours.folder_line),
            );
        }
        Icon::Processes => {
            for offset in [11, 18, 25] {
                rect(
                    pixels,
                    x + 6,
                    y + offset,
                    24,
                    1,
                    Paint::Solid(colours.process_grid),
                );
                rect(
                    pixels,
                    x + offset,
                    y + 6,
                    1,
                    24,
                    Paint::Solid(colours.process_grid),
                );
            }
            for (a, b) in [
                ((6, 23), (11, 23)),
                ((11, 23), (15, 15)),
                ((15, 15), (19, 26)),
                ((19, 26), (24, 10)),
                ((24, 10), (29, 16)),
            ] {
                stroke(
                    pixels,
                    (x + a.0, y + a.1),
                    (x + b.0, y + b.1),
                    2,
                    colours.process_line,
                    face,
                );
            }
        }
        Icon::Help => {
            // The question mark is an icon path, independent of UI font size.
            for (a, b) in [
                ((13, 12), (15, 9)),
                ((15, 9), (21, 9)),
                ((21, 9), (24, 12)),
                ((24, 12), (24, 16)),
                ((24, 16), (18, 21)),
                ((18, 21), (18, 23)),
            ] {
                stroke(
                    pixels,
                    (x + a.0, y + a.1),
                    (x + b.0, y + b.1),
                    2,
                    colours.ink,
                    face,
                );
            }
            rounded(
                pixels,
                x + 17,
                y + 27,
                3,
                3,
                1,
                Paint::Solid(colours.ink),
                face,
            );
        }
    }
}
