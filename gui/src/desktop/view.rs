//! Desktop painting and the shared geometry used for hit testing.
use super::*;
use crate::renderer::{TextSize, text_width};

pub(super) fn draw_interactive_scene(
    surface: &mut Surface<'_>,
    screen: Rect,
    theme_id: ThemeId,
    start: bool,
    menu_kind: Option<MenuKind>,
    menu_items: &[MenuItem],
    menu_selected: Option<usize>,
    menu_origin: Point,
    selected_icon: Option<DesktopIcon>,
    desktop_focus: bool,
    dialog: Option<Dialog>,
    display: DisplayMetadata,
    pointer: Point,
    capture: Capture,
    focus_slot: u8,
    focused: Option<WindowId>,
    windows: &[Window],
    taskbar: &[Option<Window>; WINDOW_CAPACITY],
    taskbar_offset: usize,
    progress: u8,
    active: bool,
    runtime: &ApplicationRuntime<
        NativeApplication,
        16,
        APP_INSTANCE_CAPACITY,
        APP_EVENT_QUEUE_CAPACITY,
    >,
) {
    let theme = Theme::get(theme_id);
    surface.fill_rect(screen, theme.desktop);
    for n in 0..8 {
        let y = screen.y as i64 + screen.height as i64 * 5 / 8 + n * 7;
        if y <= i32::MAX as i64 {
            surface.hline(
                screen.x,
                y as i32,
                screen.width,
                Color::rgb(
                    theme.desktop.r.saturating_add((n * 2) as u8),
                    theme.desktop.g.saturating_add((n * 2) as u8),
                    theme.desktop.b.saturating_add((n * 2) as u8),
                ),
            );
        }
    }
    for icon in DesktopIcon::ALL {
        draw_desktop_icon(
            surface,
            icon,
            icon.bounds(screen),
            selected_icon == Some(icon),
            desktop_focus,
            theme,
        );
    }
    let task_y = screen
        .y
        .saturating_add(screen.height.saturating_sub(TASKBAR_HEIGHT) as i32);
    surface.fill_rect(
        Rect::new(
            screen.x,
            task_y,
            screen.width,
            TASKBAR_HEIGHT.min(screen.height),
        ),
        theme.taskbar,
    );
    draw_button(
        surface,
        start_button(screen),
        "ProtoOS",
        theme,
        if start {
            VisualState::Pressed
        } else {
            VisualState::Normal
        },
    );
    let task_count = taskbar.iter().flatten().count();
    let task_capacity = taskbar_capacity(screen);
    let last_offset = task_count.saturating_sub(task_capacity);
    let taskbar_offset = taskbar_offset.min(last_offset);
    let mut task_x = screen.x + 112;
    for window in taskbar
        .iter()
        .flatten()
        .skip(taskbar_offset)
        .take(task_capacity)
    {
        let bounds = Rect::new(task_x, task_y + 5, 112, 30);
        let state = taskbar_visual_state(*window, focused);
        draw_button(surface, bounds, task_title(*window), theme, state);
        task_x = task_x.saturating_add(116);
    }
    if task_count > task_capacity && task_capacity > 0 {
        let can_previous = taskbar_offset > 0;
        let can_next = taskbar_offset < last_offset;
        for (bounds, enabled, left) in [
            (taskbar_previous_button(screen), can_previous, true),
            (taskbar_next_button(screen), can_next, false),
        ] {
            draw_button(
                surface,
                bounds,
                " ",
                theme,
                if enabled {
                    VisualState::Normal
                } else {
                    VisualState::Disabled
                },
            );
            let color = if enabled { theme.text } else { theme.frame };
            for row in -4i32..=4 {
                let width = (5 - row.abs()) as u32;
                let center = bounds.x + bounds.width as i32 / 2;
                let x = if left { center - width as i32 } else { center };
                surface.hline(x, bounds.y + 15 + row, width, color);
            }
        }
    }
    for window in windows {
        draw_managed_window(
            surface,
            *window,
            theme,
            focus_slot,
            capture,
            focused == Some(window.id),
            progress,
            active,
            runtime,
        );
    }
    if let Some(kind) = menu_kind {
        let bounds = menu_bounds_for(screen, kind, menu_origin, menu_items.len());
        match kind {
            MenuKind::Start => draw_start_menu(surface, screen, menu_items, menu_selected, theme),
            MenuKind::Context => draw_menu(surface, bounds, menu_items, menu_selected, theme),
        }
    } else if start {
        draw_start_menu(surface, screen, menu_items, menu_selected, theme);
    }
    if let Some(dialog) = dialog {
        draw_dialog(surface, screen, dialog, display, theme);
    }
    draw_cursor(surface, pointer);
}

