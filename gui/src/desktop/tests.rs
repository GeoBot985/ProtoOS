use super::*;
use crate::applications::NOTES_VIEWER_APP_ID;
use crate::renderer::{PixelFormat, Surface};
use crate::runtime::RuntimeApplication;

#[test]
fn file_explorer_registry_bridge_keeps_instances_independent_and_opens_owned_documents() {
    let mut desktop = InteractiveDesktop::new(Rect::new(0, 0, 800, 600));
    let first = match desktop.start_menu_action(7) {
        DesktopNotice::AppOpened(window) => window,
        other => panic!("File Explorer launch failed: {other:?}"),
    };
    let request = desktop
        .file_explorer_request(first, crate::file_explorer::SIGNAL_REFRESH, 0)
        .unwrap();
    assert_eq!(request.path_len, 0);
    let mut page = crate::file_explorer::Page::EMPTY;
    page.total = 1;
    page.push(crate::file_explorer::Entry::from_utf16(&[b'D' as u16], 0, true).unwrap());
    assert!(desktop.apply_file_explorer_page(first, b"", page));
    let second = match desktop.launch_application(8) {
        DesktopNotice::AppOpened(window) => window,
        other => panic!("second File Explorer launch failed: {other:?}"),
    };
    assert!(desktop.apply_file_explorer_page(second, b"OTHER", crate::file_explorer::Page::EMPTY));
    let first_app = desktop
        .runtime
        .application(desktop.runtime.instance_for_window(first).unwrap())
        .unwrap();
    let second_app = desktop
        .runtime
        .application(desktop.runtime.instance_for_window(second).unwrap())
        .unwrap();
    match first_app {
        NativeApplication::FileExplorer(app) => assert_eq!(app.current_path(), b""),
        _ => panic!("first instance type mismatch"),
    }
    match second_app {
        NativeApplication::FileExplorer(app) => assert_eq!(app.current_path(), b"OTHER"),
        _ => panic!("second instance type mismatch"),
    }
    let viewer = desktop
        .open_readonly_document("actual.txt", b"contents\r\n")
        .unwrap();
    let viewer_app = desktop
        .runtime
        .application(desktop.runtime.instance_for_window(viewer).unwrap())
        .unwrap();
    assert!(matches!(viewer_app, NativeApplication::DocumentViewer(_)));
}

#[test]
fn explorer_pending_double_click_is_cancelled_when_desktop_focus_is_lost() {
    let screen = Rect::new(0, 0, 800, 600);
    let mut desktop = InteractiveDesktop::new(screen);
    let window = match desktop.start_menu_action(7) {
        DesktopNotice::AppOpened(window) => window,
        other => panic!("File Explorer launch failed: {other:?}"),
    };
    let mut page = crate::file_explorer::Page::EMPTY;
    page.total = 1;
    page.push(crate::file_explorer::Entry::from_utf16(&[b'A' as u16], 1, false).unwrap());
    assert!(desktop.apply_file_explorer_page(window, b"", page));
    let bounds = desktop.windows.get(window).unwrap().bounds;
    let row = Point {
        x: bounds.x + 20,
        y: bounds.y + Theme::BLUE.title_height as i32 + 92,
    };
    let _ = click(&mut desktop, row);
    assert!(desktop.double_click_pending());
    let outside = Point { x: 790, y: 590 };
    desktop.handle(Event::PointerButton {
        position: outside,
        pressed: true,
    });
    assert!(!desktop.double_click_pending());
    for _ in 0..DOUBLE_CLICK_TICKS {
        desktop.advance_double_click_tick();
    }
    assert!(!desktop.double_click_pending());
}

#[test]
fn gui07_document_open_rejects_full_runtime_without_losing_explorers() {
    let mut desktop = InteractiveDesktop::new(Rect::new(0, 0, 800, 600));
    let mut windows = [WindowId(0); APP_INSTANCE_CAPACITY];
    for (index, slot) in windows.iter_mut().enumerate() {
        let window = match desktop.launch_application(8) {
            DesktopNotice::AppOpened(window) => window,
            other => panic!("Explorer {index} failed before capacity: {other:?}"),
        };
        *slot = window;
        let path: &[u8] = if index % 2 == 0 { b"LEFT" } else { b"RIGHT" };
        assert!(desktop.apply_file_explorer_page(window, path, crate::file_explorer::Page::EMPTY));
    }

    assert_eq!(desktop.runtime.active_instances(), APP_INSTANCE_CAPACITY);
    let open_windows = desktop.windows.windows().count();
    assert_eq!(open_windows, APP_INSTANCE_CAPACITY + 2);
    assert_eq!(desktop.open_readonly_document("full.txt", b"bounded"), None);
    assert_eq!(desktop.runtime.active_instances(), APP_INSTANCE_CAPACITY);
    assert_eq!(desktop.windows.windows().count(), open_windows);
    for (index, window) in windows.iter().enumerate() {
        let instance = desktop.runtime.instance_for_window(*window).unwrap();
        let NativeApplication::FileExplorer(explorer) =
            desktop.runtime.application(instance).unwrap()
        else {
            panic!("Explorer {index} changed application type after rejected open");
        };
        let expected_path: &[u8] = if index % 2 == 0 { b"LEFT" } else { b"RIGHT" };
        assert_eq!(explorer.current_path(), expected_path);
    }

    desktop.close_window(windows[0]).unwrap();
    let recovered = desktop
        .open_readonly_document("recovered.txt", b"bounded")
        .expect("closing an Explorer must release capacity for a viewer");
    assert!(matches!(
        desktop
            .runtime
            .application(desktop.runtime.instance_for_window(recovered).unwrap())
            .unwrap(),
        NativeApplication::DocumentViewer(_)
    ));
    assert_eq!(desktop.runtime.active_instances(), APP_INSTANCE_CAPACITY);
}

#[test]
fn taskbar_distinguishes_focused_inactive_and_minimized_windows() {
    let screen = Rect::new(0, 0, 640, 480);
    let mut windows = WindowManager::<4>::new(screen);
    windows
        .open(WindowId(40), "First", Rect::new(20, 20, 200, 120))
        .unwrap();
    windows
        .open(WindowId(41), "Second", Rect::new(40, 40, 200, 120))
        .unwrap();
    let focused = windows
        .windows()
        .find(|window| window.id == WindowId(41))
        .unwrap();
    let inactive = windows
        .windows()
        .find(|window| window.id == WindowId(40))
        .unwrap();
    assert_eq!(
        taskbar_visual_state(focused, windows.focused()),
        VisualState::Focused
    );
    assert_eq!(
        taskbar_visual_state(inactive, windows.focused()),
        VisualState::Normal
    );
    windows.minimize(WindowId(40)).unwrap();
    let minimized = windows
        .windows()
        .find(|window| window.id == WindowId(40))
        .unwrap();
    assert_eq!(
        taskbar_visual_state(minimized, windows.focused()),
        VisualState::Disabled
    );
}

