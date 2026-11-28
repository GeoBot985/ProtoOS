#![allow(dead_code)]

use core::mem::size_of;
use protoos_gui::{
    applications::{CalculatorApplication, CounterApplication, TextEditorApplication},
    desktop::InteractiveDesktop,
    event::Event,
    geometry::Rect,
    renderer::Surface,
    runtime::{
        ApplicationFailure, ApplicationOutcome, ApplicationRuntime, InstanceId, RuntimeApplication,
        RuntimeDefinition,
    },
    theme::Theme,
    window::{Window, WindowManager},
};

enum DesktopApplication {
    Counter(CounterApplication),
    Calculator {
        model: CalculatorApplication,
        bounds: Rect,
        pressed: Option<u8>,
        focused: u8,
    },
    Editor {
        model: TextEditorApplication,
        bounds: Rect,
        input_focused: bool,
    },
}

impl RuntimeApplication for DesktopApplication {
    fn handle_event(
        &mut self,
        _event: Event,
        _theme: Theme,
    ) -> Result<ApplicationOutcome, ApplicationFailure> {
        Ok(ApplicationOutcome::no_action())
    }

    fn set_content_bounds(&mut self, _bounds: Rect) {}

    fn render_content(&self, _surface: &mut Surface<'_>, _bounds: Rect, _theme: Theme) {}

    fn bounds(&self) -> Rect {
        Rect::default()
    }
}

fn main() {
    println!("host_pointer_bytes={}", size_of::<usize>());
    println!("event_bytes={}", size_of::<Event>());
    println!("option_event_bytes={}", size_of::<Option<Event>>());
    println!("window_bytes={}", size_of::<Window>());
    println!("window_manager_24_bytes={}", size_of::<WindowManager<24>>());
    println!("counter_bytes={}", size_of::<CounterApplication>());
    println!("calculator_model_bytes={}", size_of::<CalculatorApplication>());
    println!("editor_model_bytes={}", size_of::<TextEditorApplication>());
    println!("application_enum_bytes={}", size_of::<DesktopApplication>());
    println!(
        "runtime_definition_bytes={}",
        size_of::<RuntimeDefinition<DesktopApplication>>()
    );
    println!("instance_id_bytes={}", size_of::<InstanceId>());
    println!(
        "runtime_3_definitions_21_instances_8_events_bytes={}",
        size_of::<ApplicationRuntime<DesktopApplication, 3, 21, 8>>()
    );
    println!(
        "current_interactive_desktop_bytes={}",
        size_of::<InteractiveDesktop>()
    );
}