fn draw_desktop_icon(
    surface: &mut Surface<'_>,
    icon: DesktopIcon,
    bounds: Rect,
    selected: bool,
    focused: bool,
    theme: Theme,
) {
    if selected {
        surface.fill_rect(bounds, theme.button_pressed);
        surface.stroke_rect(bounds, 1, theme.focus);
    } else if focused {
        surface.stroke_rect(bounds, 1, theme.button_hover);
    }
    let center_x = bounds.x + bounds.width as i32 / 2;
    let symbol = Rect::new(center_x - 13, bounds.y + 4, 26, 26);
    let color = match icon {
        DesktopIcon::Counter => theme.focus,
        DesktopIcon::Calculator => theme.title_active,
        DesktopIcon::TextEditor => theme.frame,
        DesktopIcon::NotesViewer => theme.title_inactive,
        DesktopIcon::FileExplorer => theme.focus,
        DesktopIcon::About => theme.button_hover,
    };
    match icon {
        DesktopIcon::Counter => {
            surface.fill_rect(symbol, color);
            surface.hline(symbol.x + 5, symbol.y + 12, 16, theme.window);
            surface.vline(symbol.x + 12, symbol.y + 5, 16, theme.window);
        }
        DesktopIcon::Calculator => {
            surface.fill_rect(symbol, color);
            for i in 0..2 {
                for j in 0..2 {
                    surface.fill_rect(
                        Rect::new(symbol.x + 5 + j * 8, symbol.y + 5 + i * 8, 4, 4),
                        theme.window,
                    );
                }
            }
        }
        DesktopIcon::TextEditor | DesktopIcon::NotesViewer => {
            surface.fill_rect(symbol, color);
            for line in 0..3 {
                surface.hline(symbol.x + 5, symbol.y + 7 + line * 6, 16, theme.window);
            }
        }
        DesktopIcon::FileExplorer => {
            surface.fill_rect(symbol, color);
            surface.stroke_rect(symbol, 1, theme.window);
            surface.hline(symbol.x + 2, symbol.y + 8, 22, theme.window);
        }
        DesktopIcon::About => {
            surface.fill_rect(symbol, color);
            surface.text(symbol.x + 10, symbol.y + 5, "i", theme.window);
        }
    }
    surface.text(
        bounds.x + 1,
        bounds.y + 36,
        icon.label(),
        if selected {
            theme.text
        } else {
            theme.desktop_text
        },
    );
}

fn menu_bounds_for(screen: Rect, kind: MenuKind, origin: Point, count: usize) -> Rect {
    let task_height = TASKBAR_HEIGHT.min(screen.height);
    let height = (count as u32)
        .saturating_mul(30)
        .saturating_add(14)
        .min(screen.height.saturating_sub(task_height));
    match kind {
        MenuKind::Start => Rect::new(
            screen.x.saturating_add(8),
            screen.y.saturating_add(
                screen
                    .height
                    .saturating_sub(task_height)
                    .saturating_sub(height) as i32,
            ),
            220.min(screen.width),
            height,
        ),
        MenuKind::Context => {
            let max_x = screen
                .x
                .saturating_add(screen.width.saturating_sub(220) as i32);
            let max_y = screen
                .y
                .saturating_add(screen.height.saturating_sub(height) as i32);
            Rect::new(
                origin.x.clamp(screen.x, max_x),
                origin.y.clamp(screen.y, max_y),
                220.min(screen.width),
                height,
            )
        }
    }
}