#[test]
fn taskbar_navigation_keeps_all_open_windows_reachable() {
    let screen = Rect::new(0, 0, 1280, 720);
    let mut desktop = InteractiveDesktop::new(screen);
    for _ in 0..12 {
        assert!(matches!(
            desktop.launch_application(EDITOR_APP_ID),
            DesktopNotice::AppOpened(_)
        ));
    }
    let capacity = taskbar_capacity(screen);
    assert!(desktop.windows.windows().count() > capacity);

    let next = taskbar_next_button(screen);
    click(
        &mut desktop,
        Point {
            x: next.x + 8,
            y: next.y + 12,
        },
    );
    assert!(desktop.taskbar_offset > 0);
    let first_visible = desktop
        .windows
        .windows()
        .nth(desktop.taskbar_offset)
        .unwrap()
        .id;
    let task = Point {
        x: screen.x + 112 + 8,
        y: screen.y + screen.height as i32 - 20,
    };
    click(&mut desktop, task);
    assert_eq!(desktop.focused(), Some(first_visible));

    let previous = taskbar_previous_button(screen);
    click(
        &mut desktop,
        Point {
            x: previous.x + 8,
            y: previous.y + 12,
        },
    );
    assert_eq!(desktop.taskbar_offset, 0);
}

#[test]
fn selecting_a_window_or_taskbar_item_clears_desktop_shortcut_selection() {
    let screen = Rect::new(0, 0, 1280, 720);
    let mut desktop = InteractiveDesktop::new(screen);
    let app = match desktop.launch_application(COUNTER_APP_ID) {
        DesktopNotice::AppOpened(window) => window,
        other => panic!("Counter launch failed: {other:?}"),
    };
    let icon = DesktopIcon::Counter.bounds(screen);
    let icon_point = Point {
        x: icon.x + 10,
        y: icon.y + 10,
    };
    let _ = click(&mut desktop, icon_point);
    assert_eq!(desktop.selected_icon(), Some(DesktopIcon::Counter));

    let app_bounds = desktop.windows.get(app).unwrap().bounds;
    let app_point = Point {
        x: app_bounds.x + 30,
        y: app_bounds.y + 40,
    };
    let _ = click(&mut desktop, app_point);
    assert_eq!(desktop.selected_icon(), None);

    let _ = click(&mut desktop, icon_point);
    assert_eq!(desktop.selected_icon(), Some(DesktopIcon::Counter));
    let taskbar_point = Point {
        x: screen.x + 112 + 10,
        y: screen.y + screen.height as i32 - 20,
    };
    let _ = click(&mut desktop, taskbar_point);
    assert_eq!(desktop.selected_icon(), None);
}

#[test]
fn new_windows_choose_the_least_overlapping_deterministic_position() {
    let screen = Rect::new(0, 0, 1280, 720);
    let mut windows = WindowManager::<4>::new(screen);
    windows
        .open(WindowId(40), "Center", Rect::new(450, 16, 380, 280))
        .unwrap();
    let existing = [windows.windows().next()];
    let placed = choose_window_bounds(screen, &existing);
    assert_eq!(placed, Rect::new(16, 16, 380, 280));
    assert_eq!(
        placed.intersection(windows.windows().next().unwrap().bounds),
        None
    );
    assert_eq!(choose_window_bounds(screen, &existing), placed);
}

#[test]
fn desktop_window_manager_drives_drag_focus_close_damage_and_theme() {
    let screen = Rect::new(0, 0, 640, 480);
    let mut d = InteractiveDesktop::new(screen);
    let mut bytes = vec![0; 640 * 480 * 3];
    let mut s = Surface::new(&mut bytes, 640, 480, 640 * 3, PixelFormat::Rgb888).unwrap();
    assert!(d.compose(&mut s));
    assert!(!d.compose(&mut s));
    let before = d.windows.get(WELCOME).unwrap().bounds;
    d.handle(Event::PointerButton {
        position: Point {
            x: before.x + 80,
            y: before.y + 12,
        },
        pressed: true,
    });
    d.handle(Event::PointerMove(Point {
        x: before.x + 130,
        y: before.y + 60,
    }));
    d.handle(Event::PointerButton {
        position: Point {
            x: before.x + 130,
            y: before.y + 60,
        },
        pressed: false,
    });
    let moved = d.windows.get(WELCOME).unwrap().bounds;
    assert_eq!(moved.x, before.x + 50);
    assert_eq!(moved.y, before.y + 48);
    assert!(d.compose(&mut s));
    assert!(!d.compose(&mut s));
    let minimize = title_controls(moved)[0].unwrap().1;
    d.handle(Event::PointerButton {
        position: Point {
            x: minimize.x + 2,
            y: minimize.y + 2,
        },
        pressed: true,
    });
    d.handle(Event::PointerButton {
        position: Point {
            x: minimize.x + 2,
            y: minimize.y + 2,
        },
        pressed: false,
    });
    assert_eq!(
        d.windows.get(WELCOME).unwrap().state,
        WindowState::Minimized
    );
    let taskbar = Rect::new(112, 445, 112, 30);
    d.handle(Event::PointerButton {
        position: Point {
            x: taskbar.x + 4,
            y: taskbar.y + 4,
        },
        pressed: true,
    });
    d.handle(Event::PointerButton {
        position: Point {
            x: taskbar.x + 4,
            y: taskbar.y + 4,
        },
        pressed: false,
    });
    assert_eq!(d.windows.get(WELCOME).unwrap().state, WindowState::Normal);
    let maximize = title_controls(moved)[1].unwrap().1;
    d.handle(Event::PointerButton {
        position: Point {
            x: maximize.x + 2,
            y: maximize.y + 2,
        },
        pressed: true,
    });
    d.handle(Event::PointerButton {
        position: Point {
            x: maximize.x + 2,
            y: maximize.y + 2,
        },
        pressed: false,
    });
    assert_eq!(
        d.windows.get(WELCOME).unwrap().state,
        WindowState::Maximized
    );
    let restore = title_controls(screen)[1].unwrap().1;
    d.handle(Event::PointerButton {
        position: Point {
            x: restore.x + 2,
            y: restore.y + 2,
        },
        pressed: true,
    });
    d.handle(Event::PointerButton {
        position: Point {
            x: restore.x + 2,
            y: restore.y + 2,
        },
        pressed: false,
    });
    assert_eq!(d.windows.get(WELCOME).unwrap().bounds, moved);
    let close = title_controls(moved)[2].unwrap().1;
    d.handle(Event::PointerButton {
        position: Point {
            x: close.x + 2,
            y: close.y + 2,
        },
        pressed: true,
    });
    d.handle(Event::PointerButton {
        position: Point {
            x: close.x + 2,
            y: close.y + 2,
        },
        pressed: false,
    });
    assert!(d.windows.get(WELCOME).is_none());
}
#[test]
fn start_menu_theme_switch_and_taskbar_restore_are_stateful() {
    let screen = Rect::new(0, 0, 640, 480);
    let mut d = InteractiveDesktop::new(screen);
    let start = start_button(screen);
    d.handle(Event::PointerButton {
        position: Point {
            x: start.x + 4,
            y: start.y + 4,
        },
        pressed: true,
    });
    d.handle(Event::PointerButton {
        position: Point {
            x: start.x + 4,
            y: start.y + 4,
        },
        pressed: false,
    });
    assert!(d.start_menu);
    let item = Rect::new(10, start_menu_bounds(screen).y + 6 + 3 * 30 + 4, 150, 20);
    d.handle(Event::PointerButton {
        position: Point {
            x: item.x,
            y: item.y,
        },
        pressed: true,
    });
    d.handle(Event::PointerButton {
        position: Point {
            x: item.x,
            y: item.y,
        },
        pressed: false,
    });
    assert_eq!(d.focused(), Some(SETTINGS));
    let settings = d.windows.get(SETTINGS).unwrap();
    let switch = Rect::new(
        content_bounds(settings.bounds, Theme::get(d.theme)).x + 14,
        content_bounds(settings.bounds, Theme::get(d.theme)).y + 42,
        190,
        30,
    );
    d.handle(Event::PointerButton {
        position: Point {
            x: switch.x + 4,
            y: switch.y + 4,
        },
        pressed: true,
    });
    d.handle(Event::PointerButton {
        position: Point {
            x: switch.x + 4,
            y: switch.y + 4,
        },
        pressed: false,
    });
    assert_eq!(d.theme, ThemeId::Classic);
    assert!(!d.start_menu);
    d.windows.minimize(SETTINGS).unwrap();
    d.handle(Event::PointerButton {
        position: Point { x: 250, y: 445 },
        pressed: true,
    });
    d.handle(Event::PointerButton {
        position: Point { x: 250, y: 445 },
        pressed: false,
    });
    assert!(d.windows.get(SETTINGS).unwrap().visible);
}

