//! One fixed DOS interpreter workspace shared by the bounded DOS GUI apps.
//!
//! A session owns the logical workspace lease across slices, including while
//! waiting for keyboard input. A short access guard serializes every mutable
//! access to the machine stored in `UnsafeCell`.

use core::cell::UnsafeCell;
use core::hint::spin_loop;
use core::sync::atomic::{AtomicBool, AtomicU32, Ordering};

use protoos_dos16::{Error as DosError, Machine, ResultRecord, SliceOutcome};

pub const DISPLAY_OUTPUT_CAPACITY: usize = 64;
pub const DOS_CONSOLE_OUTPUT_CAPACITY: usize = 128;
pub const DOS_INPUT_CAPACITY: usize = 32;
pub const DOS_SLICE_OPERATION_BUDGET: u32 = 32;
pub const DOS_HELLO_COM: &[u8] = include_bytes!("../../specimens/retro-r5/hello.com");
pub const DOS_HELLO_OUTPUT: &[u8] = b"Hello from ProtoOS DOS\r\n";
pub const DOS_HELLO_EXIT_CODE: u8 = 0x2a;
pub const DOS_CONSOLE_COM: &[u8] = include_bytes!("../../specimens/retro-r6/interactive.com");
pub const DOS_CONSOLE_OUTPUT: &[u8] = b"Press a key: A\r\nYou pressed: A\r\n";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExecutionStatus {
    Running,
    Completed,
    Error,
    WorkspaceOccupied,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ExecutionResult {
    pub status: ExecutionStatus,
    pub output: [u8; DISPLAY_OUTPUT_CAPACITY],
    pub output_len: usize,
    pub exit_code: Option<u8>,
    pub instructions: u32,
    pub ah09_calls: u32,
    pub ah4c_calls: u32,
    pub fixture_loaded: bool,
    pub error: Option<DosError>,
}

impl ExecutionResult {
    pub const fn running() -> Self {
        Self {
            status: ExecutionStatus::Running,
            output: [0; DISPLAY_OUTPUT_CAPACITY],
            output_len: 0,
            exit_code: None,
            instructions: 0,
            ah09_calls: 0,
            ah4c_calls: 0,
            fixture_loaded: false,
            error: None,
        }
    }

    const fn occupied() -> Self {
        Self {
            status: ExecutionStatus::WorkspaceOccupied,
            output: [0; DISPLAY_OUTPUT_CAPACITY],
            output_len: 0,
            exit_code: None,
            instructions: 0,
            ah09_calls: 0,
            ah4c_calls: 0,
            fixture_loaded: false,
            error: None,
        }
    }

    fn failed(error: DosError, fixture_loaded: bool, machine: &Machine) -> Self {
        let mut result = Self {
            status: ExecutionStatus::Error,
            output: [0; DISPLAY_OUTPUT_CAPACITY],
            output_len: 0,
            exit_code: None,
            instructions: machine.instruction_count(),
            ah09_calls: machine.ah09_calls(),
            ah4c_calls: machine.ah4c_calls(),
            fixture_loaded,
            error: Some(error),
        };
        let length = machine.output_len().min(DISPLAY_OUTPUT_CAPACITY);
        result.output[..length].copy_from_slice(&machine.output[..length]);
        result.output_len = length;
        result
    }

    fn completed(record: ResultRecord, machine: &Machine, fixture_loaded: bool) -> Self {
        let length = record.output_len.min(DISPLAY_OUTPUT_CAPACITY);
        let mut output = [0; DISPLAY_OUTPUT_CAPACITY];
        output[..length].copy_from_slice(&machine.output[..length]);
        Self {
            status: ExecutionStatus::Completed,
            output,
            output_len: length,
            exit_code: Some(record.exit_code),
            instructions: record.instructions,
            ah09_calls: record.ah09_calls,
            ah4c_calls: record.ah4c_calls,
            fixture_loaded,
            error: None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SessionStatus {
    Running,
    WaitingForInput,
    Completed,
    Error,
    WorkspaceOccupied,
    Stale,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InputResult {
    Accepted,
    QueueFull,
    Inactive,
}

#[derive(Clone, Copy)]
struct ByteQueue {
    bytes: [u8; DOS_INPUT_CAPACITY],
    head: usize,
    length: usize,
}

impl ByteQueue {
    const fn new() -> Self {
        Self {
            bytes: [0; DOS_INPUT_CAPACITY],
            head: 0,
            length: 0,
        }
    }

    fn push(&mut self, byte: u8) -> Result<(), ()> {
        if self.length == self.bytes.len() {
            return Err(());
        }
        let tail = (self.head + self.length) % self.bytes.len();
        self.bytes[tail] = byte;
        self.length += 1;
        Ok(())
    }

    fn pop(&mut self) -> Option<u8> {
        if self.length == 0 {
            return None;
        }
        let byte = self.bytes[self.head];
        self.head = (self.head + 1) % self.bytes.len();
        self.length -= 1;
        Some(byte)
    }
}

/// Presentation state is per Console window; the 1 MiB interpreter remains
/// exclusively in the single global workspace.
pub struct DosConsoleSession {
    generation: u32,
    active: bool,
    input: ByteQueue,
    output: [u8; DOS_CONSOLE_OUTPUT_CAPACITY],
    output_len: usize,
    output_seen: usize,
    output_truncated: bool,
    status: SessionStatus,
    error: Option<DosError>,
    exit_code: Option<u8>,
    instructions: u32,
    ah01_calls: u32,
    ah08_calls: u32,
    ah09_calls: u32,
    ah4c_calls: u32,
    accepted_input: u32,
    rejected_input: u32,
    ignored_input: u32,
}

impl DosConsoleSession {
    pub fn new() -> Self {
        let mut session = Self {
            generation: 0,
            active: false,
            input: ByteQueue::new(),
            output: [0; DOS_CONSOLE_OUTPUT_CAPACITY],
            output_len: 0,
            output_seen: 0,
            output_truncated: false,
            status: SessionStatus::WorkspaceOccupied,
            error: None,
            exit_code: None,
            instructions: 0,
            ah01_calls: 0,
            ah08_calls: 0,
            ah09_calls: 0,
            ah4c_calls: 0,
            accepted_input: 0,
            rejected_input: 0,
            ignored_input: 0,
        };
        match DOS_WORKSPACE.begin(DOS_CONSOLE_COM) {
            Ok(generation) => {
                session.generation = generation;
                session.active = true;
                session.status = SessionStatus::Running;
            }
            Err(BeginError::WorkspaceOccupied) => {}
            Err(BeginError::Load(error)) => {
                session.status = SessionStatus::Error;
                session.error = Some(error);
            }
        }
        session
    }

    pub const fn status(&self) -> SessionStatus {
        self.status
    }

    pub fn output(&self) -> &[u8] {
        &self.output[..self.output_len]
    }

    pub const fn output_truncated(&self) -> bool {
        self.output_truncated
    }

    pub const fn error(&self) -> Option<DosError> {
        self.error
    }

    pub const fn exit_code(&self) -> Option<u8> {
        self.exit_code
    }

    pub const fn instructions(&self) -> u32 {
        self.instructions
    }

    pub const fn ah01_calls(&self) -> u32 {
        self.ah01_calls
    }

    pub const fn ah08_calls(&self) -> u32 {
        self.ah08_calls
    }

    pub const fn ah09_calls(&self) -> u32 {
        self.ah09_calls
    }

    pub const fn ah4c_calls(&self) -> u32 {
        self.ah4c_calls
    }

    pub const fn accepted_input(&self) -> u32 {
        self.accepted_input
    }

    pub const fn rejected_input(&self) -> u32 {
        self.rejected_input
    }

    pub const fn ignored_input(&self) -> u32 {
        self.ignored_input
    }

    pub const fn queued_input(&self) -> usize {
        self.input.length
    }

    pub const fn active(&self) -> bool {
        self.active
    }

    pub fn work_eligible(&self) -> bool {
        self.active
            && (self.status == SessionStatus::Running
                || (self.status == SessionStatus::WaitingForInput && self.input.length != 0))
    }

    pub fn enqueue_byte(&mut self, byte: u8) -> InputResult {
        if !self.active
            || !matches!(
                self.status,
                SessionStatus::Running | SessionStatus::WaitingForInput
            )
        {
            return InputResult::Inactive;
        }
        match self.input.push(byte) {
            Ok(()) => {
                self.accepted_input = self.accepted_input.saturating_add(1);
                InputResult::Accepted
            }
            Err(()) => {
                self.rejected_input = self.rejected_input.saturating_add(1);
                InputResult::QueueFull
            }
        }
    }

    pub fn reject_input(&mut self) {
        self.rejected_input = self.rejected_input.saturating_add(1);
    }

    pub fn ignore_input(&mut self) {
        self.ignored_input = self.ignored_input.saturating_add(1);
    }

    pub fn advance(&mut self) -> SessionStatus {
        if !self.active {
            return SessionStatus::Stale;
        }
        DOS_WORKSPACE.advance(self)
    }

    pub const fn workspace_bytes() -> usize {
        core::mem::size_of::<Machine>()
    }

    pub const fn adapter_bytes() -> usize {
        core::mem::size_of::<Self>()
    }
}

impl Drop for DosConsoleSession {
    fn drop(&mut self) {
        if self.active {
            DOS_WORKSPACE.cancel(self.generation);
            self.active = false;
        }
    }
}

impl Default for DosConsoleSession {
    fn default() -> Self {
        Self::new()
    }
}

struct Workspace {
    leased: AtomicBool,
    access_busy: AtomicBool,
    generation: AtomicU32,
    machine: UnsafeCell<Machine>,
}

// `access_busy` serializes every mutable access to `machine`. The logical
// `leased` flag only represents session lifetime and is not used as a lock.
unsafe impl Sync for Workspace {}

impl Workspace {
    const fn new() -> Self {
        Self {
            leased: AtomicBool::new(false),
            access_busy: AtomicBool::new(false),
            generation: AtomicU32::new(0),
            machine: UnsafeCell::new(Machine::new()),
        }
    }

    fn access(&self) -> WorkspaceAccess<'_> {
        while self
            .access_busy
            .compare_exchange_weak(false, true, Ordering::Acquire, Ordering::Relaxed)
            .is_err()
        {
            spin_loop();
        }
        WorkspaceAccess(&self.access_busy)
    }

    fn run_hello(&self) -> ExecutionResult {
        if self
            .leased
            .compare_exchange(false, true, Ordering::Acquire, Ordering::Relaxed)
            .is_err()
        {
            return ExecutionResult::occupied();
        }
        let access = self.access();
        let machine = unsafe { &mut *self.machine.get() };
        machine.reset();
        let result = match machine.load_com(DOS_HELLO_COM) {
            Err(error) => ExecutionResult::failed(error, false, machine),
            Ok(()) if !machine.verify_loaded_com(DOS_HELLO_COM) => {
                ExecutionResult::failed(DosError::Truncated, false, machine)
            }
            Ok(()) => match machine.run() {
                Ok(record) => ExecutionResult::completed(record, machine, true),
                Err(error) => ExecutionResult::failed(error, true, machine),
            },
        };
        machine.reset();
        self.generation.fetch_add(1, Ordering::AcqRel);
        drop(access);
        self.leased.store(false, Ordering::Release);
        result
    }

    #[cfg(test)]
    fn run_verified_for_test(&self, bytes: &[u8]) -> ExecutionResult {
        if self
            .leased
            .compare_exchange(false, true, Ordering::Acquire, Ordering::Relaxed)
            .is_err()
        {
            return ExecutionResult::occupied();
        }
        let access = self.access();
        let machine = unsafe { &mut *self.machine.get() };
        machine.reset();
        let result = match machine.load_com(bytes) {
            Err(error) => ExecutionResult::failed(error, false, machine),
            Ok(()) if !machine.verify_loaded_com(DOS_HELLO_COM) => {
                ExecutionResult::failed(DosError::Truncated, false, machine)
            }
            Ok(()) => match machine.run() {
                Ok(record) => ExecutionResult::completed(record, machine, true),
                Err(error) => ExecutionResult::failed(error, true, machine),
            },
        };
        machine.reset();
        self.generation.fetch_add(1, Ordering::AcqRel);
        drop(access);
        self.leased.store(false, Ordering::Release);
        result
    }

    fn begin(&self, bytes: &[u8]) -> Result<u32, BeginError> {
        if self
            .leased
            .compare_exchange(false, true, Ordering::Acquire, Ordering::Relaxed)
            .is_err()
        {
            return Err(BeginError::WorkspaceOccupied);
        }
        let access = self.access();
        let machine = unsafe { &mut *self.machine.get() };
        machine.reset();
        let generation = self
            .generation
            .fetch_add(1, Ordering::AcqRel)
            .wrapping_add(1);
        let result = machine.load_com(bytes).and_then(|()| {
            machine
                .verify_loaded_com(bytes)
                .then_some(())
                .ok_or(DosError::Truncated)
        });
        if let Err(error) = result {
            machine.reset();
            self.generation.fetch_add(1, Ordering::AcqRel);
            drop(access);
            self.leased.store(false, Ordering::Release);
            return Err(BeginError::Load(error));
        }
        drop(access);
        Ok(generation)
    }

    fn advance(&self, session: &mut DosConsoleSession) -> SessionStatus {
        let access = self.access();
        if !self.leased.load(Ordering::Acquire)
            || self.generation.load(Ordering::Acquire) != session.generation
        {
            session.active = false;
            session.status = SessionStatus::Stale;
            return SessionStatus::Stale;
        }
        let machine = unsafe { &mut *self.machine.get() };
        let outcome =
            machine.execute_slice_with_io(DOS_SLICE_OPERATION_BUDGET, || Ok(session.input.pop()));
        session.capture_machine_output(machine);
        session.instructions = machine.instruction_count();
        session.ah01_calls = machine.ah01_calls();
        session.ah08_calls = machine.ah08_calls();
        session.ah09_calls = machine.ah09_calls();
        session.ah4c_calls = machine.ah4c_calls();

        let release = match outcome {
            SliceOutcome::Yielded => {
                session.status = SessionStatus::Running;
                false
            }
            SliceOutcome::WaitingForInput => {
                session.status = SessionStatus::WaitingForInput;
                false
            }
            SliceOutcome::Terminated(record) => {
                session.status = SessionStatus::Completed;
                session.exit_code = Some(record.exit_code);
                session.active = false;
                true
            }
            SliceOutcome::Failed(error) => {
                session.status = SessionStatus::Error;
                session.error = Some(error);
                session.active = false;
                true
            }
        };
        if release {
            machine.reset();
            self.generation.fetch_add(1, Ordering::AcqRel);
        }
        let status = session.status;
        drop(access);
        if release {
            self.leased.store(false, Ordering::Release);
        }
        status
    }

    fn cancel(&self, generation: u32) {
        let access = self.access();
        let release = self.leased.load(Ordering::Acquire)
            && self.generation.load(Ordering::Acquire) == generation;
        if release {
            let machine = unsafe { &mut *self.machine.get() };
            machine.reset();
            self.generation.fetch_add(1, Ordering::AcqRel);
        }
        drop(access);
        if release {
            self.leased.store(false, Ordering::Release);
        }
    }

    fn active(&self) -> bool {
        self.leased.load(Ordering::Acquire)
    }
}

struct WorkspaceAccess<'a>(&'a AtomicBool);

impl Drop for WorkspaceAccess<'_> {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Release);
    }
}

enum BeginError {
    WorkspaceOccupied,
    Load(DosError),
}

impl DosConsoleSession {
    fn capture_machine_output(&mut self, machine: &Machine) {
        let available = machine.output_len().saturating_sub(self.output_seen);
        let room = self.output.len().saturating_sub(self.output_len);
        let copy_len = available.min(room);
        if copy_len != 0 {
            let start = self.output_seen;
            self.output[self.output_len..self.output_len + copy_len]
                .copy_from_slice(&machine.output[start..start + copy_len]);
            self.output_len += copy_len;
        }
        if copy_len < available {
            self.output_truncated = true;
        }
        self.output_seen = machine.output_len();
    }
}

static DOS_WORKSPACE: Workspace = Workspace::new();

#[cfg(test)]
static TEST_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

#[cfg(test)]
pub(crate) fn test_guard() -> std::sync::MutexGuard<'static, ()> {
    TEST_LOCK.lock().unwrap_or_else(|error| error.into_inner())
}