fn draw_menu(
    surface: &mut Surface<'_>,
    bounds: Rect,
    items: &[MenuItem],
    selected: Option<usize>,
    theme: Theme,
) {
    surface.fill_rect(bounds, theme.window);
    surface.stroke_rect(bounds, 2, theme.frame);
    for (index, item) in items.iter().enumerate() {
        let row = Rect::new(
            bounds.x + 6,
            bounds.y + 7 + index as i32 * 30,
            bounds.width.saturating_sub(12),
            28,
        );
        match item.kind {
            MenuItemKind::Separator => surface.hline(
                row.x + 2,
                row.y + 13,
                row.width.saturating_sub(4),
                theme.frame,
            ),
            MenuItemKind::Action(_) => draw_button(
                surface,
                row,
                item.label,
                theme,
                if !item.enabled {
                    VisualState::Disabled
                } else if selected == Some(index) {
                    VisualState::Hovered
                } else {
                    VisualState::Normal
                },
            ),
        }
    }
}

pub(super) fn dialog_bounds(screen: Rect) -> Rect {
    let width = 420.min(screen.width);
    let height = 190.min(
        screen
            .height
            .saturating_sub(TASKBAR_HEIGHT.min(screen.height)),
    );
    Rect::new(
        screen
            .x
            .saturating_add(screen.width.saturating_sub(width) as i32 / 2),
        screen
            .y
            .saturating_add(screen.height.saturating_sub(height) as i32 / 2),
        width,
        height,
    )
}

pub(super) fn dialog_buttons(bounds: Rect) -> (Rect, Rect) {
    let y = bounds
        .y
        .saturating_add(bounds.height as i32)
        .saturating_sub(42);
    let width = 88.min(bounds.width.saturating_sub(12) / 2);
    (
        Rect::new(bounds.x.saturating_add(6), y, width, 28),
        Rect::new(
            bounds
                .x
                .saturating_add(bounds.width as i32)
                .saturating_sub(width as i32 + 6),
            y,
            width,
            28,
        ),
    )
}

pub(super) fn draw_dialog(
    surface: &mut Surface<'_>,
    screen: Rect,
    dialog: Dialog,
    display: DisplayMetadata,
    theme: Theme,
) {
    let bounds = dialog_bounds(screen);
    surface.fill_rect(
        Rect::new(bounds.x + 4, bounds.y + 4, bounds.width, bounds.height),
        Color::rgb(16, 20, 25),
    );
    draw_window_frame(surface, bounds, dialog.title, theme, true);
    let content = content_bounds(bounds, theme);
    surface.text(content.x + 12, content.y + 16, dialog.message, theme.text);
    if dialog.title == "Display Information" {
        draw_number_line(
            surface,
            content.x + 12,
            content.y + 40,
            "Resolution: ",
            display.width,
            " x ",
            display.height,
            theme.text,
        );
        draw_number_line(
            surface,
            content.x + 12,
            content.y + 58,
            "Stride bytes: ",
            display.stride_bytes,
            "",
            0,
            theme.text,
        );
        surface.text(
            content.x + 12,
            content.y + 76,
            display.pixel_format,
            theme.text,
        );
    }
    let (first, second) = dialog_buttons(bounds);
    draw_button(
        surface,
        first,
        if dialog.kind == DialogKind::Confirmation {
            "Yes"
        } else {
            "OK"
        },
        theme,
        if dialog.selected_button() == 0 {
            VisualState::Focused
        } else {
            VisualState::Normal
        },
    );
    if dialog.kind == DialogKind::Confirmation {
        draw_button(
            surface,
            second,
            "No",
            theme,
            if dialog.selected_button() == 1 {
                VisualState::Focused
            } else {
                VisualState::Normal
            },
        );
    }
}

fn draw_number_line(
    surface: &mut Surface<'_>,
    x: i32,
    y: i32,
    prefix: &str,
    first: u32,
    middle: &str,
    second: u32,
    color: Color,
) {
    let mut bytes = [0u8; 64];
    let mut len = 0;
    append_text(&mut bytes, &mut len, prefix);
    append_decimal(&mut bytes, &mut len, first);
    append_text(&mut bytes, &mut len, middle);
    if second != 0 {
        append_decimal(&mut bytes, &mut len, second);
    }
    let text = core::str::from_utf8(&bytes[..len]).unwrap_or("");
    surface.text(x, y, text, color);
}