#[test]
fn notes_viewer_launches_from_the_shared_registry_and_owns_independent_instances() {
    let mut desktop = InteractiveDesktop::new(Rect::new(0, 0, 800, 600));
    assert_eq!(
        start_menu_item(
            Rect::new(0, 0, 800, 600),
            Point {
                x: 20,
                y: start_menu_bounds(Rect::new(0, 0, 800, 600)).y + 6 + 6 * 30 + 10,
            },
        ),
        Some(6)
    );
    let first = match desktop.start_menu_action(6) {
        DesktopNotice::AppOpened(window) => window,
        other => panic!("Notes Viewer launch failed: {other:?}"),
    };
    let second = match desktop.start_menu_action(6) {
        DesktopNotice::AppOpened(window) => window,
        other => panic!("second Notes Viewer launch failed: {other:?}"),
    };
    assert_ne!(first, second);
    assert_eq!(desktop.runtime.active_instances(), 2);
    let first_instance = desktop.runtime.instance_for_window(first).unwrap();
    let second_instance = desktop.runtime.instance_for_window(second).unwrap();
    assert_eq!(desktop.runtime.application_id(first_instance), Ok(7));
    assert_eq!(desktop.runtime.application_id(second_instance), Ok(7));
    assert!(matches!(
        desktop.runtime.application(first_instance),
        Ok(NativeApplication::Notes(_))
    ));
    assert!(matches!(
        desktop.runtime.application(second_instance),
        Ok(NativeApplication::Notes(_))
    ));

    let original = desktop.windows.get(second).unwrap().bounds;
    let corner = Point {
        x: original.x + original.width as i32 - 6,
        y: original.y + original.height as i32 - 6,
    };
    desktop.handle(Event::PointerButton {
        position: corner,
        pressed: true,
    });
    desktop.handle(Event::PointerMove(Point {
        x: corner.x,
        y: corner.y - 140,
    }));
    desktop.handle(Event::PointerButton {
        position: Point {
            x: corner.x,
            y: corner.y - 140,
        },
        pressed: false,
    });
    let resized = desktop.windows.get(second).unwrap().bounds;
    assert!(resized.height < original.height);
    assert_eq!(
        desktop
            .runtime
            .application(second_instance)
            .unwrap()
            .bounds(),
        resized
    );
}

#[test]
fn twenty_window_desktop_stress_repaints_exposed_stacks_and_removes_lifecycle_state() {
    let screen = Rect::new(0, 0, 800, 600);
    let mut desktop = InteractiveDesktop::new(screen);
    for raw in 100..118 {
        desktop
            .windows
            .open(WindowId(raw), "Stress", Rect::new(80, 70, 360, 260))
            .unwrap();
    }
    assert_eq!(desktop.windows.windows().count(), 20);
    assert_eq!(
        desktop.windows.hit_test(Point { x: 100, y: 100 }),
        Some(WindowId(117))
    );
    let mut pixels = vec![0u8; screen.width as usize * screen.height as usize * 3];
    let mut surface = Surface::new(
        &mut pixels,
        screen.width,
        screen.height,
        screen.width as usize * 3,
        crate::renderer::PixelFormat::Rgb888,
    )
    .unwrap();
    assert!(desktop.compose(&mut surface));
    desktop.windows.move_to(WindowId(117), 500, 400).unwrap();
    assert_eq!(
        desktop.windows.hit_test(Point { x: 100, y: 100 }),
        Some(WindowId(116))
    );
    assert!(desktop.compose(&mut surface));
    desktop.windows.close(WindowId(117)).unwrap();
    assert_eq!(desktop.windows.focused(), Some(WindowId(116)));
    assert_eq!(desktop.windows.windows().count(), 19);
    assert!(desktop.compose(&mut surface));
    assert!(desktop.paint_stats().damage_repaints > 0);
}

#[test]
fn closing_focused_non_overlapping_window_repaints_promoted_title_bar_only() {
    let screen = Rect::new(0, 0, 800, 600);
    let mut desktop = InteractiveDesktop::new(screen);
    desktop.windows.close(WELCOME).unwrap();
    desktop.windows.close(SETTINGS).unwrap();
    let mut pixels = vec![0u8; screen.width as usize * screen.height as usize * 3];
    let mut surface = Surface::new(
        &mut pixels,
        screen.width,
        screen.height,
        screen.width as usize * 3,
        PixelFormat::Rgb888,
    )
    .unwrap();
    assert!(desktop.compose(&mut surface));
    let initial_full_repaints = desktop.paint_stats().full_screen_repaints;

    let first = Rect::new(40, 40, 220, 160);
    let second = Rect::new(360, 40, 220, 160);
    desktop.windows.open(WindowId(100), "First", first).unwrap();
    desktop
        .windows
        .open(WindowId(101), "Second", second)
        .unwrap();
    assert!(desktop.compose(&mut surface));

    // This title-bar pixel is clear of the label and window controls.
    let first_title_pixel = (48usize * screen.width as usize + 170) * 3;
    assert_eq!(
        &surface.buffer()[first_title_pixel..first_title_pixel + 3],
        &[
            Theme::BLUE.title_inactive.r,
            Theme::BLUE.title_inactive.g,
            Theme::BLUE.title_inactive.b
        ]
    );
    let before_close = desktop.paint_stats();
    desktop.windows.close(WindowId(101)).unwrap();
    assert_eq!(desktop.focused(), Some(WindowId(100)));
    assert!(desktop.compose(&mut surface));
    assert_eq!(
        &surface.buffer()[first_title_pixel..first_title_pixel + 3],
        &[
            Theme::BLUE.title_active.r,
            Theme::BLUE.title_active.g,
            Theme::BLUE.title_active.b
        ]
    );
    let after_close = desktop.paint_stats();
    assert_eq!(after_close.full_screen_repaints, initial_full_repaints);
    assert_eq!(
        after_close.full_screen_repaints,
        before_close.full_screen_repaints
    );
    assert!(after_close.damage_repaints > before_close.damage_repaints);
}

