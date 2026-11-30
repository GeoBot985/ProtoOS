//! One fixed DOS interpreter workspace shared by the bounded DOS GUI apps.
//!
//! A session owns the logical workspace lease across slices, including while
//! waiting for keyboard input. A short access guard serializes every mutable
//! access to the machine stored in `UnsafeCell`.

use core::cell::UnsafeCell;
use core::hint::spin_loop;
use core::sync::atomic::{AtomicBool, AtomicU8, AtomicU32, Ordering};

use crate::dos_catalog::{DosSpecimen, ExecutionProfile, ExpectedResult};
use protoos_dos16::{Error as DosError, Machine, ResultRecord, SliceOutcome};

pub const DISPLAY_OUTPUT_CAPACITY: usize = 64;
pub const DOS_CONSOLE_OUTPUT_CAPACITY: usize = 128;
pub const DOS_INPUT_CAPACITY: usize = 32;
pub const DOS_SLICE_OPERATION_BUDGET: u32 = 32;
pub const DOS_VGA_SLICE_OPERATION_BUDGET: u32 = 4096;
pub const DOS_VGA_TOTAL_OPERATION_BUDGET: u32 = 250_000;
pub const DOS_VGA_FRAME_BYTES: usize = protoos_dos16::VGA_VISIBLE_BYTES;
pub const DOS_HELLO_COM: &[u8] = include_bytes!("../../specimens/retro-r5/hello.com");
pub const DOS_HELLO_OUTPUT: &[u8] = b"Hello from ProtoOS DOS\r\n";
pub const DOS_HELLO_EXIT_CODE: u8 = 0x2a;
pub const DOS_CONSOLE_COM: &[u8] = include_bytes!("../../specimens/retro-r6/interactive.com");
pub const DOS_CONSOLE_OUTPUT: &[u8] = b"Press a key: A\r\nYou pressed: A\r\n";
pub const DOS_VGA_COM: &[u8] = include_bytes!("../../specimens/retro-r7/graphics.com");

static VGA_SNAPSHOT_GENERATION: AtomicU32 = AtomicU32::new(0);
static VGA_SNAPSHOT_VALID: AtomicBool = AtomicBool::new(false);
static VGA_SNAPSHOT: [AtomicU8; DOS_VGA_FRAME_BYTES] =
    [const { AtomicU8::new(0) }; DOS_VGA_FRAME_BYTES];

fn invalidate_vga_snapshot() {
    VGA_SNAPSHOT_VALID.store(false, Ordering::Release);
}

fn copy_vga_snapshot(memory: &[u8]) -> u64 {
    let mut hash = 0xcbf29ce484222325u64;
    for (target, source) in VGA_SNAPSHOT
        .iter()
        .zip(memory.iter())
        .take(DOS_VGA_FRAME_BYTES)
    {
        target.store(*source, Ordering::Relaxed);
        hash = (hash ^ *source as u64).wrapping_mul(0x100000001b3);
    }
    hash
}

fn publish_vga_snapshot(generation: u32) {
    VGA_SNAPSHOT_GENERATION.store(generation, Ordering::Release);
    VGA_SNAPSHOT_VALID.store(true, Ordering::Release);
}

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

