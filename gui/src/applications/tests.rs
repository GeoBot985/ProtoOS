use super::*;

#[test]
fn counter_definition_and_shared_widget_model_increment_once() {
    let mut counter = CounterApplication::new(Rect::new(20, 30, 360, 260)).unwrap();
    let bounds = counter.button_bounds(Theme::CLASSIC);
    let point = Point {
        x: bounds.x + 2,
        y: bounds.y + 2,
    };
    assert_eq!(counter.activate(point, true, Theme::CLASSIC), None);
    assert_eq!(
        counter.activate(point, false, Theme::CLASSIC),
        Some(Action::Activate(2))
    );
    assert_eq!(counter.value(), 1);
    assert_eq!(definition(6).unwrap().identity, "org.protoos.counter");
}

#[test]
fn calculator_and_editor_own_their_behavior_and_bounds() {
    let mut calculator = CalculatorApplication::new();
    calculator.digit(4);
    calculator.add();
    calculator.digit(5);
    calculator.equals();
    assert_eq!(calculator.value(), 9);
    calculator.clear();
    assert_eq!(calculator.value(), 0);
    calculator.digit(9);
    calculator.digit(9);
    calculator.digit(9);
    calculator.digit(9);
    assert_eq!(calculator.value(), 9999);

    let mut editor = TextEditorApplication::new();
    assert!(editor.type_ascii('A'));
    assert!(!editor.type_ascii('λ'));
    assert_eq!(editor.text(), "A");
    assert!(editor.backspace());
    assert!(!editor.backspace());
    assert_eq!(editor.text(), "");
}

#[test]
fn mode13_display_fit_preserves_four_to_three_and_letterboxes() {
    let wide = mode13_display_rect(Rect::new(10, 20, 800, 480));
    assert_eq!(wide, Rect::new(90, 20, 640, 480));
    assert_eq!(wide.width as u64 * 3, wide.height as u64 * 4);
    let square = mode13_display_rect(Rect::new(0, 0, 300, 300));
    assert_eq!(square, Rect::new(0, 37, 300, 225));
    assert_eq!(square.width as u64 * 3, square.height as u64 * 4);
    assert_eq!(
        mode13_display_rect(Rect::new(1, 2, 0, 20)),
        Rect::new(1, 2, 0, 0)
    );
}

#[test]
fn calculator_runtime_instances_keep_arithmetic_and_focus_independent() {
    let mut first = CalculatorInstance::new();
    let mut second = CalculatorInstance::new();
    let theme = Theme::BLUE;
    let tap = |app: &mut CalculatorInstance, index: usize| {
        let (_, bounds) = calculator_controls(app.bounds, theme)[index];
        let position = Point {
            x: bounds.x + bounds.width as i32 / 2,
            y: bounds.y + bounds.height as i32 / 2,
        };
        app.handle_event(
            Event::PointerButton {
                position,
                pressed: true,
            },
            theme,
        );
        app.handle_event(
            Event::PointerButton {
                position,
                pressed: false,
            },
            theme,
        )
    };
    tap(&mut first, 0); // digit 1
    tap(&mut first, 10); // add
    tap(&mut first, 1); // digit 2
    tap(&mut first, 11); // equals
    assert_eq!(first.model.value(), 3);
    assert_eq!(second.model.value(), 0);

    let tab = Event::Key {
        key: Key::Tab,
        pressed: true,
    };
    second.handle_event(tab, theme);
    let outcome = second.handle_event(
        Event::Key {
            key: Key::Enter,
            pressed: true,
        },
        theme,
    );
    assert!(outcome.view_invalidated);
    assert_eq!(first.model.value(), 3);
    assert_eq!(second.model.value(), 1);
}

#[test]
fn calculator_accepts_keyboard_digits_operators_and_clear() {
    let mut calculator = CalculatorInstance::new();
    let theme = Theme::BLUE;
    let press = |calculator: &mut CalculatorInstance, key| {
        calculator.handle_event(Event::Key { key, pressed: true }, theme)
    };

    for key in [
        Key::Character('1'),
        Key::Character('+'),
        Key::Character('6'),
        Key::Enter,
    ] {
        assert!(press(&mut calculator, key).view_invalidated);
    }
    assert_eq!(calculator.value(), 7);

    press(&mut calculator, Key::Character('C'));
    assert_eq!(calculator.value(), 0);
}

#[test]
fn editor_runtime_instances_route_text_and_enforce_the_fixed_buffer() {
    let mut first = EditorInstance::new();
    let second = EditorInstance::new();
    let theme = Theme::BLUE;
    let field = editor_input_bounds(first.bounds, theme);
    let click = Point {
        x: field.x + 4,
        y: field.y + 4,
    };
    first.handle_event(
        Event::PointerButton {
            position: click,
            pressed: true,
        },
        theme,
    );
    first.handle_event(
        Event::Key {
            key: Key::Character('A'),
            pressed: true,
        },
        theme,
    );
    assert_eq!(first.model.text(), "A");
    assert_eq!(second.model.text(), "");
    first.handle_event(
        Event::Key {
            key: Key::Backspace,
            pressed: true,
        },
        theme,
    );
    assert_eq!(first.model.text(), "");
    let unsupported = first.handle_event(
        Event::Key {
            key: Key::Character('λ'),
            pressed: true,
        },
        theme,
    );
    assert!(!unsupported.state_changed);
    for _ in 0..64 {
        first.handle_event(
            Event::Key {
                key: Key::Character('x'),
                pressed: true,
            },
            theme,
        );
    }
    assert_eq!(first.model.text().len(), 64);
    let overflow = first.handle_event(
        Event::Key {
            key: Key::Character('y'),
            pressed: true,
        },
        theme,
    );
    assert!(!overflow.state_changed);
    assert_eq!(first.model.text().len(), 64);
    assert_eq!(second.model.text(), "");
}

#[test]
fn notes_instances_select_scroll_and_keep_state_independent() {
    let mut first = NotesViewerInstance::new();
    let second = NotesViewerInstance::new();
    let theme = Theme::BLUE;
    assert_eq!(
        definition(NOTES_VIEWER_APP_ID).unwrap().menu_label,
        "Notes Viewer"
    );

    for _ in 0..3 {
        first.handle_event(
            Event::Key {
                key: Key::Down,
                pressed: true,
            },
            theme,
        );
    }
    assert_eq!(first.list.selected(), Some(3));
    assert_eq!(first.viewport.text(), NOTES[3].1);
    assert_eq!(second.list.selected(), Some(0));
    assert_eq!(second.viewport.first_line(), 0);

    let mut bounds = first.bounds;
    bounds.height = 110;
    first.handle_event(Event::Resize { window: 1, bounds }, theme);
    first.handle_event(
        Event::Key {
            key: Key::Tab,
            pressed: true,
        },
        theme,
    );
    let scroll = first.handle_event(
        Event::Key {
            key: Key::Down,
            pressed: true,
        },
        theme,
    );
    assert_eq!(scroll.signal.map(|signal| signal.code), Some(11));
    assert!(first.viewport.first_line() > 0);
    assert_eq!(second.viewport.first_line(), 0);
    assert!(
        first
            .handle_event(
                Event::Key {
                    key: Key::Escape,
                    pressed: true
                },
                theme
            )
            .close_requested
    );
}