#[test]
fn runtime_desktop_routes_mixed_app_input_and_cleans_only_the_closed_instance() {
    let screen = Rect::new(0, 0, 800, 600);
    let mut desktop = InteractiveDesktop::new(screen);
    let counter = match desktop.launch_application(COUNTER_APP_ID) {
        DesktopNotice::AppOpened(window) => window,
        other => panic!("counter launch failed: {other:?}"),
    };
    let calculator = match desktop.launch_application(CALCULATOR_APP_ID) {
        DesktopNotice::AppOpened(window) => window,
        other => panic!("calculator launch failed: {other:?}"),
    };
    let editor = match desktop.launch_application(EDITOR_APP_ID) {
        DesktopNotice::AppOpened(window) => window,
        other => panic!("editor launch failed: {other:?}"),
    };
    assert_eq!(desktop.runtime.active_instances(), 3);
    let counter_instance = desktop.runtime.instance_for_window(counter).unwrap();
    let calculator_instance = desktop.runtime.instance_for_window(calculator).unwrap();
    let editor_instance = desktop.runtime.instance_for_window(editor).unwrap();
    assert_eq!(
        desktop.runtime.application_id(counter_instance),
        Ok(COUNTER_APP_ID)
    );
    assert_eq!(
        desktop.runtime.application_id(calculator_instance),
        Ok(CALCULATOR_APP_ID)
    );
    assert_eq!(
        desktop.runtime.application_id(editor_instance),
        Ok(EDITOR_APP_ID)
    );

    desktop.windows.focus(editor).unwrap();
    let editor_window = desktop.windows.get(editor).unwrap();
    let content = content_bounds(editor_window.bounds, Theme::get(desktop.theme));
    let input = Point {
        x: content.x + 20,
        y: content.y + 42,
    };
    desktop.handle(Event::PointerButton {
        position: input,
        pressed: true,
    });
    desktop.handle(Event::PointerButton {
        position: input,
        pressed: false,
    });
    desktop.handle(Event::Key {
        key: Key::Character('Q'),
        pressed: true,
    });
    assert!(matches!(
        desktop.runtime.application(editor_instance),
        Ok(NativeApplication::Editor(app)) if app.text() == "Q"
    ));

    desktop.windows.focus(calculator).unwrap();
    desktop.handle(Event::Key {
        key: Key::Character('R'),
        pressed: true,
    });
    assert!(matches!(
        desktop.runtime.application(editor_instance),
        Ok(NativeApplication::Editor(app)) if app.text() == "Q"
    ));

    desktop
        .runtime
        .post_event(calculator_instance, Event::InputReset)
        .unwrap();
    assert_eq!(
        desktop.close_window(calculator),
        Some(DesktopNotice::WindowClosed(calculator))
    );
    assert_eq!(desktop.runtime.active_instances(), 2);
    assert_eq!(desktop.runtime.instance_for_window(calculator), None);
    assert_eq!(
        desktop.runtime.application_id(calculator_instance),
        Err(crate::runtime::RuntimeError::StaleInstance)
    );
    assert_eq!(
        desktop.runtime.instance_for_window(counter),
        Some(counter_instance)
    );
    assert_eq!(
        desktop.runtime.instance_for_window(editor),
        Some(editor_instance)
    );
    assert!(desktop.windows.get(calculator).is_none());
}

#[test]
fn launch_rolls_back_on_window_capacity_and_association_failure() {
    let screen = Rect::new(0, 0, 800, 600);
    let mut full = InteractiveDesktop::new(screen);
    for id in 10..32 {
        full.windows
            .open(
                WindowId(id),
                "Capacity fixture",
                Rect::new(10, 10, 200, 120),
            )
            .unwrap();
    }
    assert_eq!(full.windows.windows().count(), WINDOW_CAPACITY);
    assert_eq!(
        full.launch_application(COUNTER_APP_ID),
        DesktopNotice::AppLaunchFailed(COUNTER_APP_ID)
    );
    assert_eq!(full.runtime.active_instances(), 0);
    assert_eq!(full.windows.windows().count(), WINDOW_CAPACITY);

    let mut association = InteractiveDesktop::new(screen);
    let original_focus = association.focused();
    let occupied_id = WindowId(0x700);
    let original = association.runtime.create_instance(COUNTER_APP_ID).unwrap();
    association
        .runtime
        .associate_window(original, occupied_id)
        .unwrap();
    let rejected = association
        .runtime
        .create_instance(CALCULATOR_APP_ID)
        .unwrap();
    assert_eq!(
        association.attach_application_window(CALCULATOR_APP_ID, rejected, occupied_id),
        DesktopNotice::AppLaunchFailed(CALCULATOR_APP_ID)
    );
    assert_eq!(association.windows.get(occupied_id), None);
    assert_eq!(association.runtime.active_instances(), 1);
    assert_eq!(
        association.runtime.instance_for_window(occupied_id),
        Some(original)
    );
    assert_eq!(association.focused(), original_focus);
}