/// Small per-window controller; the 64,000-byte snapshot is shared globally
/// and tagged with this session generation.
pub struct DosVgaSession {
    generation: u32,
    active: bool,
    input: ByteQueue,
    status: SessionStatus,
    error: Option<DosError>,
    exit_code: Option<u8>,
    instructions: u32,
    mode13_set_count: u32,
    vga_write_count: u32,
    video_mode: u8,
    ah08_calls: u32,
    ah4c_calls: u32,
    last_vga_write_count: u32,
    accepted_input: u32,
    rejected_input: u32,
    frame_copies: u32,
    frame_hash: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ObservedOutcome {
    NotRun,
    Running,
    WaitingForInput,
    Terminated,
    UnsupportedOpcode,
    UnsupportedInterrupt,
    UnsupportedDosService,
    BudgetExceeded,
    Error,
    Cancelled,
    WorkspaceOccupied,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExpectationResult {
    NotAssessed,
    Pass,
    ExpectedFailure,
    Mismatch,
}

/// Bounded catalog-selected execution state. The DOS `Machine` remains in the
/// single shared workspace; this adapter stores only captured presentation and
/// diagnostic data.
pub struct DosLabSession {
    specimen_id: &'static str,
    generation: u32,
    active: bool,
    input: ByteQueue,
    output: [u8; protoos_dos16::MAX_OUTPUT],
    output_len: usize,
    output_seen: usize,
    status: SessionStatus,
    observed: ObservedOutcome,
    expectation: ExpectationResult,
    error: Option<DosError>,
    diagnostic: protoos_dos16::FailureDiagnostic,
    exit_code: Option<u8>,
    instructions: u32,
    operations: u32,
    ah01_calls: u32,
    ah02_calls: u32,
    ah08_calls: u32,
    ah09_calls: u32,
    ah4c_calls: u32,
    video_mode: u8,
    vga_write_count: u32,
    accepted_input: u32,
    rejected_input: u32,
    peak_queued_input: u32,
    frame_copies: u32,
    frame_hash: u64,
    initial_frame_hash: Option<u64>,
    last_frame_write_count: u32,
}

impl DosLabSession {
    pub fn new(specimen: &'static DosSpecimen) -> Self {
        let mut session = Self {
            specimen_id: specimen.id,
            generation: 0,
            active: false,
            input: ByteQueue::new(),
            output: [0; protoos_dos16::MAX_OUTPUT],
            output_len: 0,
            output_seen: 0,
            status: SessionStatus::WorkspaceOccupied,
            observed: ObservedOutcome::WorkspaceOccupied,
            expectation: ExpectationResult::NotAssessed,
            error: None,
            diagnostic: protoos_dos16::FailureDiagnostic::empty(),
            exit_code: None,
            instructions: 0,
            operations: 0,
            ah01_calls: 0,
            ah02_calls: 0,
            ah08_calls: 0,
            ah09_calls: 0,
            ah4c_calls: 0,
            video_mode: 3,
            vga_write_count: 0,
            accepted_input: 0,
            rejected_input: 0,
            peak_queued_input: 0,
            frame_copies: 0,
            frame_hash: 0,
            initial_frame_hash: None,
            last_frame_write_count: 0,
        };
        match DOS_WORKSPACE.begin_lab(specimen) {
            Ok(generation) => {
                session.generation = generation;
                session.active = true;
                session.status = SessionStatus::Running;
                session.observed = ObservedOutcome::Running;
            }
            Err(BeginError::WorkspaceOccupied) => {}
            Err(BeginError::Load(error)) => {
                session.status = SessionStatus::Error;
                session.observed = ObservedOutcome::Error;
                session.error = Some(error);
            }
        }
        session
    }

    pub const fn specimen_id(&self) -> &'static str {
        self.specimen_id
    }
    pub const fn status(&self) -> SessionStatus {
        self.status
    }
    pub const fn observed(&self) -> ObservedOutcome {
        self.observed
    }
    pub const fn expectation(&self) -> ExpectationResult {
        self.expectation
    }
    pub const fn error(&self) -> Option<DosError> {
        self.error
    }
    pub const fn diagnostic(&self) -> protoos_dos16::FailureDiagnostic {
        self.diagnostic
    }
    pub const fn exit_code(&self) -> Option<u8> {
        self.exit_code
    }
    pub const fn instructions(&self) -> u32 {
        self.instructions
    }
    pub const fn operations(&self) -> u32 {
        self.operations
    }
    pub const fn ah01_calls(&self) -> u32 {
        self.ah01_calls
    }
    pub const fn ah02_calls(&self) -> u32 {
        self.ah02_calls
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
    pub const fn video_mode(&self) -> u8 {
        self.video_mode
    }
    pub const fn vga_write_count(&self) -> u32 {
        self.vga_write_count
    }
    pub const fn accepted_input(&self) -> u32 {
        self.accepted_input
    }
    pub const fn rejected_input(&self) -> u32 {
        self.rejected_input
    }
    pub const fn peak_queued_input(&self) -> u32 {
        self.peak_queued_input
    }
    pub const fn queued_input(&self) -> usize {
        self.input.length
    }
    pub const fn frame_hash(&self) -> u64 {
        self.frame_hash
    }
    pub const fn initial_frame_hash(&self) -> Option<u64> {
        self.initial_frame_hash
    }
    pub const fn frame_copies(&self) -> u32 {
        self.frame_copies
    }
    pub const fn active(&self) -> bool {
        self.active
    }
    pub fn output(&self) -> &[u8] {
        &self.output[..self.output_len]
    }
    pub const fn adapter_bytes() -> usize {
        core::mem::size_of::<Self>()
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
                self.peak_queued_input = self.peak_queued_input.max(self.input.length as u32);
                InputResult::Accepted
            }
            Err(()) => {
                self.rejected_input = self.rejected_input.saturating_add(1);
                InputResult::QueueFull
            }
        }
    }
    pub fn advance(&mut self, specimen: &'static DosSpecimen) -> SessionStatus {
        if !self.active || specimen.id != self.specimen_id {
            return SessionStatus::Stale;
        }
        DOS_WORKSPACE.advance_lab(self, specimen)
    }
    pub fn stop(&mut self) {
        if self.active {
            DOS_WORKSPACE.cancel_lab(self.generation);
            self.active = false;
        }
        self.status = SessionStatus::Stale;
        self.observed = ObservedOutcome::Cancelled;
        self.expectation = ExpectationResult::NotAssessed;
    }
    pub fn snapshot_pixel(&self, index: usize) -> Option<u8> {
        if index >= DOS_VGA_FRAME_BYTES
            || self.frame_copies == 0
            || !VGA_SNAPSHOT_VALID.load(Ordering::Acquire)
            || VGA_SNAPSHOT_GENERATION.load(Ordering::Acquire) != self.generation
        {
            return None;
        }
        Some(VGA_SNAPSHOT[index].load(Ordering::Relaxed))
    }
}

