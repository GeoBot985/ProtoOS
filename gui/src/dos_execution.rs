//! One fixed DOS interpreter workspace for the bounded GUI-08 specimen.
//!
//! The workspace is deliberately separate from `NativeApplication` and the
//! shared GUI runtime slots. It is statically reserved and reused; releasing
//! the logical session does not release its physical storage.

use core::cell::UnsafeCell;
use core::sync::atomic::{AtomicBool, Ordering};

use protoos_dos16::{Error as DosError, Machine, ResultRecord};

pub const DISPLAY_OUTPUT_CAPACITY: usize = 64;
pub const DOS_HELLO_COM: &[u8] = include_bytes!("../../specimens/retro-r5/hello.com");
pub const DOS_HELLO_OUTPUT: &[u8] = b"Hello from ProtoOS DOS\r\n";
pub const DOS_HELLO_EXIT_CODE: u8 = 0x2a;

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

struct Workspace {
    occupied: AtomicBool,
    machine: UnsafeCell<Machine>,
}

// Access is serialized by `occupied`; DOS execution is called only from the
// GUI's normal event-dispatch context, never from an IRQ handler.
unsafe impl Sync for Workspace {}

impl Workspace {
    const fn new() -> Self {
        Self {
            occupied: AtomicBool::new(false),
            machine: UnsafeCell::new(Machine::new()),
        }
    }

    fn run(&self, bytes: &[u8], is_fixture: bool) -> ExecutionResult {
        if self
            .occupied
            .compare_exchange(false, true, Ordering::Acquire, Ordering::Relaxed)
            .is_err()
        {
            return ExecutionResult::occupied();
        }
        let lease = WorkspaceLease(&self.occupied);
        let machine = unsafe { &mut *self.machine.get() };
        machine.reset();
        let loaded = match machine.load_com(bytes) {
            Ok(()) => true,
            Err(error) => {
                let result = ExecutionResult::failed(error, false, machine);
                machine.reset();
                drop(lease);
                return result;
            }
        };
        if is_fixture && !machine.verify_loaded_com(DOS_HELLO_COM) {
            let result = ExecutionResult::failed(DosError::Truncated, false, machine);
            machine.reset();
            drop(lease);
            return result;
        }
        let result = machine.run();
        let result = match result {
            Ok(record) => ExecutionResult::completed(record, machine, loaded && is_fixture),
            Err(error) => ExecutionResult::failed(error, loaded && is_fixture, machine),
        };
        machine.reset();
        drop(lease);
        result
    }
}

struct WorkspaceLease<'a>(&'a AtomicBool);

impl Drop for WorkspaceLease<'_> {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Release);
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
    DOS_WORKSPACE.run(DOS_HELLO_COM, true)
}

pub const fn workspace_bytes() -> usize {
    core::mem::size_of::<Machine>()
}

pub const fn guest_ram_bytes() -> usize {
    protoos_dos16::MEMORY_SIZE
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

        let invalid_fixture = DOS_WORKSPACE.run(&[0x0f], true);
        assert_eq!(invalid_fixture.status, ExecutionStatus::Error);
        assert_eq!(invalid_fixture.error, Some(DosError::Truncated));
        assert!(!invalid_fixture.fixture_loaded);
        assert!(!DOS_WORKSPACE.occupied.load(Ordering::Acquire));

        let relaunched = run_hello();
        assert_eq!(relaunched.status, ExecutionStatus::Completed);
        assert_eq!(
            &relaunched.output[..relaunched.output_len],
            DOS_HELLO_OUTPUT
        );
        assert_eq!(relaunched.exit_code, Some(DOS_HELLO_EXIT_CODE));
        assert!(relaunched.fixture_loaded);
    }

    #[test]
    fn invalid_com_and_unsupported_program_operations_are_controlled() {
        let _guard = test_guard();
        let invalid = DOS_WORKSPACE.run(&[], false);
        assert_eq!(invalid.status, ExecutionStatus::Error);
        assert_eq!(invalid.error, Some(DosError::Empty));

        let opcode = DOS_WORKSPACE.run(&[0x0f], false);
        assert_eq!(opcode.status, ExecutionStatus::Error);
        assert_eq!(opcode.error, Some(DosError::UnsupportedOpcode(0x0f)));

        let service = DOS_WORKSPACE.run(&[0xb4, 0xff, 0xcd, 0x21], false);
        assert_eq!(service.status, ExecutionStatus::Error);
        assert_eq!(service.error, Some(DosError::UnsupportedDosFunction(0xff)));

        let relaunch = run_hello();
        assert_eq!(relaunch.status, ExecutionStatus::Completed);
        assert_eq!(relaunch.exit_code, Some(DOS_HELLO_EXIT_CODE));
    }

    #[test]
    fn budget_exhaustion_and_workspace_contention_are_deterministic() {
        let _guard = test_guard();
        let loop_program = DOS_WORKSPACE.run(&[0xeb, 0xfe], false);
        assert_eq!(loop_program.status, ExecutionStatus::Error);
        assert_eq!(loop_program.error, Some(DosError::InstructionBudget));
        assert_eq!(run_hello().exit_code, Some(DOS_HELLO_EXIT_CODE));

        DOS_WORKSPACE.occupied.store(true, Ordering::Release);
        let busy = run_hello();
        DOS_WORKSPACE.occupied.store(false, Ordering::Release);
        assert_eq!(busy.status, ExecutionStatus::WorkspaceOccupied);
        assert_eq!(busy.exit_code, None);
        assert!(!busy.fixture_loaded);
    }

    #[test]
    fn result_storage_is_small_and_workspace_is_singleton() {
        let _guard = test_guard();
        assert_eq!(guest_ram_bytes(), 1024 * 1024);
        assert!(core::mem::size_of::<ExecutionResult>() < 128);
        assert!(core::mem::size_of::<Workspace>() >= workspace_bytes() + 1);
        assert!(core::mem::size_of::<Workspace>() < workspace_bytes() + 64);
        assert_eq!(protoos_dos16::MAX_OUTPUT, 512);
        assert!(core::mem::size_of::<crate::applications::NativeApplication>() < workspace_bytes());
        assert!(
            crate::runtime::instance_slot_bytes::<crate::applications::NativeApplication, 8>()
                < 16 * 1024
        );
    }
}