#[test]
fn six_instances_fill_remaining_window_capacity_and_one_hundred_cycles_release() {
    let screen = Rect::new(0, 0, 800, 600);
    let mut desktop = InteractiveDesktop::new(screen);
    assert_eq!(
        desktop.open_shell_window(ABOUT),
        DesktopNotice::AppOpened(ABOUT)
    );
    let app_ids = [
        COUNTER_APP_ID,
        CALCULATOR_APP_ID,
        EDITOR_APP_ID,
        NOTES_VIEWER_APP_ID,
    ];
    let mut opened = [WindowId(0); APP_INSTANCE_CAPACITY];
    for index in 0..APP_INSTANCE_CAPACITY {
        let app_id = app_ids[index % app_ids.len()];
        let window = match desktop.launch_application(app_id) {
            DesktopNotice::AppOpened(window) => window,
            other => panic!("launch {index} failed: {other:?}"),
        };
        opened[index] = window;
    }
    assert_eq!(desktop.runtime.active_instances(), APP_INSTANCE_CAPACITY);
    assert_eq!(desktop.windows.windows().count(), WINDOW_CAPACITY);
    assert_eq!(
        desktop.launch_application(COUNTER_APP_ID),
        DesktopNotice::AppLaunchFailed(COUNTER_APP_ID)
    );
    for window in opened {
        assert!(desktop.close_window(window).is_some());
    }
    assert_eq!(desktop.runtime.active_instances(), 0);
    assert_eq!(desktop.windows.windows().count(), SHELL_WINDOW_CAPACITY);

    let mut previous_instance = None;
    for cycle in 0..100 {
        let app_id = app_ids[cycle % app_ids.len()];
        let window = match desktop.launch_application(app_id) {
            DesktopNotice::AppOpened(window) => window,
            other => panic!("repeated launch failed: {other:?}"),
        };
        let instance = desktop.runtime.instance_for_window(window).unwrap();
        if let Some(previous) = previous_instance {
            assert_ne!(
                instance, previous,
                "a reused runtime slot must advance generation"
            );
            assert_eq!(
                desktop.runtime.application_id(previous),
                Err(crate::runtime::RuntimeError::StaleInstance)
            );
        }
        assert_eq!(desktop.runtime.pending_events(instance), Ok(0));
        for _ in 0..APP_EVENT_QUEUE_CAPACITY {
            desktop
                .runtime
                .post_event(instance, Event::InputReset)
                .unwrap();
        }
        assert_eq!(
            desktop.runtime.pending_events(instance),
            Ok(APP_EVENT_QUEUE_CAPACITY)
        );
        assert_eq!(
            desktop.runtime.post_event(instance, Event::InputReset),
            Err(crate::runtime::RuntimeError::EventQueueFull)
        );
        assert_eq!(
            desktop.close_window(window),
            Some(DesktopNotice::WindowClosed(window))
        );
        assert_eq!(desktop.runtime.active_instances(), 0);
        assert_eq!(desktop.runtime.instance_for_window(window), None);
        assert_eq!(
            desktop.runtime.pending_events(instance),
            Err(crate::runtime::RuntimeError::StaleInstance)
        );
        previous_instance = Some(instance);
    }
}

#[test]
fn native_desktop_counter_uses_the_common_application_event_model() {
    let screen = Rect::new(0, 0, 800, 600);
    let mut desktop = InteractiveDesktop::new(screen);
    let start = start_button(screen);
    for pressed in [true, false] {
        desktop.handle(Event::PointerButton {
            position: Point {
                x: start.x + 10,
                y: start.y + 10,
            },
            pressed,
        });
    }
    let item = Point {
        x: 30,
        y: start_menu_bounds(screen).y + 6 + 5 * 30 + 14,
    };
    let window = match desktop.handle(Event::PointerButton {
        position: item,
        pressed: true,
    }) {
        Some(DesktopNotice::AppOpened(window)) => window,
        other => panic!("counter launch failed: {other:?}"),
    };
    desktop.handle(Event::PointerButton {
        position: item,
        pressed: false,
    });
    let instance = desktop.runtime.instance_for_window(window).unwrap();
    let bounds = match desktop.runtime.application(instance).unwrap() {
        NativeApplication::Counter(counter) => counter.button_bounds(Theme::get(desktop.theme)),
        _ => panic!("counter window associated with another application"),
    };
    let point = Point {
        x: bounds.x + bounds.width as i32 / 2,
        y: bounds.y + bounds.height as i32 / 2,
    };
    desktop.handle(Event::PointerButton {
        position: point,
        pressed: true,
    });
    assert!(matches!(
        desktop.handle(Event::PointerButton {
            position: point,
            pressed: false
        }),
        Some(DesktopNotice::ApplicationSignal {
            window: found_window,
            application: 6,
            code: 2,
            value: 1,
        }) if found_window == window
    ));
    desktop.handle(Event::PointerButton {
        position: point,
        pressed: true,
    });
    assert!(matches!(
        desktop.handle(Event::PointerButton {
            position: point,
            pressed: false
        }),
        Some(DesktopNotice::ApplicationSignal { value: 2, .. })
    ));
}

#[test]
fn counter_increment_bounds_match_gui_acceptance_display_geometry() {
    let mut desktop = InteractiveDesktop::new(Rect::new(0, 0, 1280, 720));
    desktop.theme = ThemeId::Classic;
    assert_eq!(
        crate::applications::BUILTIN_APPLICATIONS.len(),
        if cfg!(feature = "dos-console") {
            12
        } else if cfg!(feature = "dos-hello") {
            9
        } else {
            8
        }
    );
    assert_eq!(
        crate::applications::BUILTIN_APPLICATIONS[5].id,
        COUNTER_APP_ID
    );
    let window = match desktop.launch_application(COUNTER_APP_ID) {
        DesktopNotice::AppOpened(window) => window,
        other => panic!("counter launch failed: {other:?}"),
    };
    assert_eq!(
        desktop.windows.get(window).unwrap().bounds,
        Rect::new(16, 384, 380, 280)
    );
    let instance = desktop.runtime.instance_for_window(window).unwrap();
    let bounds = match desktop.runtime.application(instance).unwrap() {
        NativeApplication::Counter(counter) => counter.button_bounds(Theme::get(desktop.theme)),
        _ => panic!("counter window associated with another application"),
    };
    assert_eq!(bounds, Rect::new(117, 580, 52, 30));
    let blue_bounds = match desktop.runtime.application(instance).unwrap() {
        NativeApplication::Counter(counter) => counter.button_bounds(Theme::BLUE),
        _ => unreachable!(),
    };
    assert_eq!(blue_bounds, Rect::new(118, 582, 52, 30));
}

#[cfg(feature = "dos-hello")]
#[test]
fn dos_hello_runs_the_fixture_in_a_managed_window_and_relaunches_cleanly() {
    let _guard = crate::dos_execution::test_guard();
    let mut desktop = InteractiveDesktop::new(Rect::new(0, 0, 1280, 720));
    let first = match desktop.start_menu_action(8) {
        DesktopNotice::AppOpened(window) => window,
        other => panic!("DOS Hello launch failed: {other:?}"),
    };
    assert_eq!(desktop.windows.get(first).unwrap().title, "DOS — Hello.COM");
    let result = desktop.dos_hello_result(first).unwrap();
    assert_eq!(
        result.status,
        crate::dos_execution::ExecutionStatus::Completed
    );
    assert_eq!(
        &result.output[..result.output_len],
        crate::dos_execution::DOS_HELLO_OUTPUT
    );
    assert_eq!(result.exit_code, Some(42));
    assert!(result.fixture_loaded);

    assert_eq!(
        desktop.handle(Event::Close { window: first.0 }),
        Some(DesktopNotice::WindowClosed(first))
    );
    let second = match desktop.start_menu_action(8) {
        DesktopNotice::AppOpened(window) => window,
        other => panic!("DOS Hello relaunch failed: {other:?}"),
    };
    assert_ne!(first, second);
    let result = desktop.dos_hello_result(second).unwrap();
    assert_eq!(
        result.status,
        crate::dos_execution::ExecutionStatus::Completed
    );
    assert_eq!(result.instructions, 9);
    assert_eq!(result.exit_code, Some(42));
    assert_eq!(desktop.runtime.active_instances(), 1);
}