impl Drop for DosLabSession {
    fn drop(&mut self) {
        if self.active {
            DOS_WORKSPACE.cancel_lab(self.generation);
            self.active = false;
        }
    }
}

fn assess_expectation(
    specimen: &'static DosSpecimen,
    session: &DosLabSession,
    failure: Option<DosError>,
) -> ExpectationResult {
    match specimen.expected {
        ExpectedResult::ExitAndOutput { code, output } => {
            if failure.is_none() && session.exit_code == Some(code) && session.output() == output {
                ExpectationResult::Pass
            } else {
                ExpectationResult::Mismatch
            }
        }
        ExpectedResult::InteractiveText { code, output, .. } => {
            if failure.is_none()
                && session.exit_code == Some(code)
                && session.output() == output
                && session.accepted_input != 0
            {
                ExpectationResult::Pass
            } else {
                ExpectationResult::Mismatch
            }
        }
        ExpectedResult::Graphics {
            code,
            initial_fnv1a64,
        } => {
            if failure.is_none()
                && session.exit_code == Some(code)
                && session.initial_frame_hash == Some(initial_fnv1a64)
                && session.frame_copies > 0
            {
                ExpectationResult::Pass
            } else {
                ExpectationResult::Mismatch
            }
        }
        ExpectedResult::UnsupportedOpcode(expected) => {
            if failure == Some(DosError::UnsupportedOpcode(expected))
                && session.diagnostic.opcode == Some(expected)
            {
                ExpectationResult::ExpectedFailure
            } else {
                ExpectationResult::Mismatch
            }
        }
        ExpectedResult::UnsupportedDosService(expected) => {
            if failure == Some(DosError::UnsupportedDosFunction(expected))
                && session.diagnostic.interrupt == Some(0x21)
                && session.diagnostic.dos_service == Some(expected)
            {
                ExpectationResult::ExpectedFailure
            } else {
                ExpectationResult::Mismatch
            }
        }
        ExpectedResult::InstructionBudget => {
            if failure == Some(DosError::InstructionBudget) {
                ExpectationResult::ExpectedFailure
            } else {
                ExpectationResult::Mismatch
            }
        }
    }
}

