//! Bounded, in-process application lifecycle and event runtime.
//!
//! This is an experimental GUI library mechanism, not an OS application ABI.

use core::ops::BitOr;

use crate::{
    applications::ApplicationDefinition, event::Event, geometry::Rect, renderer::Surface,
    theme::Theme, window::WindowId,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ApplicationFailure {
    ConstructionRejected,
    EventRejected,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RuntimeError {
    InvalidDefinition,
    DefinitionCapacity,
    DuplicateApplication,
    UnknownApplication,
    MissingFactory,
    InstanceCapacity,
    StaleInstance,
    InvalidWindow,
    WindowAlreadyAssociated,
    WindowNotAssociated,
    EventQueueFull,
    ConstructionFailed(ApplicationFailure),
    DispatchFailed(ApplicationFailure),
}

/// Opaque identity for one live application instance. A slot's generation is
/// advanced when it closes, so an old ID cannot address a replacement model.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct InstanceId {
    slot: usize,
    generation: u32,
}

impl InstanceId {
    pub const fn slot(self) -> usize {
        self.slot
    }

    pub const fn generation(self) -> u32 {
        self.generation
    }
}

/// Prototype capability declarations. These are descriptive metadata only;
/// they do not grant OS authority or introduce a capability enforcement API.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ApplicationCapabilities(u16);

impl ApplicationCapabilities {
    pub const NONE: Self = Self(0);
    pub const INPUT: Self = Self(1 << 0);
    pub const RENDER_CONTENT: Self = Self(1 << 1);
    pub const CHANGE_TITLE: Self = Self(1 << 2);
    pub const REQUEST_CLOSE: Self = Self(1 << 3);

    pub const fn contains(self, capability: Self) -> bool {
        self.0 & capability.0 == capability.0
    }

    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }
}

impl BitOr for ApplicationCapabilities {
    type Output = Self;