#[cfg(feature = "dos-console")]
#[test]
fn dos_console_waits_routes_input_only_to_focus_and_cancels_on_close() {
    let _guard = crate::dos_execution::test_guard();
    let mut desktop = InteractiveDesktop::new(Rect::new(0, 0, 1280, 720));
    let console = match desktop.start_menu_action(9) {
        DesktopNotice::AppOpened(window) => window,
        other => panic!("DOS Console launch failed: {other:?}"),
    };
    assert_eq!(
        desktop.dos_console_session(console).unwrap().status(),
        crate::dos_execution::SessionStatus::Running
    );
    assert_eq!(
        desktop.advance_dos_session().unwrap().1,
        crate::dos_execution::SessionStatus::WaitingForInput
    );
    assert!(crate::dos_execution::workspace_active());

    let calculator = match desktop.launch_application(CALCULATOR_APP_ID) {
        DesktopNotice::AppOpened(window) => window,
        other => panic!("Calculator launch failed: {other:?}"),
    };
    desktop.handle(Event::Key {
        key: Key::Character('X'),
        pressed: true,
    });
    assert_eq!(
        desktop
            .dos_console_session(console)
            .unwrap()
            .accepted_input(),
        0
    );
    desktop.windows.focus(console).unwrap();
    desktop.handle(Event::Key {
        key: Key::Character('A'),
        pressed: true,
    });
    assert_eq!(
        desktop
            .dos_console_session(console)
            .unwrap()
            .accepted_input(),
        1
    );
    assert_eq!(
        desktop.dos_console_session(console).unwrap().queued_input(),
        1
    );
    desktop.windows.focus(calculator).unwrap();

    desktop.close_window(console);
    assert!(!crate::dos_execution::workspace_active());
    let replacement = crate::dos_execution::DosConsoleSession::new();
    assert!(replacement.active());
    drop(replacement);
    assert!(!crate::dos_execution::workspace_active());
}

#[cfg(feature = "dos-console")]
#[test]
fn dos_vga_is_managed_routes_focus_keys_and_cancels_on_close() {
    let _guard = crate::dos_execution::test_guard();
    let mut desktop = InteractiveDesktop::new(Rect::new(0, 0, 1280, 720));
    let window = match desktop.launch_application(crate::applications::DOS_VGA_APP_ID) {
        DesktopNotice::AppOpened(window) => window,
        other => panic!("DOS VGA launch failed: {other:?}"),
    };
    assert_eq!(
        desktop
            .windows()
            .find(|item| item.id == window)
            .unwrap()
            .title,
        "DOS — VGA Demo.COM"
    );
    assert_eq!(
        crate::applications::definition(crate::applications::DOS_VGA_APP_ID)
            .unwrap()
            .menu_label,
        "DOS VGA Demo"
    );
    assert!(desktop.dos_vga_session(window).unwrap().active());
    desktop.handle(Event::Key {
        key: Key::Character('D'),
        pressed: true,
    });
    assert_eq!(desktop.dos_vga_session(window).unwrap().accepted_input(), 1);
    assert!(crate::dos_execution::workspace_active());
    desktop.close_window(window);
    assert!(!crate::dos_execution::workspace_active());
}

#[cfg(feature = "dos-console")]
#[test]
fn dos_compatibility_lab_launches_catalog_runs_and_reuses_after_expected_failure() {
    use crate::dos_execution::{ExpectationResult, ObservedOutcome, SessionStatus};
    let _guard = crate::dos_execution::test_guard();
    let mut desktop = InteractiveDesktop::new(Rect::new(0, 0, 1280, 720));
    let lab = match desktop.start_menu_action(11) {
        DesktopNotice::AppOpened(window) => window,
        other => panic!("DOS Compatibility Lab launch failed: {other:?}"),
    };
    assert_eq!(
        desktop
            .windows()
            .find(|window| window.id == lab)
            .unwrap()
            .title,
        "DOS Compatibility Lab"
    );
    assert_eq!(crate::dos_catalog::CATALOG.len(), 6);
    assert!(desktop.dos_lab_session(lab).is_none());

    let lab_bounds = desktop
        .windows()
        .find(|window| window.id == lab)
        .unwrap()
        .bounds;
    desktop.handle(Event::PointerButton {
        position: Point {
            x: lab_bounds.x + 2 + 250,
            y: lab_bounds.y + 32 + 15,
        },
        pressed: true,
    });
    assert!(crate::dos_execution::workspace_active());
    for _ in 0..8 {
        if desktop.advance_dos_session().is_none() {
            break;
        }
    }
    let hello = desktop.dos_lab_session(lab).unwrap();
    assert_eq!(hello.status(), SessionStatus::Completed);
    assert_eq!(hello.output(), b"Hello from ProtoOS DOS\r\n");
    assert_eq!(hello.exit_code(), Some(42));
    assert_eq!(hello.expectation(), ExpectationResult::Pass);
    assert!(!crate::dos_execution::workspace_active());

    for _ in 0..3 {
        desktop.handle(Event::Key {
            key: Key::Down,
            pressed: true,
        });
    }
    desktop.handle(Event::Key {
        key: Key::Enter,
        pressed: true,
    });
    assert_eq!(
        desktop.advance_dos_session().unwrap().1,
        SessionStatus::Error
    );
    let negative = desktop.dos_lab_session(lab).unwrap();
    assert_eq!(negative.observed(), ObservedOutcome::UnsupportedOpcode);
    assert_eq!(negative.expectation(), ExpectationResult::ExpectedFailure);
    assert_eq!(negative.diagnostic().opcode, Some(0x0f));
    assert!(!crate::dos_execution::workspace_active());

    for _ in 0..3 {
        desktop.handle(Event::Key {
            key: Key::Up,
            pressed: true,
        });
    }
    desktop.handle(Event::Key {
        key: Key::Enter,
        pressed: true,
    });
    for _ in 0..8 {
        if desktop.advance_dos_session().is_none() {
            break;
        }
    }
    assert_eq!(desktop.dos_lab_session(lab).unwrap().exit_code(), Some(42));
    assert!(!crate::dos_execution::workspace_active());
}

#[cfg(feature = "dos-console")]
#[test]
fn protected_dos_lab_instances_receive_distinct_visible_bounds() {
    let mut desktop = InteractiveDesktop::new(Rect::new(0, 0, 1280, 720));
    let first = desktop
        .open_application_by_id(crate::applications::DOS_LAB_APP_ID)
        .expect("first DOS Lab instance should open");
    let second = desktop
        .open_application_by_id(crate::applications::DOS_LAB_APP_ID)
        .expect("second DOS Lab instance should open");
    let first_bounds = desktop
        .windows()
        .find(|window| window.id == first)
        .unwrap()
        .bounds;
    let second_bounds = desktop
        .windows()
        .find(|window| window.id == second)
        .unwrap()
        .bounds;

    assert_eq!(second_bounds.x - first_bounds.x, 32);
    assert_eq!(second_bounds.y - first_bounds.y, 32);
    assert!(first_bounds.intersection(second_bounds).is_some());
    desktop.close_window(second);
    assert!(desktop.windows().any(|window| window.id == first));
    assert!(desktop.runtime.instance_for_window(first).is_some());
}