impl DosVgaSession {
    pub fn new() -> Self {
        let mut session = Self {
            generation: 0,
            active: false,
            input: ByteQueue::new(),
            status: SessionStatus::WorkspaceOccupied,
            error: None,
            exit_code: None,
            instructions: 0,
            mode13_set_count: 0,
            vga_write_count: 0,
            video_mode: 3,
            ah08_calls: 0,
            ah4c_calls: 0,
            last_vga_write_count: 0,
            accepted_input: 0,
            rejected_input: 0,
            frame_copies: 0,
            frame_hash: 0,
        };
        match DOS_WORKSPACE.begin_vga(DOS_VGA_COM) {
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
    pub const fn active(&self) -> bool {
        self.active
    }
    pub const fn instructions(&self) -> u32 {
        self.instructions
    }
    pub const fn mode13_set_count(&self) -> u32 {
        self.mode13_set_count
    }
    pub const fn vga_write_count(&self) -> u32 {
        self.vga_write_count
    }
    pub const fn video_mode(&self) -> u8 {
        self.video_mode
    }
    pub const fn ah08_calls(&self) -> u32 {
        self.ah08_calls
    }
    pub const fn ah4c_calls(&self) -> u32 {
        self.ah4c_calls
    }
    pub const fn exit_code(&self) -> Option<u8> {
        self.exit_code
    }
    pub const fn error(&self) -> Option<DosError> {
        self.error
    }
    pub const fn accepted_input(&self) -> u32 {
        self.accepted_input
    }
    pub const fn rejected_input(&self) -> u32 {
        self.rejected_input
    }
    pub const fn frame_copies(&self) -> u32 {
        self.frame_copies
    }
    pub const fn frame_hash(&self) -> u64 {
        self.frame_hash
    }
    pub const fn adapter_bytes() -> usize {
        core::mem::size_of::<Self>()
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

    pub fn advance(&mut self) -> SessionStatus {
        if !self.active {
            return SessionStatus::Stale;
        }
        DOS_WORKSPACE.advance_vga(self)
    }

    /// Read one indexed pixel only when the current VGA session owns the frame.
    pub fn snapshot_pixel(&self, index: usize) -> Option<u8> {
        if index >= DOS_VGA_FRAME_BYTES
            || !matches!(
                self.status,
                SessionStatus::Running | SessionStatus::WaitingForInput | SessionStatus::Completed
            )
            || !VGA_SNAPSHOT_VALID.load(Ordering::Acquire)
            || VGA_SNAPSHOT_GENERATION.load(Ordering::Acquire) != self.generation
        {
            return None;
        }
        Some(VGA_SNAPSHOT[index].load(Ordering::Relaxed))
    }
}

impl Drop for DosVgaSession {
    fn drop(&mut self) {
        if self.active {
            DOS_WORKSPACE.cancel_vga(self.generation);
            self.active = false;
        }
    }
}

impl Default for DosVgaSession {
    fn default() -> Self {
        Self::new()
    }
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

    fn begin_vga(&self, bytes: &[u8]) -> Result<u32, BeginError> {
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
        machine.set_budget(DOS_VGA_TOTAL_OPERATION_BUDGET);
        let generation = self
            .generation
            .fetch_add(1, Ordering::AcqRel)
            .wrapping_add(1);
        VGA_SNAPSHOT_VALID.store(false, Ordering::Release);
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

    fn begin_lab(&self, specimen: &'static DosSpecimen) -> Result<u32, BeginError> {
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
        machine.set_budget(specimen.total_budget);
        let generation = self
            .generation
            .fetch_add(1, Ordering::AcqRel)
            .wrapping_add(1);
        VGA_SNAPSHOT_VALID.store(false, Ordering::Release);
        let result = machine.load_com(specimen.bytes).and_then(|()| {
            machine
                .verify_loaded_com(specimen.bytes)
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

    fn advance_vga(&self, session: &mut DosVgaSession) -> SessionStatus {
        let access = self.access();
        if !self.leased.load(Ordering::Acquire)
            || self.generation.load(Ordering::Acquire) != session.generation
        {
            session.active = false;
            session.status = SessionStatus::Stale;
            return SessionStatus::Stale;
        }
        let machine = unsafe { &mut *self.machine.get() };
        let outcome = machine
            .execute_slice_with_io(DOS_VGA_SLICE_OPERATION_BUDGET, || Ok(session.input.pop()));
        session.instructions = machine.instruction_count();
        let writes = machine.vga_write_count();
        session.mode13_set_count = machine.mode13_set_count();
        session.vga_write_count = writes;
        session.video_mode = machine.video_mode();
        session.ah08_calls = machine.ah08_calls();
        session.ah4c_calls = machine.ah4c_calls();
        let presentation_boundary = matches!(
            outcome,
            SliceOutcome::WaitingForInput | SliceOutcome::Terminated(_)
        );
        if presentation_boundary
            && machine.video_mode() == 0x13
            && writes != session.last_vga_write_count
        {
            if let Some(memory) = machine.vga_memory() {
                invalidate_vga_snapshot();
                let hash = copy_vga_snapshot(memory);
                session.frame_hash = hash;
                session.last_vga_write_count = writes;
                session.frame_copies = session.frame_copies.saturating_add(1);
                publish_vga_snapshot(session.generation);
            }
        }
        let failed = match outcome {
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
                false
            }
            SliceOutcome::Failed(error) => {
                session.status = SessionStatus::Error;
                session.error = Some(error);
                session.active = false;
                true
            }
        };
        let finished = !session.active;
        if failed || finished {
            machine.reset();
            if failed {
                self.generation.fetch_add(1, Ordering::AcqRel);
            }
        }
        let status = session.status;
        drop(access);
        if failed || finished {
            self.leased.store(false, Ordering::Release);
        }
        status
    }

    fn advance_lab(
        &self,
        session: &mut DosLabSession,
        specimen: &'static DosSpecimen,
    ) -> SessionStatus {
        let access = self.access();
        if !self.leased.load(Ordering::Acquire)
            || self.generation.load(Ordering::Acquire) != session.generation
        {
            session.active = false;
            session.status = SessionStatus::Stale;
            session.observed = ObservedOutcome::Error;
            return SessionStatus::Stale;
        }
        let machine = unsafe { &mut *self.machine.get() };
        let slice = match specimen.profile {
            ExecutionProfile::Text | ExecutionProfile::Negative => specimen.slice_budget,
            ExecutionProfile::Graphics => specimen.slice_budget,
        };
        let outcome = machine.execute_slice_with_graphics_io(
            slice,
            || Ok(session.input.pop()),
            |_| Ok(()),
            |_| Ok(()),
        );
        let available = machine.output_len().min(session.output.len());
        if available > session.output_seen {
            session.output[session.output_seen..available]
                .copy_from_slice(&machine.output[session.output_seen..available]);
            session.output_len = available;
            session.output_seen = available;
        }
        session.instructions = machine.instruction_count();
        session.operations = machine.operation_count();
        session.ah01_calls = machine.ah01_calls();
        session.ah02_calls = machine.ah02_calls();
        session.ah08_calls = machine.ah08_calls();
        session.ah09_calls = machine.ah09_calls();
        session.ah4c_calls = machine.ah4c_calls();
        session.video_mode = machine.video_mode();
        session.vga_write_count = machine.vga_write_count();
        let writes = machine.vga_write_count();
        let present_boundary = matches!(
            outcome,
            SliceOutcome::WaitingForInput | SliceOutcome::Terminated(_)
        );
        if specimen.profile == ExecutionProfile::Graphics
            && present_boundary
            && machine.video_mode() == 0x13
            && writes != session.last_frame_write_count
        {
            if let Some(memory) = machine.vga_memory() {
                invalidate_vga_snapshot();
                let hash = copy_vga_snapshot(memory);
                session.frame_hash = hash;
                session.frame_copies = session.frame_copies.saturating_add(1);
                if session.initial_frame_hash.is_none() {
                    session.initial_frame_hash = Some(hash);
                }
                session.last_frame_write_count = writes;
                publish_vga_snapshot(session.generation);
            }
        }
        let release = match outcome {
            SliceOutcome::Yielded => {
                session.status = SessionStatus::Running;
                session.observed = ObservedOutcome::Running;
                false
            }
            SliceOutcome::WaitingForInput => {
                session.status = SessionStatus::WaitingForInput;
                session.observed = ObservedOutcome::WaitingForInput;
                false
            }
            SliceOutcome::Terminated(record) => {
                session.status = SessionStatus::Completed;
                session.observed = ObservedOutcome::Terminated;
                session.exit_code = Some(record.exit_code);
                session.active = false;
                session.expectation = assess_expectation(specimen, session, None);
                true
            }
            SliceOutcome::Failed(error) => {
                session.status = SessionStatus::Error;
                session.error = Some(error);
                session.diagnostic = machine.failure_diagnostic();
                session.observed = match error {
                    DosError::UnsupportedOpcode(_) => ObservedOutcome::UnsupportedOpcode,
                    DosError::UnsupportedInterrupt(_) => ObservedOutcome::UnsupportedInterrupt,
                    DosError::UnsupportedDosFunction(_) | DosError::UnsupportedVideoFunction(_) => {
                        ObservedOutcome::UnsupportedDosService
                    }
                    DosError::InstructionBudget => ObservedOutcome::BudgetExceeded,
                    _ => ObservedOutcome::Error,
                };
                session.active = false;
                session.expectation = assess_expectation(specimen, session, Some(error));
                true
            }
        };
        if release {
            machine.reset();
        }
        let status = session.status;
        drop(access);
        if release {
            self.leased.store(false, Ordering::Release);
        }
        status
    }

    fn cancel_lab(&self, generation: u32) {
        let access = self.access();
        let release = self.leased.load(Ordering::Acquire)
            && self.generation.load(Ordering::Acquire) == generation;
        if release {
            let machine = unsafe { &mut *self.machine.get() };
            machine.reset();
            self.generation.fetch_add(1, Ordering::AcqRel);
            VGA_SNAPSHOT_VALID.store(false, Ordering::Release);
        }
        drop(access);
        if release {
            self.leased.store(false, Ordering::Release);
        }
    }

    fn cancel_vga(&self, generation: u32) {
        let access = self.access();
        let release = self.leased.load(Ordering::Acquire)
            && self.generation.load(Ordering::Acquire) == generation;
        if release {
            let machine = unsafe { &mut *self.machine.get() };
            machine.reset();
            self.generation.fetch_add(1, Ordering::AcqRel);
            VGA_SNAPSHOT_VALID.store(false, Ordering::Release);
        }
        drop(access);
        if release {
            self.leased.store(false, Ordering::Release);
        }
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

pub const fn vga_snapshot_bytes() -> usize {
    DOS_VGA_FRAME_BYTES
}
pub const fn vga_session_adapter_bytes() -> usize {
    DosVgaSession::adapter_bytes()
}

pub const fn dos_lab_session_adapter_bytes() -> usize {
    DosLabSession::adapter_bytes()
}

pub fn palette_rgb(index: u8) -> (u8, u8, u8) {
    const EGA: [[u8; 3]; 16] = [
        [0, 0, 0],
        [0, 0, 42],
        [0, 42, 0],
        [0, 42, 42],
        [42, 0, 0],
        [42, 0, 42],
        [42, 21, 0],
        [42, 42, 42],
        [21, 21, 21],
        [21, 21, 63],
        [21, 63, 21],
        [21, 63, 63],
        [63, 21, 21],
        [63, 21, 63],
        [63, 63, 21],
        [63, 63, 63],
    ];
    let values = if index < 16 {
        EGA[index as usize]
    } else if index < 232 {
        const LEVELS: [u8; 6] = [0, 12, 24, 36, 48, 63];
        let cube = (index - 16) as usize;
        [LEVELS[cube / 36], LEVELS[(cube / 6) % 6], LEVELS[cube % 6]]
    } else {
        let gray = ((index - 232) as u16 * 63 / 23) as u8;
        [gray; 3]
    };
    let expand = |channel: u8| ((channel as u16 * 255 + 31) / 63) as u8;
    (expand(values[0]), expand(values[1]), expand(values[2]))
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

    #[test]
    fn r7_vga_session_slices_draws_moves_terminates_and_releases_for_relaunch() {
        let _guard = test_guard();
        let mut session = DosVgaSession::new();
        assert!(session.active());
        assert_eq!(session.status(), SessionStatus::Running);
        let mut prior = 0;
        for _ in 0..32 {
            if session.advance() == SessionStatus::WaitingForInput {
                break;
            }
            assert!(session.instructions().saturating_sub(prior) <= DOS_VGA_SLICE_OPERATION_BUDGET);
            prior = session.instructions();
        }
        assert_eq!(session.status(), SessionStatus::WaitingForInput);
        assert_eq!(session.mode13_set_count(), 1);
        assert!(session.vga_write_count() >= DOS_VGA_FRAME_BYTES as u32);
        assert_eq!(session.frame_copies(), 1);
        assert_eq!(session.snapshot_pixel(92 * 320 + 152), Some(0x0c));
        assert_eq!(session.snapshot_pixel(0), Some(0));

        for key in [b'd', b'd', b'd', b'd', b's', b's'] {
            assert_eq!(session.enqueue_byte(key), InputResult::Accepted);
            for _ in 0..3 {
                if session.advance() == SessionStatus::WaitingForInput {
                    break;
                }
            }
            assert_eq!(session.status(), SessionStatus::WaitingForInput);
        }
        assert_eq!(session.snapshot_pixel(94 * 320 + 156), Some(0x0c));
        assert_eq!(session.frame_copies(), 7);
        assert_eq!(session.enqueue_byte(0x1b), InputResult::Accepted);
        for _ in 0..4 {
            if session.advance() == SessionStatus::Completed {
                break;
            }
        }
        assert_eq!(session.status(), SessionStatus::Completed);
        assert_eq!(session.exit_code(), Some(0));
        assert!(!workspace_active());
        assert_eq!(session.snapshot_pixel(94 * 320 + 156), Some(0x0c));
        drop(session);

        let mut fresh = DosVgaSession::new();
        assert!(fresh.active());
        assert_eq!(fresh.snapshot_pixel(94 * 320 + 156), None);
        assert_eq!(fresh.advance(), SessionStatus::Running);
        drop(fresh);
        assert!(!workspace_active());
    }

    #[test]
    fn fixed_r7_palette_preserves_black_and_red_entries() {
        assert_eq!(palette_rgb(0), (0, 0, 0));
        assert_eq!(palette_rgb(0x0c), (255, 85, 85));
    }

    #[test]
    fn gui11_catalog_executes_positive_interactive_and_negative_fixtures_then_reuses_workspace() {
        let _guard = test_guard();
        let hello = crate::dos_catalog::get(0).unwrap();
        let mut session = DosLabSession::new(hello);
        for _ in 0..8 {
            if session.advance(hello) == SessionStatus::Completed {
                break;
            }
        }
        assert_eq!(session.output(), b"Hello from ProtoOS DOS\r\n");
        assert_eq!(session.exit_code(), Some(42));
        assert_eq!(session.expectation(), ExpectationResult::Pass);
        assert!(!workspace_active());

        let interactive = crate::dos_catalog::get(1).unwrap();
        let mut session = DosLabSession::new(interactive);
        for _ in 0..8 {
            if session.advance(interactive) == SessionStatus::WaitingForInput {
                break;
            }
        }
        assert_eq!(session.status(), SessionStatus::WaitingForInput);
        let waiting_instructions = session.instructions();
        for _ in 0..3 {
            assert_eq!(session.advance(interactive), SessionStatus::WaitingForInput);
        }
        assert_eq!(session.instructions(), waiting_instructions);
        assert_eq!(session.enqueue_byte(b'A'), InputResult::Accepted);
        for _ in 0..8 {
            if session.advance(interactive) == SessionStatus::Completed {
                break;
            }
        }
        assert_eq!(session.output(), b"Press a key: A\r\nYou pressed: A\r\n");
        assert_eq!(session.expectation(), ExpectationResult::Pass);
        assert!(!workspace_active());

        let opcode = crate::dos_catalog::get(3).unwrap();
        let mut session = DosLabSession::new(opcode);
        assert_eq!(session.advance(opcode), SessionStatus::Error);
        assert_eq!(session.observed(), ObservedOutcome::UnsupportedOpcode);
        assert_eq!(session.expectation(), ExpectationResult::ExpectedFailure);
        assert_eq!(session.diagnostic().opcode, Some(0x0f));
        assert_eq!(
            session.diagnostic().instruction_cs,
            protoos_dos16::PSP_SEGMENT
        );
        assert_eq!(session.diagnostic().instruction_ip, 0x0100);
        assert_eq!(session.diagnostic().instruction_bytes_len, 1);
        assert!(!workspace_active());

        let service = crate::dos_catalog::get(4).unwrap();
        let mut session = DosLabSession::new(service);
        assert_eq!(session.advance(service), SessionStatus::Error);
        assert_eq!(session.observed(), ObservedOutcome::UnsupportedDosService);
        assert_eq!(session.expectation(), ExpectationResult::ExpectedFailure);
        assert_eq!(session.diagnostic().interrupt, Some(0x21));
        assert_eq!(session.diagnostic().dos_service, Some(0xff));
        assert_eq!(session.diagnostic().instruction_ip, 0x0102);
        assert!(!workspace_active());

        let budget = crate::dos_catalog::get(5).unwrap();
        let mut session = DosLabSession::new(budget);
        for _ in 0..4 {
            if session.advance(budget) == SessionStatus::Error {
                break;
            }
        }
        assert_eq!(session.observed(), ObservedOutcome::BudgetExceeded);
        assert_eq!(session.expectation(), ExpectationResult::ExpectedFailure);
        assert_eq!(session.instructions(), 64);
        assert!(!workspace_active());
        assert_eq!(run_hello().exit_code, Some(42));
    }

    #[test]
    fn gui11_reports_workspace_contention_without_terminating_existing_console() {
        let _guard = test_guard();
        let mut console = DosConsoleSession::new();
        assert_eq!(console.advance(), SessionStatus::WaitingForInput);
        let hello = crate::dos_catalog::get(0).unwrap();
        let lab = DosLabSession::new(hello);
        assert_eq!(lab.status(), SessionStatus::WorkspaceOccupied);
        assert_eq!(lab.observed(), ObservedOutcome::WorkspaceOccupied);
        assert!(console.active());
        assert_eq!(console.status(), SessionStatus::WaitingForInput);
        drop(lab);
        assert!(workspace_active());
        drop(console);
        assert!(!workspace_active());
    }

    #[test]
    fn gui11_vga_snapshot_stays_invalid_until_copy_and_generation_are_published() {
        let _guard = test_guard();
        let previous_generation = VGA_SNAPSHOT_GENERATION.load(Ordering::Acquire);
        let next_generation = previous_generation.wrapping_add(1);
        let frame = [0x5a; DOS_VGA_FRAME_BYTES];

        VGA_SNAPSHOT_VALID.store(true, Ordering::Release);
        invalidate_vga_snapshot();
        assert!(!VGA_SNAPSHOT_VALID.load(Ordering::Acquire));
        assert_eq!(
            VGA_SNAPSHOT_GENERATION.load(Ordering::Acquire),
            previous_generation
        );

        let _frame_hash = copy_vga_snapshot(&frame);
        assert!(!VGA_SNAPSHOT_VALID.load(Ordering::Acquire));
        assert_eq!(
            VGA_SNAPSHOT_GENERATION.load(Ordering::Acquire),
            previous_generation
        );
        assert!(
            VGA_SNAPSHOT
                .iter()
                .all(|byte| byte.load(Ordering::Relaxed) == 0x5a)
        );

        publish_vga_snapshot(next_generation);
        assert!(VGA_SNAPSHOT_VALID.load(Ordering::Acquire));
        assert_eq!(
            VGA_SNAPSHOT_GENERATION.load(Ordering::Acquire),
            next_generation
        );
    }

    #[test]
    fn gui11_graphics_uses_shared_frame_snapshot_and_cancellation_releases_workspace() {
        let _guard = test_guard();
        let graphics = crate::dos_catalog::get(2).unwrap();
        let mut session = DosLabSession::new(graphics);
        for _ in 0..32 {
            if session.advance(graphics) == SessionStatus::WaitingForInput {
                break;
            }
        }
        assert_eq!(session.status(), SessionStatus::WaitingForInput);
        assert_eq!(session.initial_frame_hash(), Some(0xc1a6_e98c_90ae_2725));
        assert_eq!(session.snapshot_pixel(92 * 320 + 152), Some(0x0c));
        for key in b"ddddss\x1b" {
            assert_eq!(session.enqueue_byte(*key), InputResult::Accepted);
            for _ in 0..40 {
                if matches!(
                    session.advance(graphics),
                    SessionStatus::WaitingForInput | SessionStatus::Completed
                ) {
                    break;
                }
            }
        }
        assert_eq!(session.status(), SessionStatus::Completed);
        assert_eq!(session.exit_code(), Some(0));
        assert_eq!(session.expectation(), ExpectationResult::Pass);
        assert_eq!(session.frame_copies(), 7);
        assert_eq!(session.snapshot_pixel(94 * 320 + 156), Some(0x0c));
        assert!(!workspace_active());

        let mut waiting = DosLabSession::new(graphics);
        for _ in 0..32 {
            if waiting.advance(graphics) == SessionStatus::WaitingForInput {
                break;
            }
        }
        assert!(workspace_active());
        waiting.stop();
        assert_eq!(waiting.observed(), ObservedOutcome::Cancelled);
        assert!(!workspace_active());
        assert_eq!(run_hello().exit_code, Some(42));
    }
}