fn append_text(output: &mut [u8], len: &mut usize, text: &str) {
    for byte in text.bytes() {
        if *len < output.len() {
            output[*len] = byte;
            *len += 1;
        }
    }
}

fn append_decimal(output: &mut [u8], len: &mut usize, value: u32) {
    let mut digits = [0u8; 10];
    let mut value = value;
    let mut index = digits.len();
    loop {
        index -= 1;
        digits[index] = b'0' + (value % 10) as u8;
        value /= 10;
        if value == 0 {
            break;
        }
    }
    for digit in &digits[index..] {
        if *len < output.len() {
            output[*len] = *digit;
            *len += 1;
        }
    }
}

fn draw_managed_window(
    surface: &mut Surface<'_>,
    w: Window,
    theme: Theme,
    focus_slot: u8,
    capture: Capture,
    is_focused: bool,
    progress: u8,
    active: bool,
    runtime: &ApplicationRuntime<
        NativeApplication,
        16,
        APP_INSTANCE_CAPACITY,
        APP_EVENT_QUEUE_CAPACITY,
    >,
) {
    draw_window_frame(surface, w.bounds, w.title, theme, is_focused);
    for (kind, bounds) in title_controls(w.bounds).into_iter().flatten() {
        draw_title_control(
            surface,
            bounds,
            kind,
            theme,
            control_state(capture, w.id, kind, false),
        );
    }
    let content = content_bounds(w.bounds, theme);
    match w.id {
        WELCOME => {
            surface.text_sized(
                content.x + 16,
                content.y + 16,
                "Welcome to ProtoOS",
                theme.text,
                TextSize::Display,
            );
            surface.text(
                content.x + 16,
                content.y + 42,
                "ONE SHARED GUI FOUNDATION",
                theme.text,
            );
            let b = Rect::new(
                content.x + 16,
                content.y + content.height.saturating_sub(46) as i32,
                150,
                30,
            );
            draw_button(
                surface,
                b,
                "Open Calculator",
                theme,
                control_state(
                    capture,
                    w.id,
                    ControlKind::LaunchCalculator,
                    focus_slot == 0,
                ),
            );
        }
        SETTINGS => {
            surface.text_sized(
                content.x + 14,
                content.y + 18,
                "Appearance",
                theme.text,
                TextSize::Display,
            );
            let b = Rect::new(content.x + 14, content.y + 42, content.width.min(190), 30);
            draw_button(
                surface,
                b,
                "Switch Theme",
                theme,
                control_state(capture, w.id, ControlKind::Theme, focus_slot == 0),
            );
            surface.text(content.x + 14, content.y + 88, theme.name, theme.text);
            surface.text(
                content.x + 14,
                content.y + 112,
                "Shared controls, saved window state",
                theme.text,
            );
        }
        ABOUT => {
            surface.text_sized(
                content.x + 14,
                content.y + 16,
                "ProtoOS desktop",
                theme.text,
                TextSize::Display,
            );
            surface.text(
                content.x + 14,
                content.y + 40,
                "Portable operating system project",
                theme.text,
            );
            surface.text(
                content.x + 14,
                content.y + 64,
                "Early x86-64 QEMU desktop",
                theme.text,
            );
            surface.text(
                content.x + 14,
                content.y + 88,
                "Storage and apps are experimental",
                theme.text,
            );
        }
        _ => {
            if let Some(instance) = runtime.instance_for_window(w.id) {
                let _ = runtime.render_content(instance, surface, content, theme);
            }
        }
    }
    if active && w.id == WELCOME {
        let bar = Rect::new(
            content.x + 16,
            content.y + 80,
            content.width.saturating_sub(32),
            18,
        );
        surface.stroke_rect(bar, 1, theme.frame);
        surface.fill_rect(
            Rect::new(
                bar.x + 1,
                bar.y + 1,
                (bar.width.saturating_sub(2) as u64 * progress as u64 / 100) as u32,
                bar.height.saturating_sub(2),
            ),
            theme.focus,
        );
        surface.text(bar.x, bar.y + 22, "COOPERATIVE DEMO TASK", theme.text);
    }
}