fn click(desktop: &mut InteractiveDesktop, position: Point) -> Option<DesktopNotice> {
    let pressed = desktop.handle(Event::PointerButton {
        position,
        pressed: true,
    });
    let released = desktop.handle(Event::PointerButton {
        position,
        pressed: false,
    });
    pressed.or(released)
}

#[test]
fn editor_text_focus_survives_switching_between_two_windows() {
    let mut desktop = InteractiveDesktop::new(Rect::new(0, 0, 1280, 720));
    let first = match desktop.launch_application(EDITOR_APP_ID) {
        DesktopNotice::AppOpened(window) => window,
        other => panic!("first editor launch failed: {other:?}"),
    };
    let second = match desktop.launch_application(EDITOR_APP_ID) {
        DesktopNotice::AppOpened(window) => window,
        other => panic!("second editor launch failed: {other:?}"),
    };
    fn field_point(desktop: &InteractiveDesktop, window: WindowId) -> Point {
        let bounds = desktop.windows.get(window).unwrap().bounds;
        let content = content_bounds(bounds, Theme::get(desktop.theme));
        Point {
            x: content.x + 20,
            y: content.y + 42,
        }
    }
    fn type_char(desktop: &mut InteractiveDesktop, character: char) {
        desktop.handle(Event::Key {
            key: Key::Character(character),
            pressed: true,
        });
    }

    let first_field = field_point(&desktop, first);
    click(&mut desktop, first_field);
    type_char(&mut desktop, 'a');
    let second_field = field_point(&desktop, second);
    click(&mut desktop, second_field);
    type_char(&mut desktop, 'b');
    let first_title = {
        let bounds = desktop.windows.get(first).unwrap().bounds;
        Point {
            x: bounds.x + 100,
            y: bounds.y + 13,
        }
    };
    click(&mut desktop, first_title);
    click(&mut desktop, first_field);
    type_char(&mut desktop, 'c');

    fn text(desktop: &InteractiveDesktop, window: WindowId) -> String {
        let instance = desktop.runtime.instance_for_window(window).unwrap();
        match desktop.runtime.application(instance).unwrap() {
            NativeApplication::Editor(editor) => editor.text().to_owned(),
            _ => panic!("window does not own an editor"),
        }
    }
    // Clicking earlier in the line moves the insertion point instead of
    // forcing all typing to append at the end.
    assert_eq!(text(&desktop, first), "ca");
    assert_eq!(text(&desktop, second), "b");
}

#[test]
fn icon_click_selects_second_click_launches_and_keyboard_enter_activates() {
    let screen = Rect::new(0, 0, 1280, 720);
    let mut desktop = InteractiveDesktop::new(screen);
    let counter = DesktopIcon::Counter.bounds(screen);
    let point = Point {
        x: counter.x + 8,
        y: counter.y + 8,
    };
    assert!(matches!(
        click(&mut desktop, point),
        Some(DesktopNotice::IconSelected(DesktopIcon::Counter))
    ));
    assert_eq!(desktop.selected_icon(), Some(DesktopIcon::Counter));
    assert!(desktop.double_click_pending());
    assert!(matches!(
        click(&mut desktop, point),
        Some(DesktopNotice::AppOpened(_))
    ));
    assert!(!desktop.double_click_pending());
    assert_eq!(desktop.runtime.active_instances(), 1);

    let mut keyboard = InteractiveDesktop::new(screen);
    keyboard.handle(Event::PointerButton {
        position: point,
        pressed: true,
    });
    keyboard.handle(Event::Key {
        key: Key::Enter,
        pressed: true,
    });
    assert_eq!(keyboard.runtime.active_instances(), 1);
    assert_eq!(
        keyboard.runtime.application_id(
            keyboard
                .runtime
                .instance_for_window(keyboard.focused().unwrap())
                .unwrap()
        ),
        Ok(COUNTER_APP_ID)
    );
}

#[test]
fn icon_timeout_is_bounded_and_empty_desktop_clears_selection() {
    let screen = Rect::new(0, 0, 1280, 720);
    let mut desktop = InteractiveDesktop::new(screen);
    let bounds = DesktopIcon::Calculator.bounds(screen);
    let point = Point {
        x: bounds.x + 4,
        y: bounds.y + 4,
    };
    click(&mut desktop, point);
    for _ in 0..DOUBLE_CLICK_TICKS {
        desktop.advance_double_click_tick();
    }
    assert!(!desktop.double_click_pending());
    assert_eq!(desktop.runtime.active_instances(), 0);
    assert_eq!(click(&mut desktop, Point { x: 1000, y: 600 }), None);
    assert_eq!(desktop.selected_icon(), None);
}

#[test]
fn reusable_start_and_context_menus_route_mouse_keyboard_and_clamp_to_edges() {
    let screen = Rect::new(0, 0, 800, 600);
    let mut desktop = InteractiveDesktop::new(screen);
    let start = start_button(screen);
    click(
        &mut desktop,
        Point {
            x: start.x + 10,
            y: start.y + 10,
        },
    );
    assert!(desktop.start_menu);
    desktop.handle(Event::Key {
        key: Key::Down,
        pressed: true,
    });
    desktop.handle(Event::Key {
        key: Key::Down,
        pressed: true,
    });
    desktop.handle(Event::Key {
        key: Key::Enter,
        pressed: true,
    });
    assert_eq!(desktop.runtime.active_instances(), 1);
    assert!(!desktop.start_menu);

    let edge = Point { x: 799, y: 559 };
    assert!(matches!(
        desktop.handle(Event::PointerContext { position: edge }),
        Some(DesktopNotice::MenuOpened)
    ));
    let bounds = desktop.menu_bounds();
    assert!(bounds.x >= screen.x && bounds.y >= screen.y);
    assert!(bounds.x as i64 + bounds.width as i64 <= screen.width as i64);
    assert!(bounds.y as i64 + bounds.height as i64 <= screen.height as i64);
    desktop.handle(Event::Key {
        key: Key::Down,
        pressed: true,
    });
    desktop.handle(Event::Key {
        key: Key::Down,
        pressed: true,
    });
    desktop.handle(Event::Key {
        key: Key::Down,
        pressed: true,
    });
    assert!(matches!(
        desktop.handle(Event::Key {
            key: Key::Enter,
            pressed: true
        }),
        Some(DesktopNotice::DialogOpened)
    ));
    assert!(desktop.modal_dialog().is_some());
}