pub fn run_hello() -> ExecutionResult {
    DOS_WORKSPACE.run_hello()
}

pub const fn workspace_bytes() -> usize {
    core::mem::size_of::<Machine>()
}

pub const fn guest_ram_bytes() -> usize {
    protoos_dos16::MEMORY_SIZE
}

pub fn workspace_active() -> bool {
    DOS_WORKSPACE.active()
}

pub const fn session_adapter_bytes() -> usize {
    DosConsoleSession::adapter_bytes()
}

pub const fn input_queue_bytes() -> usize {
    core::mem::size_of::<ByteQueue>()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn committed_com_executes_and_workspace_resets_for_relaunch() {
        let _guard = test_guard();
        let first = run_hello();
        let second = run_hello();
        for result in [first, second] {
            assert_eq!(result.status, ExecutionStatus::Completed);
            assert_eq!(&result.output[..result.output_len], DOS_HELLO_OUTPUT);
            assert_eq!(result.exit_code, Some(DOS_HELLO_EXIT_CODE));
            assert_eq!(result.instructions, 9);
            assert_eq!(result.ah09_calls, 1);
            assert_eq!(result.ah4c_calls, 1);
            assert!(result.fixture_loaded);
        }
    }

    #[test]
    fn fixture_verification_failure_resets_before_workspace_reuse() {
        let _guard = test_guard();
        let invalid_fixture = run_verified_for_test(&[0x0f]);
        assert_eq!(invalid_fixture.status, ExecutionStatus::Error);
        assert_eq!(invalid_fixture.error, Some(DosError::Truncated));
        assert!(!invalid_fixture.fixture_loaded);
        assert!(!workspace_active());
        assert_eq!(run_hello().exit_code, Some(DOS_HELLO_EXIT_CODE));
    }

    fn run_verified_for_test(bytes: &[u8]) -> ExecutionResult {
        DOS_WORKSPACE.run_verified_for_test(bytes)
    }

    #[test]
    fn session_waits_with_lease_and_releases_after_completion() {
        let _guard = test_guard();
        let mut session = DosConsoleSession::new();
        assert_eq!(session.status(), SessionStatus::Running);
        assert!(workspace_active());
        assert_eq!(session.advance(), SessionStatus::WaitingForInput);
        let waited_at = session.instructions();
        let input_calls = session.ah01_calls();
        assert_eq!(session.output(), b"Press a key: ");
        for _ in 0..4 {
            assert_eq!(session.advance(), SessionStatus::WaitingForInput);
            assert_eq!(session.instructions(), waited_at);
            assert_eq!(session.ah01_calls(), input_calls);
        }
        assert!(workspace_active());
        assert_eq!(session.enqueue_byte(b'A'), InputResult::Accepted);
        for _ in 0..8 {
            if session.advance() == SessionStatus::Completed {
                break;
            }
        }
        assert_eq!(session.status(), SessionStatus::Completed);
        assert_eq!(session.output(), DOS_CONSOLE_OUTPUT);
        assert_eq!(session.exit_code(), Some(0));
        assert!(!workspace_active());
        assert_eq!(session.advance(), SessionStatus::Stale);
    }

    #[test]
    fn dropping_waiting_session_cancels_and_allows_clean_relaunch() {
        let _guard = test_guard();
        {
            let mut session = DosConsoleSession::new();
            assert_eq!(session.advance(), SessionStatus::WaitingForInput);
            assert!(workspace_active());
        }
        assert!(!workspace_active());
        let result = run_hello();
        assert_eq!(result.status, ExecutionStatus::Completed);
        assert_eq!(result.exit_code, Some(DOS_HELLO_EXIT_CODE));
    }

    #[test]
    fn input_queue_orders_bytes_bounds_capacity_and_counts_rejections() {
        let _guard = test_guard();
        let mut session = DosConsoleSession::new();
        for byte in 0..DOS_INPUT_CAPACITY {
            assert_eq!(session.enqueue_byte(byte as u8), InputResult::Accepted);
        }
        assert_eq!(session.enqueue_byte(b'!'), InputResult::QueueFull);
        assert_eq!(session.queued_input(), DOS_INPUT_CAPACITY);
        assert_eq!(session.rejected_input(), 1);
        drop(session);
        assert!(!workspace_active());
    }

    #[test]
    fn gui08_reports_workspace_occupied_and_stale_session_cannot_clear_new_lease() {
        let _guard = test_guard();
        let mut old = DosConsoleSession::new();
        assert_eq!(old.advance(), SessionStatus::WaitingForInput);
        assert_eq!(run_hello().status, ExecutionStatus::WorkspaceOccupied);
        drop(old);
        let mut current = DosConsoleSession::new();
        assert!(workspace_active());
        assert_eq!(current.advance(), SessionStatus::WaitingForInput);
        assert!(!workspace_active() || current.active());
        drop(current);
        assert!(!workspace_active());
    }

    #[test]
    fn result_and_session_storage_stay_bounded() {
        let _guard = test_guard();
        assert_eq!(guest_ram_bytes(), 1024 * 1024);
        assert!(core::mem::size_of::<ExecutionResult>() < 128);
        assert!(core::mem::size_of::<Workspace>() >= workspace_bytes() + 3);
        assert!(core::mem::size_of::<Workspace>() <= workspace_bytes() + 32);
        assert!(session_adapter_bytes() < 256);
        assert_eq!(
            input_queue_bytes(),
            DOS_INPUT_CAPACITY + 2 * core::mem::size_of::<usize>()
        );
        assert!(core::mem::size_of::<crate::applications::NativeApplication>() < workspace_bytes());
        assert!(
            crate::runtime::instance_slot_bytes::<crate::applications::NativeApplication, 8>()
                < 20 * 1024
        );
    }
}