fn draw_title_control(
    surface: &mut Surface<'_>,
    bounds: Rect,
    kind: ControlKind,
    theme: Theme,
    state: VisualState,
) {
    draw_button(surface, bounds, " ", theme, state);
    let mark = theme.text;
    match kind {
        ControlKind::Minimize => surface.hline(bounds.x + 5, bounds.y + 12, 8, mark),
        ControlKind::Maximize => {
            surface.stroke_rect(Rect::new(bounds.x + 5, bounds.y + 4, 8, 8), 1, mark)
        }
        ControlKind::Close => {
            for offset in 0..8 {
                surface.set_pixel(bounds.x + 5 + offset, bounds.y + 5 + offset, mark);
                surface.set_pixel(bounds.x + 12 - offset, bounds.y + 5 + offset, mark);
            }
        }
        _ => {}
    }
}

fn control_state(
    capture: Capture,
    window: WindowId,
    kind: ControlKind,
    focused: bool,
) -> VisualState {
    match capture {
        Capture::Press(c) if c.window == window && c.kind == kind => VisualState::Pressed,
        _ if focused => VisualState::Focused,
        _ => VisualState::Normal,
    }
}
pub(super) fn title_controls(bounds: Rect) -> [Option<(ControlKind, Rect)>; 3] {
    let y = bounds.y.saturating_add(4);
    let right = bounds
        .x
        .saturating_add(bounds.width.min(i32::MAX as u32) as i32);
    [
        Some((ControlKind::Minimize, Rect::new(right - 68, y, 18, 18))),
        Some((ControlKind::Maximize, Rect::new(right - 46, y, 18, 18))),
        Some((ControlKind::Close, Rect::new(right - 24, y, 18, 18))),
    ]
}
pub(super) fn title_bounds(bounds: Rect, theme: Theme) -> Rect {
    Rect::new(
        bounds.x + theme.border_width as i32,
        bounds.y + theme.border_width as i32,
        bounds.width.saturating_sub(theme.border_width * 2),
        theme.title_height,
    )
}
pub(super) fn content_bounds(bounds: Rect, theme: Theme) -> Rect {
    let b = theme.border_width as i32;
    Rect::new(
        bounds.x + b,
        bounds.y + theme.title_height as i32 + b,
        bounds.width.saturating_sub(theme.border_width * 2),
        bounds
            .height
            .saturating_sub(theme.title_height + theme.border_width),
    )
}
pub(super) fn resize_corner(bounds: Rect) -> Rect {
    Rect::new(
        bounds
            .x
            .saturating_add(bounds.width as i32)
            .saturating_sub(12),
        bounds
            .y
            .saturating_add(bounds.height as i32)
            .saturating_sub(12),
        12,
        12,
    )
}
pub(super) fn start_button(screen: Rect) -> Rect {
    Rect::new(
        screen.x + 8,
        screen.y + screen.height.saturating_sub(TASKBAR_HEIGHT) as i32 + 5,
        92,
        30,
    )
}
pub(super) fn taskbar_bounds(screen: Rect) -> Rect {
    Rect::new(
        screen.x,
        screen.y + screen.height.saturating_sub(TASKBAR_HEIGHT) as i32,
        screen.width,
        TASKBAR_HEIGHT.min(screen.height),
    )
}
pub(super) fn start_menu_bounds(screen: Rect) -> Rect {
    let rows = crate::applications::BUILTIN_APPLICATIONS.len() as u32;
    let height = rows
        .saturating_mul(30)
        .saturating_add(14)
        .min(screen.height.saturating_sub(TASKBAR_HEIGHT));
    Rect::new(
        screen.x + 8,
        screen.y + screen.height.saturating_sub(TASKBAR_HEIGHT) as i32 - height as i32,
        220,
        height,
    )
}
#[cfg(test)]
pub(super) fn start_menu_item(screen: Rect, p: Point) -> Option<usize> {
    let menu = start_menu_bounds(screen);
    if !menu.contains(p) {
        return None;
    }
    let row = (p.y - menu.y - 6) / 30;
    (0..crate::applications::BUILTIN_APPLICATIONS.len() as i32)
        .contains(&row)
        .then_some(row as usize)
}
fn draw_start_menu(
    surface: &mut Surface<'_>,
    screen: Rect,
    items: &[MenuItem],
    selected: Option<usize>,
    theme: Theme,
) {
    let menu = menu_bounds_for(
        screen,
        MenuKind::Start,
        Point {
            x: screen.x,
            y: screen.y,
        },
        items.len(),
    );
    surface.fill_rect(menu, theme.window);
    surface.stroke_rect(menu, 2, theme.frame);
    for (index, item) in items.iter().enumerate() {
        let row = Rect::new(
            menu.x + 6,
            menu.y + 6 + index as i32 * 30,
            menu.width - 12,
            28,
        );
        draw_button(
            surface,
            row,
            " ",
            theme,
            if !item.enabled {
                VisualState::Disabled
            } else if selected == Some(index) {
                VisualState::Hovered
            } else {
                VisualState::Normal
            },
        );
        let app_id = crate::applications::BUILTIN_APPLICATIONS
            .get(index)
            .map_or(0, |app| app.id);
        draw_menu_icon(
            surface,
            Rect::new(row.x + 7, row.y + 5, 18, 18),
            app_id,
            theme,
        );
        let label_x = row.x + 34;
        let label_width = row.x + row.width as i32 - label_x - 5;
        let size = if TextSize::Display.line_height() <= row.height as i32 - 4
            && text_width(item.label, TextSize::Display) <= label_width.max(0) as u32
        {
            TextSize::Display
        } else {
            TextSize::Compact
        };
        surface.text_sized(
            label_x,
            row.y + ((row.height as i32 - size.line_height()).max(0) / 2),
            item.label,
            theme.text,
            size,
        );
    }
}