#[test]
fn outside_menu_click_only_dismisses_and_the_next_click_is_delivered() {
    let screen = Rect::new(0, 0, 1280, 720);
    let mut desktop = InteractiveDesktop::new(screen);
    let counter_window = match desktop.launch_application(COUNTER_APP_ID) {
        DesktopNotice::AppOpened(window) => window,
        other => panic!("counter launch failed: {other:?}"),
    };
    let counter_instance = desktop.runtime.instance_for_window(counter_window).unwrap();
    let counter_button = match desktop.runtime.application(counter_instance).unwrap() {
        NativeApplication::Counter(counter) => counter.button_bounds(Theme::get(desktop.theme)),
        _ => panic!("counter window associated with another application"),
    };
    let counter_control = Point {
        x: counter_button.x + counter_button.width as i32 / 2,
        y: counter_button.y + counter_button.height as i32 / 2,
    };
    let shortcut = DesktopIcon::Counter.bounds(screen);
    let shortcut_point = Point {
        x: shortcut.x + 8,
        y: shortcut.y + 8,
    };
    let other_window_bounds = desktop.windows.get(SETTINGS).unwrap().bounds;
    let other_window_title = Point {
        x: other_window_bounds.x + 100,
        y: other_window_bounds.y + 10,
    };
    let start = start_button(screen);
    let taskbar_start = Point {
        x: start.x + 10,
        y: start.y + 10,
    };
    let empty_desktop = Point { x: 1100, y: 120 };

    // Empty desktop, shortcut, app control, taskbar and another window
    // must all remain untouched by the click that dismisses the menu.
    let outside_targets = [
        empty_desktop,
        shortcut_point,
        counter_control,
        taskbar_start,
        other_window_title,
    ];
    for (index, target) in outside_targets.into_iter().enumerate() {
        let expected_notice = if index == 2 {
            // Place a context menu well away from the counter control;
            // its dismissal is checked against the same application path.
            assert_eq!(
                desktop.handle(Event::PointerContext {
                    position: Point { x: 1100, y: 100 }
                }),
                Some(DesktopNotice::MenuOpened)
            );
            DesktopNotice::MenuClosed
        } else {
            desktop.open_start_menu();
            DesktopNotice::StartMenuClosed
        };
        let focused_before = desktop.focused();
        let windows_before = desktop.windows().count();
        assert!(
            !desktop.menu_bounds().contains(target),
            "target {index} inside menu"
        );
        assert_eq!(
            desktop.handle(Event::PointerButton {
                position: target,
                pressed: true,
            }),
            Some(expected_notice),
            "outside target {index} must only dismiss the menu"
        );
        assert!(!desktop.start_menu);
        assert_eq!(desktop.capture, Capture::None);
        assert_eq!(desktop.focused(), focused_before);
        assert_eq!(desktop.windows().count(), windows_before);
        assert_eq!(desktop.runtime.active_instances(), 1);
        assert!(matches!(
            desktop.runtime.application(counter_instance),
            Ok(NativeApplication::Counter(counter))
                if counter.value() == if index > 2 { 1 } else { 0 }
        ));
        assert_eq!(
            desktop.handle(Event::PointerButton {
                position: target,
                pressed: false,
            }),
            None,
            "release after dismissal must not be forwarded"
        );
        if index == 2 {
            assert_eq!(desktop.focused(), Some(counter_window));
            desktop.handle(Event::PointerButton {
                position: counter_control,
                pressed: true,
            });
            let next_app_click = desktop.handle(Event::PointerButton {
                position: counter_control,
                pressed: false,
            });
            assert!(
                matches!(
                    next_app_click,
                    Some(DesktopNotice::ApplicationSignal {
                        window,
                        application: COUNTER_APP_ID,
                        value: 1,
                        ..
                    }) if window == counter_window
                ),
                "independent app click result: {next_app_click:?}"
            );
        }
    }

    // Dismissal never incremented the application; only the independent
    // click above did.
    assert!(matches!(
        desktop.runtime.application(counter_instance),
        Ok(NativeApplication::Counter(counter)) if counter.value() == 1
    ));

    desktop.open_start_menu();
    assert_eq!(
        desktop.handle(Event::Key {
            key: Key::Escape,
            pressed: true,
        }),
        Some(DesktopNotice::StartMenuClosed)
    );

    // A context menu has the same one-click dismissal rule.
    let context_origin = Point { x: 1000, y: 500 };
    assert_eq!(
        desktop.handle(Event::PointerContext {
            position: context_origin
        }),
        Some(DesktopNotice::MenuOpened)
    );
    let context_focus_before = desktop.focused();
    let dismissal_target = Point { x: 1000, y: 120 };
    assert!(!desktop.menu_bounds().contains(dismissal_target));
    assert_eq!(
        desktop.handle(Event::PointerButton {
            position: dismissal_target,
            pressed: true,
        }),
        Some(DesktopNotice::MenuClosed)
    );
    assert_eq!(desktop.focused(), context_focus_before);
    assert_eq!(desktop.capture, Capture::None);
    assert_eq!(
        desktop.handle(Event::PointerButton {
            position: dismissal_target,
            pressed: false,
        }),
        None
    );
}

#[test]
fn modal_dialog_blocks_owner_input_restores_live_focus_and_closes_with_owner() {
    let screen = Rect::new(0, 0, 800, 600);
    let mut desktop = InteractiveDesktop::new(screen);
    let window = match desktop.launch_application(CALCULATOR_APP_ID) {
        DesktopNotice::AppOpened(id) => id,
        other => panic!("{other:?}"),
    };
    let instance = desktop.runtime.instance_for_window(window).unwrap();
    assert!(desktop.open_dialog(Dialog::new(
        DialogKind::Information,
        "About ProtoOS",
        "Modal test",
        Some(window),
        Some(window)
    )));
    assert_eq!(
        desktop.handle(Event::Key {
            key: Key::Character('7'),
            pressed: true
        }),
        None
    );
    assert_eq!(desktop.runtime.pending_events(instance), Ok(0));
    assert_eq!(
        desktop.handle(Event::Key {
            key: Key::Enter,
            pressed: true
        }),
        Some(DesktopNotice::DialogClosed(DialogResult::Accepted))
    );
    assert_eq!(desktop.focused(), Some(window));

    assert!(desktop.open_dialog(Dialog::new(
        DialogKind::Information,
        "About ProtoOS",
        "Owner test",
        Some(window),
        Some(window)
    )));
    desktop.close_window(window);
    assert!(desktop.modal_dialog().is_none());
    assert_ne!(desktop.focused(), Some(window));
}

#[test]
fn display_dialog_renders_in_both_themes_and_exposes_measured_metadata() {
    let screen = Rect::new(0, 0, 640, 480);
    let display = DisplayMetadata {
        width: 640,
        height: 480,
        stride_bytes: 1920,
        pixel_format: "RGB888",
    };
    let dialog = Dialog::new(
        DialogKind::Information,
        "Display Information",
        "Current framebuffer details",
        None,
        None,
    );
    let mut blue = vec![0u8; 640 * 480 * 3];
    let mut classic = vec![0u8; 640 * 480 * 3];
    let mut b = Surface::new(
        &mut blue,
        640,
        480,
        1920,
        crate::renderer::PixelFormat::Rgb888,
    )
    .unwrap();
    let mut c = Surface::new(
        &mut classic,
        640,
        480,
        1920,
        crate::renderer::PixelFormat::Rgb888,
    )
    .unwrap();
    draw_dialog(&mut b, screen, dialog, display, Theme::get(ThemeId::Blue));
    draw_dialog(
        &mut c,
        screen,
        dialog,
        display,
        Theme::get(ThemeId::Classic),
    );
    assert_ne!(b.buffer(), c.buffer());
    assert_eq!(display.width, 640);
    assert_eq!(display.stride_bytes, 1920);
}