    fn bitor(self, rhs: Self) -> Self::Output {
        Self(self.0 | rhs.0)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ApplicationOutcome {
    pub state_changed: bool,
    pub view_invalidated: bool,
    pub title_changed: Option<&'static str>,
    pub close_requested: bool,
    pub action: Option<crate::app::Action>,
    /// Private experiment telemetry for native acceptance; not an application ABI.
    pub signal: Option<ApplicationSignal>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ApplicationSignal {
    pub code: u16,
    pub value: u64,
}

impl ApplicationOutcome {
    pub const fn no_action() -> Self {
        Self {
            state_changed: false,
            view_invalidated: false,
            title_changed: None,
            close_requested: false,
            action: None,
            signal: None,
        }
    }

    pub const fn state_and_view_changed() -> Self {
        Self {
            state_changed: true,
            view_invalidated: true,
            title_changed: None,
            close_requested: false,
            action: None,
            signal: None,
        }
    }

    pub const fn request_close() -> Self {
        Self {
            close_requested: true,
            ..Self::no_action()
        }
    }
}

/// Application-owned behavior and presentation used by the runtime.
/// Implementations are called only when the host explicitly dispatches queued
/// work, outside hardware interrupt context.
pub trait RuntimeApplication {
    fn handle_event(
        &mut self,
        event: Event,
        theme: Theme,
    ) -> Result<ApplicationOutcome, ApplicationFailure>;

    fn set_content_bounds(&mut self, bounds: Rect);

    fn render_content(&self, surface: &mut Surface<'_>, bounds: Rect, theme: Theme);

    fn bounds(&self) -> Rect;
}

pub struct RuntimeDefinition<S> {
    metadata: ApplicationDefinition,
    capabilities: ApplicationCapabilities,
    factory: Option<fn() -> Result<S, ApplicationFailure>>,
}

impl<S> Copy for RuntimeDefinition<S> {}

impl<S> Clone for RuntimeDefinition<S> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<S> RuntimeDefinition<S> {
    pub const fn new(
        metadata: ApplicationDefinition,
        capabilities: ApplicationCapabilities,
        factory: fn() -> Result<S, ApplicationFailure>,
    ) -> Self {
        Self {
            metadata,
            capabilities,
            factory: Some(factory),
        }
    }

    /// Register metadata for state constructed by a bounded host-side builder.
    pub const fn externally_constructed(
        metadata: ApplicationDefinition,
        capabilities: ApplicationCapabilities,
    ) -> Self {
        Self {
            metadata,
            capabilities,
            factory: None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DispatchResult {
    pub instance: InstanceId,
    pub outcome: ApplicationOutcome,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CloseResult {
    pub window: Option<WindowId>,
    pub discarded_events: usize,
}

struct RunningInstance<S, const Q: usize> {
    id: InstanceId,
    application_id: u16,
    window: Option<WindowId>,
    title: &'static str,
    application: S,
    events: [Option<Event>; Q],
    event_head: usize,
    event_len: usize,
}

struct InstanceSlot<S, const Q: usize> {
    generation: u32,
    retired: bool,
    instance: Option<RunningInstance<S, Q>>,
}

impl<S, const Q: usize> InstanceSlot<S, Q> {
    const fn empty() -> Self {
        Self {
            generation: 0,
            retired: false,
            instance: None,
        }
    }
}

/// Fixed-capacity application registration, instance ownership, association
/// and event dispatch. `S` is application-defined state; the runtime has no
/// knowledge of any specific application.
pub struct ApplicationRuntime<S: RuntimeApplication, const D: usize, const I: usize, const Q: usize>
{
    definitions: [Option<RuntimeDefinition<S>>; D],
    slots: [InstanceSlot<S, Q>; I],
}

/// Byte size of one fixed instance slot, including its bounded event queue.
/// Exposed for implementation reports; it does not expose slot contents.
pub const fn instance_slot_bytes<S: RuntimeApplication, const Q: usize>() -> usize {
    core::mem::size_of::<InstanceSlot<S, Q>>()
}

impl<S: RuntimeApplication, const D: usize, const I: usize, const Q: usize>
    ApplicationRuntime<S, D, I, Q>
{
    /// Initialize fixed-capacity runtime storage directly at its destination.
    /// This avoids a large temporary when the kernel embeds many application
    /// instances in a bounded GUI session.
    ///
    /// Initialize fixed-capacity runtime storage directly at its destination.
    pub fn initialize_at(destination: &mut core::mem::MaybeUninit<Self>) -> &mut Self {
        let destination = destination.as_mut_ptr();
        unsafe {
            let definitions = core::ptr::addr_of_mut!((*destination).definitions);
            let definitions = definitions.cast::<Option<RuntimeDefinition<S>>>();
            for index in 0..D {
                definitions.add(index).write(None);
            }
            let slots = core::ptr::addr_of_mut!((*destination).slots);
            let slots = slots.cast::<InstanceSlot<S, Q>>();
            for index in 0..I {
                slots.add(index).write(InstanceSlot::empty());
            }
            &mut *destination
        }
    }

    pub fn new() -> Self {
        Self {
            definitions: [None; D],
            slots: [const { InstanceSlot::empty() }; I],
        }
    }

    /// Extend the shared application metadata catalog with an instance factory
    /// and declared prototype capabilities.
    pub fn register(&mut self, definition: RuntimeDefinition<S>) -> Result<(), RuntimeError> {
        let metadata = definition.metadata;
        if metadata.id == 0 || metadata.identity.is_empty() || metadata.title.is_empty() {
            return Err(RuntimeError::InvalidDefinition);
        }
        if self.definitions.iter().flatten().any(|existing| {
            existing.metadata.id == metadata.id || existing.metadata.identity == metadata.identity
        }) {
            return Err(RuntimeError::DuplicateApplication);
        }
        let Some(slot) = self.definitions.iter_mut().find(|entry| entry.is_none()) else {
            return Err(RuntimeError::DefinitionCapacity);
        };
        *slot = Some(definition);
        Ok(())
    }

    pub fn create_instance(&mut self, application_id: u16) -> Result<InstanceId, RuntimeError> {
        let definition = self
            .definitions
            .iter()
            .flatten()
            .find(|definition| definition.metadata.id == application_id)
            .copied()
            .ok_or(RuntimeError::UnknownApplication)?;
        let factory = definition.factory.ok_or(RuntimeError::MissingFactory)?;
        let index = self.available_slot()?;
        // Construct before modifying the selected slot. A failed factory leaves
        // runtime capacity and all existing instances unchanged.
        let application = factory().map_err(RuntimeError::ConstructionFailed)?;
        Ok(self.install_instance(index, definition, application))
    }

    /// Adopt application state built by the host while using the same runtime
    /// identity, generation, capacity and lifecycle path as factory instances.
    pub fn create_instance_with(
        &mut self,
        application_id: u16,
        application: S,
    ) -> Result<InstanceId, RuntimeError> {
        let definition = self
            .definitions
            .iter()
            .flatten()
            .find(|definition| definition.metadata.id == application_id)
            .copied()
            .ok_or(RuntimeError::UnknownApplication)?;
        let index = self.available_slot()?;
        Ok(self.install_instance(index, definition, application))
    }

    fn available_slot(&self) -> Result<usize, RuntimeError> {
        self.slots
            .iter()
            .position(|slot| !slot.retired && slot.instance.is_none())
            .ok_or(RuntimeError::InstanceCapacity)
    }

    fn install_instance(
        &mut self,
        index: usize,
        definition: RuntimeDefinition<S>,
        application: S,
    ) -> InstanceId {
        let slot = &mut self.slots[index];
        if slot.generation == 0 {
            slot.generation = 1;
        }
        let id = InstanceId {
            slot: index,
            generation: slot.generation,
        };
        slot.instance = Some(RunningInstance {
            id,
            application_id: definition.metadata.id,
            window: None,
            title: definition.metadata.title,
            application,
            events: [None; Q],
            event_head: 0,
            event_len: 0,
        });
        id
    }

    pub fn associate_window(
        &mut self,
        id: InstanceId,
        window: WindowId,
    ) -> Result<(), RuntimeError> {
        if window.0 == 0 {
            return Err(RuntimeError::InvalidWindow);
        }
        let slot_index = self.valid_slot_index(id)?;
        if self
            .slots
            .iter()
            .filter_map(|slot| slot.instance.as_ref())
            .any(|instance| instance.window == Some(window))
        {
            return Err(RuntimeError::WindowAlreadyAssociated);
        }
        let instance = self.slots[slot_index].instance.as_mut().unwrap();
        if instance.window.is_some() {
            return Err(RuntimeError::WindowAlreadyAssociated);
        }
        instance.window = Some(window);
        Ok(())
    }

    pub fn dissociate_window(&mut self, id: InstanceId) -> Result<WindowId, RuntimeError> {
        let instance = self.instance_mut(id)?;
        instance
            .window
            .take()
            .ok_or(RuntimeError::WindowNotAssociated)
    }

    pub fn window_for_instance(&self, id: InstanceId) -> Result<Option<WindowId>, RuntimeError> {
        Ok(self.instance(id)?.window)
    }

    pub fn instance_for_window(&self, window: WindowId) -> Option<InstanceId> {
        self.slots
            .iter()
            .filter_map(|slot| slot.instance.as_ref())
            .find(|instance| instance.window == Some(window))
            .map(|instance| instance.id)
    }

    pub fn capabilities(&self, id: InstanceId) -> Result<ApplicationCapabilities, RuntimeError> {
        let application_id = self.instance(id)?.application_id;
        self.definitions
            .iter()
            .flatten()
            .find(|definition| definition.metadata.id == application_id)
            .map(|definition| definition.capabilities)
            .ok_or(RuntimeError::UnknownApplication)
    }

    pub fn application_id(&self, id: InstanceId) -> Result<u16, RuntimeError> {
        Ok(self.instance(id)?.application_id)
    }

    pub fn title(&self, id: InstanceId) -> Result<&'static str, RuntimeError> {
        Ok(self.instance(id)?.title)
    }

    pub fn application(&self, id: InstanceId) -> Result<&S, RuntimeError> {
        Ok(&self.instance(id)?.application)
    }

    pub(crate) fn application_mut(&mut self, id: InstanceId) -> Result<&mut S, RuntimeError> {
        Ok(&mut self.instance_mut(id)?.application)
    }

    pub fn set_content_bounds(&mut self, id: InstanceId, bounds: Rect) -> Result<(), RuntimeError> {
        self.instance_mut(id)?
            .application
            .set_content_bounds(bounds);
        Ok(())
    }

    pub fn render_content(
        &self,
        id: InstanceId,
        surface: &mut Surface<'_>,
        bounds: Rect,
        theme: Theme,
    ) -> Result<(), RuntimeError> {
        self.instance(id)?
            .application
            .render_content(surface, bounds, theme);
        Ok(())
    }

    /// Queue one normalized event for an instance. The application is not
    /// called here, so producers can remain separate from dispatch context.
    pub fn post_event(&mut self, id: InstanceId, event: Event) -> Result<(), RuntimeError> {
        let instance = self.instance_mut(id)?;
        if instance.event_len == Q {
            return Err(RuntimeError::EventQueueFull);
        }
        // Avoid modulo by zero for a deliberately zero-capacity queue.
        if Q == 0 {
            return Err(RuntimeError::EventQueueFull);
        }
        let tail = (instance.event_head + instance.event_len) % Q;
        instance.events[tail] = Some(event);
        instance.event_len += 1;
        Ok(())
    }

    /// Dispatch at most one queued event. An application error consumes the
    /// rejected event and is returned; it is never silently retried.
    pub fn dispatch_next(
        &mut self,
        id: InstanceId,
        theme: Theme,
    ) -> Result<Option<DispatchResult>, RuntimeError> {
        let instance = self.instance_mut(id)?;
        if instance.event_len == 0 {
            return Ok(None);
        }
        let event = instance.events[instance.event_head]
            .take()
            .expect("queued event length matches occupied ring entry");
        instance.event_head = (instance.event_head + 1) % Q;
        instance.event_len -= 1;
        let outcome = instance
            .application
            .handle_event(event, theme)
            .map_err(RuntimeError::DispatchFailed)?;
        if let Some(title) = outcome.title_changed {
            instance.title = title;
        }
        Ok(Some(DispatchResult {
            instance: id,
            outcome,
        }))
    }

    /// Destroy one application state and discard its queued events. The caller
    /// remains responsible for applying the returned window close to the
    /// window manager.
    pub fn close_instance(&mut self, id: InstanceId) -> Result<CloseResult, RuntimeError> {
        let index = self.valid_slot_index(id)?;
        let slot = &mut self.slots[index];
        let instance = slot.instance.take().unwrap();
        let result = CloseResult {
            window: instance.window,
            discarded_events: instance.event_len,
        };
        if slot.generation == u32::MAX {
            slot.retired = true;
        } else {
            slot.generation += 1;
        }
        Ok(result)
    }

    pub fn active_instances(&self) -> usize {
        self.slots
            .iter()
            .filter(|slot| slot.instance.is_some())
            .count()
    }

    pub fn pending_events(&self, id: InstanceId) -> Result<usize, RuntimeError> {
        Ok(self.instance(id)?.event_len)
    }

    fn valid_slot_index(&self, id: InstanceId) -> Result<usize, RuntimeError> {
        let index = id.slot;
        let Some(slot) = self.slots.get(index) else {
            return Err(RuntimeError::StaleInstance);
        };
        if slot.generation != id.generation
            || slot
                .instance
                .as_ref()
                .is_none_or(|instance| instance.id != id)
        {
            return Err(RuntimeError::StaleInstance);
        }
        Ok(index)
    }

    fn instance(&self, id: InstanceId) -> Result<&RunningInstance<S, Q>, RuntimeError> {
        let index = self.valid_slot_index(id)?;
        Ok(self.slots[index].instance.as_ref().unwrap())
    }

    fn instance_mut(&mut self, id: InstanceId) -> Result<&mut RunningInstance<S, Q>, RuntimeError> {
        let index = self.valid_slot_index(id)?;
        Ok(self.slots[index].instance.as_mut().unwrap())
    }
}

impl<S: RuntimeApplication, const D: usize, const I: usize, const Q: usize> Default
    for ApplicationRuntime<S, D, I, Q>
{
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        applications::{CounterApplication, definition},
        geometry::Point,
        theme::Theme,
    };

    const COUNTER_ID: u16 = 6;
    const INPUT_AND_RENDER: ApplicationCapabilities =
        ApplicationCapabilities::INPUT.union(ApplicationCapabilities::RENDER_CONTENT);

    fn create_counter() -> Result<CounterApplication, ApplicationFailure> {
        CounterApplication::new(Rect::new(0, 0, 360, 280))
            .map_err(|_| ApplicationFailure::ConstructionRejected)
    }

    fn counter_runtime<const D: usize, const I: usize, const Q: usize>()
    -> ApplicationRuntime<CounterApplication, D, I, Q> {
        let mut runtime = ApplicationRuntime::new();
        runtime
            .register(RuntimeDefinition::new(
                definition(COUNTER_ID).unwrap(),
                INPUT_AND_RENDER,
                create_counter,
            ))
            .unwrap();
        runtime
    }

    #[test]
    fn two_counter_instances_own_state_and_route_events_independently() {
        let mut runtime = counter_runtime::<1, 2, 4>();
        let first = runtime.create_instance(COUNTER_ID).unwrap();
        let second = runtime.create_instance(COUNTER_ID).unwrap();
        runtime.associate_window(first, WindowId(41)).unwrap();
        runtime.associate_window(second, WindowId(42)).unwrap();
        assert_eq!(runtime.instance_for_window(WindowId(41)), Some(first));
        assert_eq!(runtime.instance_for_window(WindowId(42)), Some(second));
        assert_eq!(runtime.window_for_instance(first), Ok(Some(WindowId(41))));
        assert!(
            runtime
                .capabilities(first)
                .unwrap()
                .contains(ApplicationCapabilities::INPUT)
        );

        let bounds = runtime
            .application(first)
            .unwrap()
            .button_bounds(Theme::CLASSIC);
        let point = Point {
            x: bounds.x + (bounds.width / 2) as i32,
            y: bounds.y + (bounds.height / 2) as i32,
        };
        runtime
            .post_event(
                first,
                Event::PointerButton {
                    position: point,
                    pressed: true,
                },
            )
            .unwrap();
        runtime
            .post_event(
                first,
                Event::PointerButton {
                    position: point,
                    pressed: false,
                },
            )
            .unwrap();
        assert_eq!(runtime.pending_events(first), Ok(2));
        assert_eq!(
            runtime
                .dispatch_next(first, Theme::CLASSIC)
                .unwrap()
                .unwrap()
                .outcome,
            ApplicationOutcome {
                state_changed: false,
                view_invalidated: true,
                title_changed: None,
                close_requested: false,
                action: None,
                signal: None,
            }
        );
        assert!(
            runtime
                .dispatch_next(first, Theme::CLASSIC)
                .unwrap()
                .unwrap()
                .outcome
                .state_changed
        );
        assert_eq!(runtime.application(first).unwrap().value(), 1);
        assert_eq!(runtime.application(second).unwrap().value(), 0);
    }

    #[test]
    fn closing_with_pending_events_discards_only_that_instance_and_rejects_stale_id() {
        let mut runtime = counter_runtime::<1, 2, 4>();
        let first = runtime.create_instance(COUNTER_ID).unwrap();
        let second = runtime.create_instance(COUNTER_ID).unwrap();
        runtime.associate_window(first, WindowId(41)).unwrap();
        runtime.post_event(first, Event::InputReset).unwrap();
        runtime.post_event(first, Event::InputReset).unwrap();

        assert_eq!(
            runtime.close_instance(first),
            Ok(CloseResult {
                window: Some(WindowId(41)),
                discarded_events: 2,
            })
        );
        assert_eq!(
            runtime.dispatch_next(first, Theme::CLASSIC),
            Err(RuntimeError::StaleInstance)
        );
        assert_eq!(runtime.application(second).unwrap().value(), 0);

        let replacement = runtime.create_instance(COUNTER_ID).unwrap();
        assert_eq!(replacement.slot(), first.slot());
        assert_ne!(replacement.generation(), first.generation());
        assert!(matches!(
            runtime.application(first),
            Err(RuntimeError::StaleInstance)
        ));
        assert_eq!(runtime.application(replacement).unwrap().value(), 0);
        assert_eq!(runtime.active_instances(), 2);
    }

    #[test]
    fn unknown_duplicate_invalid_association_and_capacity_errors_are_recoverable() {
        let mut runtime = counter_runtime::<1, 1, 1>();
        assert_eq!(
            runtime.create_instance(999),
            Err(RuntimeError::UnknownApplication)
        );
        let first = runtime.create_instance(COUNTER_ID).unwrap();
        assert_eq!(
            runtime.create_instance(COUNTER_ID),
            Err(RuntimeError::InstanceCapacity)
        );
        assert_eq!(
            runtime.associate_window(first, WindowId(0)),
            Err(RuntimeError::InvalidWindow)
        );
        runtime.associate_window(first, WindowId(41)).unwrap();
        assert_eq!(
            runtime.associate_window(first, WindowId(42)),
            Err(RuntimeError::WindowAlreadyAssociated)
        );
        let second_runtime = RuntimeDefinition::new(
            definition(COUNTER_ID).unwrap(),
            INPUT_AND_RENDER,
            create_counter,
        );
        assert_eq!(
            runtime.register(second_runtime),
            Err(RuntimeError::DuplicateApplication)
        );
        assert_eq!(runtime.dissociate_window(first), Ok(WindowId(41)));
        assert_eq!(
            runtime.dissociate_window(first),
            Err(RuntimeError::WindowNotAssociated)
        );
    }

    #[test]
    fn definition_capacity_and_window_uniqueness_are_enforced() {
        let mut runtime = ApplicationRuntime::<CounterApplication, 1, 2, 1>::new();
        runtime
            .register(RuntimeDefinition::new(
                definition(COUNTER_ID).unwrap(),
                INPUT_AND_RENDER,
                create_counter,
            ))
            .unwrap();
        assert_eq!(
            runtime.register(RuntimeDefinition::new(
                definition(5).unwrap(),
                ApplicationCapabilities::NONE,
                create_counter,
            )),
            Err(RuntimeError::DefinitionCapacity)
        );
        let first = runtime.create_instance(COUNTER_ID).unwrap();
        let second = runtime.create_instance(COUNTER_ID).unwrap();
        runtime.associate_window(first, WindowId(41)).unwrap();
        assert_eq!(
            runtime.associate_window(second, WindowId(41)),
            Err(RuntimeError::WindowAlreadyAssociated)
        );
        assert_eq!(
            runtime.associate_window(
                InstanceId {
                    slot: second.slot(),
                    generation: second.generation().wrapping_add(1),
                },
                WindowId(42),
            ),
            Err(RuntimeError::StaleInstance)
        );
    }

    #[test]
    fn zero_capacity_event_queue_rejects_events_without_panicking() {
        let mut runtime = counter_runtime::<1, 1, 0>();
        let id = runtime.create_instance(COUNTER_ID).unwrap();
        assert_eq!(
            runtime.post_event(id, Event::InputReset),
            Err(RuntimeError::EventQueueFull)
        );
    }

    #[derive(Default)]
    struct ProbeApplication {
        value: u8,
    }

    impl RuntimeApplication for ProbeApplication {
        fn handle_event(
            &mut self,
            event: Event,
            _theme: Theme,
        ) -> Result<ApplicationOutcome, ApplicationFailure> {
            match event {
                Event::Key {
                    key: crate::event::Key::Character(_),
                    pressed: true,
                } => {
                    self.value = self.value.saturating_add(1);
                    Ok(ApplicationOutcome::state_and_view_changed())
                }
                Event::InputReset => Err(ApplicationFailure::EventRejected),
                _ => Ok(ApplicationOutcome::no_action()),
            }
        }

        fn set_content_bounds(&mut self, _bounds: Rect) {}

        fn render_content(&self, _surface: &mut Surface<'_>, _bounds: Rect, _theme: Theme) {}

        fn bounds(&self) -> Rect {
            Rect::default()
        }
    }

    fn create_probe() -> Result<ProbeApplication, ApplicationFailure> {
        Ok(ProbeApplication::default())
    }

    fn reject_construction() -> Result<ProbeApplication, ApplicationFailure> {
        Err(ApplicationFailure::ConstructionRejected)
    }

    #[test]
    fn failed_construction_and_dispatch_do_not_mutate_other_instances() {
        let mut runtime = ApplicationRuntime::<ProbeApplication, 2, 2, 2>::new();
        let metadata = definition(COUNTER_ID).unwrap();
        runtime
            .register(RuntimeDefinition::new(
                metadata,
                ApplicationCapabilities::INPUT,
                reject_construction,
            ))
            .unwrap();
        assert_eq!(
            runtime.create_instance(COUNTER_ID),
            Err(RuntimeError::ConstructionFailed(
                ApplicationFailure::ConstructionRejected
            ))
        );
        assert_eq!(runtime.active_instances(), 0);

        runtime
            .register(RuntimeDefinition::new(
                crate::applications::definition(5).unwrap(),
                ApplicationCapabilities::INPUT,
                create_probe,
            ))
            .unwrap();
        let failing = runtime.create_instance(5).unwrap();
        let unrelated = runtime.create_instance(5).unwrap();
        runtime.post_event(failing, Event::InputReset).unwrap();
        assert_eq!(
            runtime.dispatch_next(failing, Theme::CLASSIC),
            Err(RuntimeError::DispatchFailed(
                ApplicationFailure::EventRejected
            ))
        );
        runtime
            .post_event(
                unrelated,
                Event::Key {
                    key: crate::event::Key::Character('x'),
                    pressed: true,
                },
            )
            .unwrap();
        assert!(
            runtime
                .dispatch_next(unrelated, Theme::CLASSIC)
                .unwrap()
                .unwrap()
                .outcome
                .state_changed
        );
        assert_eq!(runtime.application(failing).unwrap().value, 0);
        assert_eq!(runtime.application(unrelated).unwrap().value, 1);
    }

    #[test]
    fn ring_queue_is_bounded_and_survives_wraparound() {
        let mut runtime = counter_runtime::<1, 1, 2>();
        let id = runtime.create_instance(COUNTER_ID).unwrap();
        let event = Event::InputReset;
        runtime.post_event(id, event).unwrap();
        runtime.post_event(id, event).unwrap();
        assert_eq!(
            runtime.post_event(id, event),
            Err(RuntimeError::EventQueueFull)
        );
        runtime.dispatch_next(id, Theme::CLASSIC).unwrap();
        runtime.post_event(id, event).unwrap();
        assert_eq!(runtime.pending_events(id), Ok(2));
        runtime.dispatch_next(id, Theme::CLASSIC).unwrap();
        runtime.dispatch_next(id, Theme::CLASSIC).unwrap();
        assert_eq!(runtime.pending_events(id), Ok(0));
    }
}