fn draw_menu_icon(surface: &mut Surface<'_>, bounds: Rect, app_id: u16, theme: Theme) {
    let color = match app_id {
        1 | 2 | 3 => theme.title_active,
        4 | 7 => theme.frame,
        5 | 6 | 8 => theme.focus,
        _ => theme.title_inactive,
    };
    surface.fill_rect(bounds, color);
    match app_id {
        3 => {
            for row in 0..2 {
                for column in 0..2 {
                    surface.fill_rect(
                        Rect::new(bounds.x + 4 + column * 6, bounds.y + 4 + row * 6, 3, 3),
                        theme.window,
                    );
                }
            }
        }
        4 | 7 => {
            for row in [4, 8, 12] {
                surface.hline(bounds.x + 4, bounds.y + row, 10, theme.window);
            }
        }
        5 => surface.text(bounds.x + 6, bounds.y + 5, "i", theme.window),
        6 => {
            surface.hline(bounds.x + 4, bounds.y + 8, 10, theme.window);
            surface.vline(bounds.x + 9, bounds.y + 3, 10, theme.window);
        }
        8 => {
            surface.fill_rect(Rect::new(bounds.x + 3, bounds.y + 5, 12, 9), theme.window);
            surface.fill_rect(Rect::new(bounds.x + 4, bounds.y + 7, 10, 5), color);
        }
        id if (10..=13).contains(&id) => {
            surface.text(bounds.x + 5, bounds.y + 5, "D", theme.window)
        }
        _ => surface.text(bounds.x + 5, bounds.y + 5, "P", theme.window),
    }
}
pub(super) fn taskbar_window(
    screen: Rect,
    p: Point,
    windows: impl Iterator<Item = Window>,
    offset: usize,
) -> Option<WindowId> {
    let task_y = screen.y + screen.height.saturating_sub(TASKBAR_HEIGHT) as i32 + 5;
    let mut x = screen.x + 112;
    for w in windows.skip(offset).take(taskbar_capacity(screen)) {
        let rect = Rect::new(x, task_y, 112, 30);
        if rect.contains(p) {
            return Some(w.id);
        }
        x += 116;
    }
    None
}

pub(super) fn taskbar_capacity(screen: Rect) -> usize {
    let usable_end = screen.width.saturating_sub(58);
    let start = 112u32;
    let available = usable_end.saturating_sub(start);
    if available < 112 {
        0
    } else {
        1 + ((available - 112) / 116) as usize
    }
}

pub(super) fn taskbar_previous_button(screen: Rect) -> Rect {
    let y = screen.y + screen.height.saturating_sub(TASKBAR_HEIGHT) as i32 + 5;
    Rect::new(screen.x + screen.width as i32 - 54, y, 22, 30)
}

pub(super) fn taskbar_next_button(screen: Rect) -> Rect {
    let y = screen.y + screen.height.saturating_sub(TASKBAR_HEIGHT) as i32 + 5;
    Rect::new(screen.x + screen.width as i32 - 28, y, 22, 30)
}
fn task_title(window: Window) -> &'static str {
    window.title
}

pub(super) fn taskbar_visual_state(window: Window, focused: Option<WindowId>) -> VisualState {
    if window.state == WindowState::Minimized {
        VisualState::Disabled
    } else if focused == Some(window.id) {
        VisualState::Focused
    } else {
        VisualState::Normal
    }
}

pub(super) fn choose_window_bounds(screen: Rect, existing: &[Option<Window>]) -> Rect {
    let width = 380u32.min(screen.width.saturating_sub(32)).max(220);
    let height = 280u32
        .min(screen.height.saturating_sub(TASKBAR_HEIGHT + 16))
        .max(150);
    let left = screen.x.saturating_add(16);
    let right = screen
        .x
        .saturating_add(screen.width.saturating_sub(width).min(i32::MAX as u32) as i32)
        .saturating_sub(16);
    let center = screen
        .x
        .saturating_add((screen.width.saturating_sub(width) / 2) as i32);
    let top = screen.y.saturating_add(16);
    let lower = screen
        .y
        .saturating_add(screen.height.saturating_sub(TASKBAR_HEIGHT + height + 16) as i32)
        .max(top);
    let candidates = [
        Rect::new(center, top, width, height),
        Rect::new(left, top, width, height),
        Rect::new(right, top, width, height),
        Rect::new(center, lower, width, height),
        Rect::new(left, lower, width, height),
        Rect::new(right, lower, width, height),
    ];
    let mut best = candidates[0];
    let mut best_overlap = u64::MAX;
    for candidate in candidates {
        let overlap = existing
            .iter()
            .flatten()
            .filter(|window| window.visible && window.state != WindowState::Minimized)
            .filter_map(|window| candidate.intersection(window.bounds))
            .map(|intersection| intersection.width as u64 * intersection.height as u64)
            .sum();
        if overlap < best_overlap {
            best = candidate;
            best_overlap = overlap;
        }
    }
    best
}

pub(super) fn cursor_bounds(p: Point) -> Rect {
    Rect::new(p.x, p.y, 16, 21)
}
pub(super) fn clamp_point(p: Point, screen: Rect) -> Point {
    Point {
        x: (p.x as i64).clamp(
            screen.x as i64,
            (screen.x as i64 + screen.width.saturating_sub(1) as i64).max(screen.x as i64),
        ) as i32,
        y: (p.y as i64).clamp(
            screen.y as i64,
            (screen.y as i64 + screen.height.saturating_sub(1) as i64).max(screen.y as i64),
        ) as i32,
    }
}
fn draw_cursor(surface: &mut Surface<'_>, p: Point) {
    for row in 0..10i32 {
        let width = row + 1;
        surface.hline(p.x, p.y + row, width as u32, Color::BLACK);
        if width > 2 {
            surface.hline(p.x + 1, p.y + row, (width - 2) as u32, Color::WHITE);
        }
    }
    for row in 10..16i32 {
        surface.hline(p.x + 7, p.y + row, 4, Color::BLACK);
        surface.hline(p.x + 8, p.y + row, 2, Color::WHITE);
    }
}
