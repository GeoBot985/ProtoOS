#![no_std]

#[cfg(test)]
extern crate std;

pub const MEMORY_SIZE: usize = 0x100000;
pub const VGA_MEMORY_BASE: usize = 0xA0000;
pub const VGA_MEMORY_SIZE: usize = 0x10000;
pub const VGA_VISIBLE_BYTES: usize = 320 * 200;
pub const PSP_SIZE: usize = 0x100;
pub const PSP_SEGMENT: u16 = 0x1000;
pub const PSP_BASE: usize = (PSP_SEGMENT as usize) * 16;
pub const MAX_PROGRAM: usize = 0x1_0000 - PSP_SIZE - 2;
pub const MAX_OUTPUT: usize = 512;
pub const DEFAULT_BUDGET: u32 = 10_000;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Error {
    Empty,
    TooLarge,
    Truncated,
    BadEntry,
    FetchBounds,
    DataBounds,
    StackBounds,
    UnsupportedOpcode(u8),
    OutputTooLarge,
    UnsupportedInterrupt(u8),
    UnsupportedDosFunction(u8),
    UnterminatedString,
    InstructionBudget,
    MissingTermination,
    InputTimeout,
    UnsupportedInput(u8),
    UnsupportedVideoMode(u8),
    UnsupportedVideoFunction(u8),
    GraphicsPresentation,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ResultRecord {
    pub output_len: usize,
    pub exit_code: u8,
    pub instructions: u32,
    pub operations: u32,
    pub ax: u16,
    pub ah09_calls: u32,
    pub ah01_calls: u32,
    pub ah02_calls: u32,
    pub ah08_calls: u32,
    pub ah4c_calls: u32,
    pub input_char: Option<u8>,
    pub video_mode: u8,
    pub mode13_set_count: u32,
    pub vga_write_count: u32,
}

/// Small bounded snapshot of the most recent execution failure.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct FailureDiagnostic {
    pub instruction_cs: u16,
    pub instruction_ip: u16,
    pub instruction_bytes: [u8; 8],
    pub instruction_bytes_len: u8,
    pub opcode: Option<u8>,
    pub interrupt: Option<u8>,
    pub dos_service: Option<u8>,
    pub registers_ax_bx_cx_dx: [u16; 4],
    pub instruction_count: u32,
}

impl FailureDiagnostic {
    pub const fn empty() -> Self {
        Self {
            instruction_cs: 0,
            instruction_ip: 0,
            instruction_bytes: [0; 8],
            instruction_bytes_len: 0,
            opcode: None,
            interrupt: None,
            dos_service: None,
            registers_ax_bx_cx_dx: [0; 4],
            instruction_count: 0,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SliceOutcome {
    Yielded,
    WaitingForInput,
    Terminated(ResultRecord),
    Failed(Error),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum PendingInput {
    WithEcho,
    WithoutEcho,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct PendingString {
    offset: u16,
    scanned: u16,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum InterruptOutcome {
    Completed,
    WaitingForInput,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum SliceProgress {
    Yielded,
    WaitingForInput,
    Terminated(ResultRecord),
}

#[derive(Clone)]
pub struct Machine {
    mem: [u8; MEMORY_SIZE],
    r: [u16; 8], // AX,CX,DX,BX,SP,BP,SI,DI
    cs: u16,
    ds: u16,
    es: u16,
    ss: u16,
    ip: u16,
    cf: bool,
    zf: bool,
    sf: bool,
    of: bool,
    pub output: [u8; MAX_OUTPUT],
    output_len: usize,
    loaded_len: usize,
    instructions: u32,
    operations: u32,
    budget: u32,
    terminated: bool,
    exit_code: u8,
    ah09_calls: u32,
    ah01_calls: u32,
    ah02_calls: u32,
    ah08_calls: u32,
    ah4c_calls: u32,
    input_char: Option<u8>,
    pending_input: Option<PendingInput>,
    pending_string: Option<PendingString>,
    rep_stosb_pending: bool,
    video_mode: u8,
    mode13_set_count: u32,
    vga_write_count: u32,
    last_instruction_ip: u16,
    last_instruction_opcode: Option<u8>,
    failure_diagnostic: FailureDiagnostic,
}

impl Machine {
    pub const fn new() -> Self {
        Self {
            mem: [0; MEMORY_SIZE],
            r: [0; 8],
            cs: PSP_SEGMENT,
            ds: PSP_SEGMENT,
            es: PSP_SEGMENT,
            ss: PSP_SEGMENT,
            ip: 0x0100,
            cf: false,
            zf: false,
            sf: false,
            of: false,
            output: [0; MAX_OUTPUT],
            output_len: 0,
            loaded_len: 0,
            instructions: 0,
            operations: 0,
            budget: DEFAULT_BUDGET,
            terminated: false,
            exit_code: 0,
            ah09_calls: 0,
            ah01_calls: 0,
            ah02_calls: 0,
            ah08_calls: 0,
            ah4c_calls: 0,
            input_char: None,
            pending_input: None,
            pending_string: None,
            rep_stosb_pending: false,
            video_mode: 0x03,
            mode13_set_count: 0,
            vga_write_count: 0,
            last_instruction_ip: 0x0100,
            last_instruction_opcode: None,
            failure_diagnostic: FailureDiagnostic::empty(),
        }
    }

    /// Reset guest state in place without materializing a second 1 MiB
    /// `Machine` value on the caller's stack.
    pub fn reset(&mut self) {
        self.mem.fill(0);
        self.r = [0; 8];
        self.cs = PSP_SEGMENT;
        self.ds = PSP_SEGMENT;
        self.es = PSP_SEGMENT;
        self.ss = PSP_SEGMENT;
        self.ip = 0x0100;
        self.cf = false;
        self.zf = false;
        self.sf = false;
        self.of = false;
        self.output.fill(0);
        self.output_len = 0;
        self.loaded_len = 0;
        self.instructions = 0;
        self.operations = 0;
        self.budget = DEFAULT_BUDGET;
        self.terminated = false;
        self.exit_code = 0;
        self.ah09_calls = 0;
        self.ah01_calls = 0;
        self.ah02_calls = 0;
        self.ah08_calls = 0;
        self.ah4c_calls = 0;
        self.input_char = None;
        self.pending_input = None;
        self.pending_string = None;
        self.rep_stosb_pending = false;
        self.video_mode = 0x03;
        self.mode13_set_count = 0;
        self.vga_write_count = 0;
        self.last_instruction_ip = 0x0100;
        self.last_instruction_opcode = None;
        self.failure_diagnostic = FailureDiagnostic::empty();
    }

    pub fn load_com(&mut self, bytes: &[u8]) -> Result<(), Error> {
        if bytes.is_empty() {
            return Err(Error::Empty);
        }
        if bytes.len() > MAX_PROGRAM {
            return Err(Error::TooLarge);
        }
        self.mem[PSP_BASE..PSP_BASE + 2].copy_from_slice(&[0xcd, 0x20]); // PSP signature
        self.mem[PSP_BASE + 0x80] = 0; // empty command tail
        self.mem[PSP_BASE + 0x100..PSP_BASE + 0x100 + bytes.len()].copy_from_slice(bytes);
        self.loaded_len = bytes.len();
        self.r[4] = 0xfffe;
        self.ip = 0x100;
        Ok(())
    }

    pub fn set_budget(&mut self, budget: u32) {
        self.budget = budget;
    }
    pub fn instruction_count(&self) -> u32 {
        self.instructions
    }

    pub fn operation_count(&self) -> u32 {
        self.operations
    }

    pub fn failure_diagnostic(&self) -> FailureDiagnostic {
        self.failure_diagnostic
    }

    pub fn ah01_calls(&self) -> u32 {
        self.ah01_calls
    }

    pub fn ah02_calls(&self) -> u32 {
        self.ah02_calls
    }

    pub fn ah08_calls(&self) -> u32 {
        self.ah08_calls
    }
    pub fn ah09_calls(&self) -> u32 {
        self.ah09_calls
    }
    pub fn ah4c_calls(&self) -> u32 {
        self.ah4c_calls
    }
    pub fn output_len(&self) -> usize {
        self.output_len
    }
    pub fn verify_loaded_com(&self, bytes: &[u8]) -> bool {
        bytes.len() <= MAX_PROGRAM
            && &self.mem[PSP_BASE + 0x100..PSP_BASE + 0x100 + bytes.len()] == bytes
    }
    pub fn read_byte(&self, seg: u16, off: u16) -> Result<u8, Error> {
        let p = Self::linear(seg, off)?;
        self.mem.get(p).copied().ok_or(Error::DataBounds)
    }
    fn write_byte(&mut self, seg: u16, off: u16, v: u8) -> Result<(), Error> {
        let p = Self::linear(seg, off)?;
        *self.mem.get_mut(p).ok_or(Error::DataBounds)? = v;
        if self.video_mode == 0x13
            && (VGA_MEMORY_BASE..VGA_MEMORY_BASE + VGA_VISIBLE_BYTES).contains(&p)
        {
            self.vga_write_count = self.vga_write_count.saturating_add(1);
        }
        Ok(())
    }

    pub fn video_mode(&self) -> u8 {
        self.video_mode
    }

    pub fn exit_code(&self) -> Option<u8> {
        self.terminated.then_some(self.exit_code)
    }

    pub fn mode13_set_count(&self) -> u32 {
        self.mode13_set_count
    }

    pub fn vga_memory(&self) -> Option<&[u8]> {
        (self.video_mode == 0x13)
            .then(|| &self.mem[VGA_MEMORY_BASE..VGA_MEMORY_BASE + VGA_MEMORY_SIZE])
    }

    pub fn vga_write_count(&self) -> u32 {
        self.vga_write_count
    }
    fn linear(seg: u16, off: u16) -> Result<usize, Error> {
        (seg as usize)
            .checked_mul(16)
            .and_then(|x| x.checked_add(off as usize))
            .filter(|x| *x < MEMORY_SIZE)
            .ok_or(Error::DataBounds)
    }
    fn fetch(&mut self) -> Result<u8, Error> {
        if self.cs != PSP_SEGMENT {
            return Err(Error::FetchBounds);
        }
        if self.ip < 0x0100 {
            return Err(Error::FetchBounds);
        }
        let image_offset = (self.ip - 0x0100) as usize;
        if image_offset >= self.loaded_len {
            return Err(Error::Truncated);
        }
        let p = Self::linear(self.cs, self.ip).map_err(|_| Error::FetchBounds)?;
        let b = *self.mem.get(p).ok_or(Error::FetchBounds)?;
        self.ip = self.ip.checked_add(1).ok_or(Error::FetchBounds)?;
        Ok(b)
    }
    fn fetch16(&mut self) -> Result<u16, Error> {
        let lo = self.fetch()? as u16;
        Ok(lo | ((self.fetch()? as u16) << 8))
    }
    fn ax(&self) -> u16 {
        self.r[0]
    }
    fn set_ax(&mut self, v: u16) {
        self.r[0] = v;
    }
    fn set_flags(&mut self, v: u16) {
        self.zf = v == 0;
        self.sf = v & 0x8000 != 0;
    }

    #[cfg(test)]
    fn interrupt(&mut self, n: u8) -> Result<(), Error> {
        self.interrupt_with_io(
            n,
            &mut || Err(Error::InputTimeout),
            &mut |_| Ok(()),
            &mut |_| Ok(()),
        )
        .map(|_| ())
    }

    fn interrupt_with_io<FIn, FOut>(
        &mut self,
        n: u8,
        input: &mut FIn,
        output: &mut FOut,
        present: &mut impl FnMut(&[u8]) -> Result<(), Error>,
    ) -> Result<InterruptOutcome, Error>
    where
        FIn: FnMut() -> Result<Option<u8>, Error>,
        FOut: FnMut(u8) -> Result<(), Error>,
    {
        if n == 0x10 {
            if (self.r[0] >> 8) as u8 != 0 {
                return Err(Error::UnsupportedVideoFunction((self.r[0] >> 8) as u8));
            }
            let mode = self.r[0] as u8;
            match mode {
                0x03 | 0x13 => {
                    self.video_mode = mode;
                    if mode == 0x13 {
                        self.mode13_set_count = self.mode13_set_count.saturating_add(1);
                    }
                    return Ok(InterruptOutcome::Completed);
                }
                other => return Err(Error::UnsupportedVideoMode(other)),
            }
        }
        if n != 0x21 {
            return Err(Error::UnsupportedInterrupt(n));
        }
        match (self.r[0] >> 8) as u8 {
            0x09 => {
                self.ah09_calls += 1;
                let mut off = self.r[2];
                let mut scanned = 0;
                loop {
                    if scanned == MAX_OUTPUT {
                        return Err(Error::UnterminatedString);
                    }
                    let b = self.read_byte(self.ds, off)?;
                    if b == b'$' {
                        break;
                    }
                    if self.output_len == MAX_OUTPUT {
                        return Err(Error::OutputTooLarge);
                    }
                    self.output[self.output_len] = b;
                    self.output_len += 1;
                    output(b)?;
                    scanned += 1;
                    off = off.checked_add(1).ok_or(Error::UnterminatedString)?;
                }
                Ok(InterruptOutcome::Completed)
            }
            0x01 => {
                self.ah01_calls += 1;
                match input()? {
                    Some(byte) => {
                        self.operations = self.operations.saturating_add(1);
                        self.complete_input(byte, PendingInput::WithEcho, output)?;
                        Ok(InterruptOutcome::Completed)
                    }
                    None => {
                        self.pending_input = Some(PendingInput::WithEcho);
                        Ok(InterruptOutcome::WaitingForInput)
                    }
                }
            }
            0x02 => {
                self.ah02_calls += 1;
                let byte = self.r[2] as u8;
                self.append_output(byte)?;
                output(byte).map(|_| InterruptOutcome::Completed)
            }
            0x08 => {
                self.ah08_calls += 1;
                if let Some(bytes) = self.vga_memory() {
                    present(bytes)?;
                }
                match input()? {
                    Some(byte) => {
                        self.operations = self.operations.saturating_add(1);
                        self.complete_input(byte, PendingInput::WithoutEcho, output)?;
                        Ok(InterruptOutcome::Completed)
                    }
                    None => {
                        self.pending_input = Some(PendingInput::WithoutEcho);
                        Ok(InterruptOutcome::WaitingForInput)
                    }
                }
            }
            0x4c => {
                self.ah4c_calls += 1;
                self.exit_code = self.r[0] as u8;
                self.terminated = true;
                Ok(InterruptOutcome::Completed)
            }
            f => Err(Error::UnsupportedDosFunction(f)),
        }
    }

    fn complete_input<FOut>(
        &mut self,
        byte: u8,
        mode: PendingInput,
        output: &mut FOut,
    ) -> Result<(), Error>
    where
        FOut: FnMut(u8) -> Result<(), Error>,
    {
        self.input_char = Some(byte);
        match mode {
            PendingInput::WithEcho => {
                self.r[0] = (self.r[0] & 0xff00) | byte as u16;
                self.append_output(byte)?;
                output(byte)?;
            }
            PendingInput::WithoutEcho => self.r[0] = byte as u16,
        }
        Ok(())
    }

    fn start_ah09(&mut self) {
        self.ah09_calls += 1;
        self.pending_string = Some(PendingString {
            offset: self.r[2],
            scanned: 0,
        });
    }

    /// Consume at most one AH=09h scan/output step. The `$` terminator counts
    /// as a step so even unterminated input is bounded by `MAX_OUTPUT`.
    fn advance_ah09<FOut>(&mut self, output: &mut FOut) -> Result<bool, Error>
    where
        FOut: FnMut(u8) -> Result<(), Error>,
    {
        let Some(mut cursor) = self.pending_string else {
            return Ok(true);
        };
        if cursor.scanned as usize == MAX_OUTPUT {
            return Err(Error::UnterminatedString);
        }
        let byte = self.read_byte(self.ds, cursor.offset)?;
        if byte == b'$' {
            self.pending_string = None;
            return Ok(true);
        }
        if self.output_len == MAX_OUTPUT {
            return Err(Error::OutputTooLarge);
        }
        self.output[self.output_len] = byte;
        self.output_len += 1;
        output(byte)?;
        cursor.scanned += 1;
        cursor.offset = cursor
            .offset
            .checked_add(1)
            .ok_or(Error::UnterminatedString)?;
        self.pending_string = Some(cursor);
        Ok(false)
    }

    fn result_record(&self) -> ResultRecord {
        ResultRecord {
            output_len: self.output_len,
            exit_code: self.exit_code,
            instructions: self.instructions,
            operations: self.operations,
            ax: self.ax(),
            ah09_calls: self.ah09_calls,
            ah01_calls: self.ah01_calls,
            ah02_calls: self.ah02_calls,
            ah08_calls: self.ah08_calls,
            ah4c_calls: self.ah4c_calls,
            input_char: self.input_char,
            video_mode: self.video_mode,
            mode13_set_count: self.mode13_set_count,
            vga_write_count: self.vga_write_count,
        }
    }

    fn capture_failure_diagnostic(&mut self, error: Error) {
        let mut snapshot = FailureDiagnostic::empty();
        snapshot.instruction_cs = self.cs;
        snapshot.instruction_ip = self.last_instruction_ip;
        snapshot.instruction_count = self.instructions;
        snapshot.registers_ax_bx_cx_dx = [self.r[0], self.r[3], self.r[1], self.r[2]];
        let image_offset = self.last_instruction_ip.saturating_sub(0x0100) as usize;
        let available = self.loaded_len.saturating_sub(image_offset).min(8);
        if available != 0 {
            let start = Self::linear(PSP_SEGMENT, self.last_instruction_ip).unwrap_or(PSP_BASE);
            snapshot.instruction_bytes[..available]
                .copy_from_slice(&self.mem[start..start + available]);
            snapshot.instruction_bytes_len = available as u8;
        }
        match error {
            Error::UnsupportedOpcode(opcode) => snapshot.opcode = Some(opcode),
            Error::UnsupportedInterrupt(number) => snapshot.interrupt = Some(number),
            Error::UnsupportedDosFunction(function) => {
                snapshot.interrupt = Some(0x21);
                snapshot.dos_service = Some(function);
            }
            Error::UnsupportedVideoMode(_) | Error::UnsupportedVideoFunction(_) => {
                snapshot.interrupt = Some(0x10);
            }
            _ => {}
        }
        if snapshot.opcode.is_none() && matches!(error, Error::UnsupportedOpcode(_)) {
            snapshot.opcode = self.last_instruction_opcode;
        }
        self.failure_diagnostic = snapshot;
    }

    fn append_output(&mut self, byte: u8) -> Result<(), Error> {
        if self.output_len == MAX_OUTPUT {
            return Err(Error::OutputTooLarge);
        }
        self.output[self.output_len] = byte;
        self.output_len += 1;
        Ok(())
    }

    pub fn run(&mut self) -> Result<ResultRecord, Error> {
        self.run_with_io(|| Err(Error::InputTimeout), |_| Ok(()))
    }

    /// Execute the same bounded instruction stream while delegating DOS input
    /// and output to a temporary host adapter. Waiting in `input` does not
    /// increment the guest instruction count.
    pub fn run_with_io<FIn, FOut>(
        &mut self,
        input: FIn,
        output: FOut,
    ) -> Result<ResultRecord, Error>
    where
        FIn: FnMut() -> Result<u8, Error>,
        FOut: FnMut(u8) -> Result<(), Error>,
    {
        self.run_with_graphics_io(input, output, |_| Ok(()))
    }

    /// Execute DOS input/output while presenting the guest VGA aperture at
    /// keyboard wait points. The adapter receives only modeled guest video
    /// memory and cannot access the emulator's host memory directly.
    pub fn run_with_graphics_io<FIn, FOut, FPresent>(
        &mut self,
        mut input: FIn,
        mut output: FOut,
        mut present: FPresent,
    ) -> Result<ResultRecord, Error>
    where
        FIn: FnMut() -> Result<u8, Error>,
        FOut: FnMut(u8) -> Result<(), Error>,
        FPresent: FnMut(&[u8]) -> Result<(), Error>,
    {
        let mut option_input = || input().map(Some);
        loop {
            match self.execute_slice_with_graphics_io(
                u32::MAX,
                &mut option_input,
                &mut output,
                &mut present,
            ) {
                SliceOutcome::Terminated(record) => return Ok(record),
                SliceOutcome::Failed(error) => return Err(error),
                SliceOutcome::WaitingForInput => return Err(Error::InputTimeout),
                SliceOutcome::Yielded => {}
            }
        }
    }

    /// Execute at most `operation_allowance` guest or bounded host-equivalent
    /// operations. Input is requested only when the guest reaches AH=01h/AH=08h.
    pub fn execute_slice(&mut self, operation_allowance: u32, input: Option<u8>) -> SliceOutcome {
        let mut next_input = input;
        self.execute_slice_with_io(operation_allowance, || Ok(next_input.take()))
    }

    pub fn execute_slice_with_io<FIn>(
        &mut self,
        operation_allowance: u32,
        input: FIn,
    ) -> SliceOutcome
    where
        FIn: FnMut() -> Result<Option<u8>, Error>,
    {
        self.execute_slice_with_graphics_io(operation_allowance, input, |_| Ok(()), |_| Ok(()))
    }

    pub fn execute_slice_with_graphics_io<FIn, FOut, FPresent>(
        &mut self,
        operation_allowance: u32,
        mut input: FIn,
        mut output: FOut,
        mut present: FPresent,
    ) -> SliceOutcome
    where
        FIn: FnMut() -> Result<Option<u8>, Error>,
        FOut: FnMut(u8) -> Result<(), Error>,
        FPresent: FnMut(&[u8]) -> Result<(), Error>,
    {
        let outcome = match self.execute_slice_core(
            operation_allowance,
            &mut input,
            &mut output,
            &mut present,
        ) {
            Ok(SliceProgress::Yielded) => SliceOutcome::Yielded,
            Ok(SliceProgress::WaitingForInput) => SliceOutcome::WaitingForInput,
            Ok(SliceProgress::Terminated(record)) => SliceOutcome::Terminated(record),
            Err(error) => SliceOutcome::Failed(error),
        };
        if let SliceOutcome::Failed(error) = outcome {
            self.capture_failure_diagnostic(error);
        }
        outcome
    }

    fn execute_slice_core<FIn, FOut, FPresent>(
        &mut self,
        operation_allowance: u32,
        input: &mut FIn,
        output: &mut FOut,
        present: &mut FPresent,
    ) -> Result<SliceProgress, Error>
    where
        FIn: FnMut() -> Result<Option<u8>, Error>,
        FOut: FnMut(u8) -> Result<(), Error>,
        FPresent: FnMut(&[u8]) -> Result<(), Error>,
    {
        let mut slice_operations = 0;
        loop {
            if self.terminated {
                return Ok(SliceProgress::Terminated(self.result_record()));
            }
            if slice_operations >= operation_allowance {
                return Ok(SliceProgress::Yielded);
            }
            if let Some(mode) = self.pending_input {
                let Some(byte) = input()? else {
                    return Ok(SliceProgress::WaitingForInput);
                };
                self.complete_input(byte, mode, output)?;
                self.pending_input = None;
                slice_operations += 1;
                self.operations = self.operations.saturating_add(1);
                continue;
            }
            if self.pending_string.is_some() {
                self.advance_ah09(output)?;
                slice_operations += 1;
                self.operations = self.operations.saturating_add(1);
                continue;
            }
            if self.rep_stosb_pending {
                if self.instructions >= self.budget {
                    return Err(Error::InstructionBudget);
                }
                self.instructions += 1;
                slice_operations += 1;
                self.operations = self.operations.saturating_add(1);
                self.write_byte(self.es, self.r[7], self.r[0] as u8)?;
                self.r[7] = self.r[7].wrapping_add(1);
                self.r[1] -= 1;
                self.rep_stosb_pending = self.r[1] != 0;
                continue;
            }
            if self.instructions >= self.budget {
                return Err(Error::InstructionBudget);
            }
            self.instructions += 1;
            slice_operations += 1;
            self.operations = self.operations.saturating_add(1);
            self.last_instruction_ip = self.ip;
            self.last_instruction_opcode = None;
            let op = self.fetch()?;
            self.last_instruction_opcode = Some(op);
            match op {
                0xb8..=0xbf => {
                    let reg = (op - 0xb8) as usize;
                    let v = self.fetch16()?;
                    self.r[reg] = v;
                }
                0xb0..=0xb7 => {
                    let reg = (op - 0xb0) as usize;
                    let v = self.fetch()?;
                    let i = reg & 3;
                    if reg < 4 {
                        self.r[i] = (self.r[i] & 0xff00) | v as u16;
                    } else {
                        self.r[i] = (self.r[i] & 0x00ff) | ((v as u16) << 8);
                    }
                }
                0x40..=0x47 => {
                    let reg = (op - 0x40) as usize;
                    let old = self.r[reg];
                    let value = old.wrapping_add(1);
                    self.r[reg] = value;
                    self.zf = value == 0;
                    self.sf = value & 0x8000 != 0;
                    self.of = old == 0x7fff;
                }
                0x48..=0x4f => {
                    let reg = (op - 0x48) as usize;
                    let old = self.r[reg];
                    let value = old.wrapping_sub(1);
                    self.r[reg] = value;
                    self.zf = value == 0;
                    self.sf = value & 0x8000 != 0;
                    self.of = old == 0x8000;
                }
                0x01 | 0x89 | 0x8b => {
                    let modrm = self.fetch()?;
                    if modrm & 0xc0 != 0xc0 {
                        return Err(Error::UnsupportedOpcode(op));
                    }
                    let reg = ((modrm >> 3) & 7) as usize;
                    let rm = (modrm & 7) as usize;
                    if op == 0x01 {
                        let lhs = self.r[rm];
                        let rhs = self.r[reg];
                        let (value, carry) = lhs.overflowing_add(rhs);
                        self.r[rm] = value;
                        self.cf = carry;
                        self.of = ((!(lhs ^ rhs) & (lhs ^ value)) & 0x8000) != 0;
                        self.set_flags(value);
                    } else if op == 0x89 {
                        self.r[rm] = self.r[reg];
                    } else {
                        self.r[reg] = self.r[rm];
                    }
                }
                0x81 => {
                    let modrm = self.fetch()?;
                    if modrm != 0xc7 {
                        return Err(Error::UnsupportedOpcode(op));
                    }
                    let rhs = self.fetch16()?;
                    let lhs = self.r[7];
                    let (value, carry) = lhs.overflowing_add(rhs);
                    self.r[7] = value;
                    self.cf = carry;
                    self.of = ((!(lhs ^ rhs) & (lhs ^ value)) & 0x8000) != 0;
                    self.set_flags(value);
                }
                0x83 => {
                    let modrm = self.fetch()?;
                    let rhs = self.fetch()? as i8 as i16 as u16;
                    match modrm {
                        0xc7 => {
                            let lhs = self.r[7];
                            let (value, carry) = lhs.overflowing_add(rhs);
                            self.r[7] = value;
                            self.cf = carry;
                            self.of = ((!(lhs ^ rhs) & (lhs ^ value)) & 0x8000) != 0;
                            self.set_flags(value);
                        }
                        0xf8 => {
                            let lhs = self.ax();
                            let value = lhs.wrapping_sub(rhs);
                            self.cf = lhs < rhs;
                            self.of = (((lhs ^ rhs) & (lhs ^ value)) & 0x8000) != 0;
                            self.set_flags(value);
                        }
                        _ => return Err(Error::UnsupportedOpcode(op)),
                    }
                }
                0x05 => {
                    let rhs = self.fetch16()?;
                    let a = self.ax();
                    let (v, c) = a.overflowing_add(rhs);
                    self.set_ax(v);
                    self.cf = c;
                    self.of = ((!(a ^ rhs) & (a ^ v)) & 0x8000) != 0;
                    self.set_flags(v);
                }
                0x3d => {
                    let rhs = self.fetch16()?;
                    let a = self.ax();
                    let v = a.wrapping_sub(rhs);
                    self.cf = a < rhs;
                    self.of = (((a ^ rhs) & (a ^ v)) & 0x8000) != 0;
                    self.set_flags(v);
                }
                0x75 => {
                    let rel = self.fetch()? as i8;
                    if !self.zf {
                        self.ip = self
                            .ip
                            .checked_add_signed(rel as i16)
                            .ok_or(Error::FetchBounds)?;
                    }
                }
                0x74 => {
                    let rel = self.fetch()? as i8;
                    if self.zf {
                        self.ip = self
                            .ip
                            .checked_add_signed(rel as i16)
                            .ok_or(Error::FetchBounds)?;
                    }
                }
                0xeb => {
                    let rel = self.fetch()? as i8;
                    self.ip = self
                        .ip
                        .checked_add_signed(rel as i16)
                        .ok_or(Error::FetchBounds)?;
                }
                0xe9 => {
                    let rel = self.fetch16()? as i16;
                    self.ip = self.ip.checked_add_signed(rel).ok_or(Error::FetchBounds)?;
                }
                0xe2 => {
                    let rel = self.fetch()? as i8;
                    self.r[1] = self.r[1].wrapping_sub(1);
                    if self.r[1] != 0 {
                        self.ip = self
                            .ip
                            .checked_add_signed(rel as i16)
                            .ok_or(Error::FetchBounds)?;
                    }
                }
                0x90 => {}
                0x8e => {
                    let modrm = self.fetch()?;
                    if modrm & 0xc7 != 0xc0 {
                        return Err(Error::UnsupportedOpcode(op));
                    }
                    let reg = (modrm >> 3) & 3;
                    let seg = self.ax();
                    match reg {
                        0 => self.es = seg,
                        2 => self.ss = seg,
                        3 => self.ds = seg,
                        _ => return Err(Error::UnsupportedOpcode(op)),
                    }
                }
                0xa0 => {
                    let off = self.fetch16()?;
                    let v = self.read_byte(self.ds, off)?;
                    self.r[0] = (self.r[0] & 0xff00) | v as u16;
                }
                0xa1 => {
                    let off = self.fetch16()?;
                    let hi = off.checked_add(1).ok_or(Error::DataBounds)?;
                    self.r[0] = self.read_byte(self.ds, off)? as u16
                        | ((self.read_byte(self.ds, hi)? as u16) << 8);
                }
                0xa2 => {
                    let off = self.fetch16()?;
                    self.write_byte(self.ds, off, self.r[0] as u8)?;
                }
                0xa3 => {
                    let off = self.fetch16()?;
                    let hi = off.checked_add(1).ok_or(Error::DataBounds)?;
                    self.write_byte(self.ds, off, self.r[0] as u8)?;
                    self.write_byte(self.ds, hi, (self.r[0] >> 8) as u8)?;
                }
                0xaa => {
                    self.write_byte(self.es, self.r[7], self.r[0] as u8)?;
                    self.r[7] = self.r[7].wrapping_add(1);
                }
                0xf3 => {
                    let following = self.fetch()?;
                    if following != 0xaa {
                        return Err(Error::UnsupportedOpcode(op));
                    }
                    self.rep_stosb_pending = self.r[1] != 0;
                }
                0xcd => {
                    let n = self.fetch()?;
                    if n == 0x21 && (self.r[0] >> 8) as u8 == 0x09 {
                        self.start_ah09();
                    } else {
                        let operations_before_interrupt = self.operations;
                        let interrupt = self.interrupt_with_io(n, input, output, present)?;
                        slice_operations = slice_operations.saturating_add(
                            self.operations.saturating_sub(operations_before_interrupt),
                        );
                        if interrupt == InterruptOutcome::WaitingForInput {
                            return Ok(SliceProgress::WaitingForInput);
                        }
                    }
                }
                0x50..=0x57 => {
                    let reg = (op - 0x50) as usize;
                    let sp = self.r[4].checked_sub(2).ok_or(Error::StackBounds)?;
                    self.r[4] = sp;
                    let hi = sp.checked_add(1).ok_or(Error::StackBounds)?;
                    self.write_byte(self.ss, sp, self.r[reg] as u8)
                        .map_err(|_| Error::StackBounds)?;
                    self.write_byte(self.ss, hi, (self.r[reg] >> 8) as u8)
                        .map_err(|_| Error::StackBounds)?;
                }
                0x58..=0x5f => {
                    let reg = (op - 0x58) as usize;
                    let sp = self.r[4];
                    let hi = sp.checked_add(1).ok_or(Error::StackBounds)?;
                    self.r[reg] = self
                        .read_byte(self.ss, sp)
                        .map_err(|_| Error::StackBounds)? as u16
                        | ((self
                            .read_byte(self.ss, hi)
                            .map_err(|_| Error::StackBounds)? as u16)
                            << 8);
                    self.r[4] = sp.checked_add(2).ok_or(Error::StackBounds)?;
                }
                x => return Err(Error::UnsupportedOpcode(x)),
            }
        }
    }
}

impl Default for Machine {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::boxed::Box;

    fn machine() -> Box<Machine> {
        Box::new(Machine::new())
    }

    #[test]
    fn arithmetic_and_flags() {
        let mut m = machine();
        m.load_com(&[0xb8, 0xff, 0xff, 0x05, 1, 0, 0x0f]).unwrap();
        m.run().unwrap_err();
        assert!(m.zf);
        assert!(m.cf);
        assert_eq!(m.ax(), 0);
        let mut overflow = machine();
        overflow
            .load_com(&[0xb8, 0xff, 0x7f, 0x05, 1, 0, 0x0f])
            .unwrap();
        overflow.run().unwrap_err();
        assert!(overflow.of);
        assert!(overflow.sf);
        assert_eq!(overflow.ax(), 0x8000);
    }
    #[test]
    fn independently_assembled_dos_com_executes() {
        let mut m = machine();
        m.load_com(include_bytes!("../../specimens/retro-r5/hello.com"))
            .unwrap();
        let r = m.run().unwrap();
        assert_eq!(&m.output[..r.output_len], b"Hello from ProtoOS DOS\r\n");
        assert_eq!(r.exit_code, 42);
        assert_eq!(m.ax(), 0x4c2a);
        assert_eq!(r.instructions, 9);
    }
    #[test]
    fn rejects_bad_inputs_and_services() {
        let mut m = machine();
        assert_eq!(m.load_com(&[]), Err(Error::Empty));
        m.load_com(&[0xcd, 0x20]).unwrap();
        assert_eq!(m.run(), Err(Error::UnsupportedInterrupt(0x20)));
    }
    #[test]
    fn rejects_unsupported_dos_function() {
        let mut m = machine();
        m.load_com(&[0xb4, 0xff, 0xcd, 0x21]).unwrap();
        assert_eq!(m.run(), Err(Error::UnsupportedDosFunction(0xff)));
    }
    #[test]
    fn rejects_opcode() {
        let mut m = machine();
        m.load_com(&[0x0f]).unwrap();
        assert_eq!(m.run(), Err(Error::UnsupportedOpcode(0x0f)));
    }

    #[test]
    fn ah01_returns_and_echoes_actual_host_input_without_spending_guest_budget() {
        let mut m = machine();
        m.load_com(&[0xb4, 0x01, 0xcd, 0x21, 0xb4, 0x4c, 0xcd, 0x21])
            .unwrap();
        let mut echoed = std::vec::Vec::new();
        let result = m
            .run_with_io(
                || Ok(b'Q'),
                |byte| {
                    echoed.push(byte);
                    Ok(())
                },
            )
            .unwrap();
        assert_eq!(result.instructions, 4);
        assert_eq!(result.ah01_calls, 1);
        assert_eq!(result.exit_code, b'Q');
        assert_eq!(m.ax() & 0xff, b'Q' as u16);
        assert_eq!(&m.output[..result.output_len], b"Q");
        assert_eq!(echoed, b"Q");
    }

    #[test]
    fn ah02_writes_dl_and_input_timeout_is_bounded_error() {
        let mut m = machine();
        m.load_com(&[0xb2, b'Z', 0xb4, 0x02, 0xcd, 0x21, 0xb4, 0x01, 0xcd, 0x21])
            .unwrap();
        let mut echoed = std::vec::Vec::new();
        assert_eq!(
            m.run_with_io(
                || Err(Error::InputTimeout),
                |byte| {
                    echoed.push(byte);
                    Ok(())
                }
            ),
            Err(Error::InputTimeout)
        );
        assert_eq!(echoed, b"Z");
        assert_eq!(&m.output[..m.output_len], b"Z");
        assert_eq!(m.ah02_calls, 1);
        assert_eq!(m.ah01_calls, 1);
        assert_eq!(m.instructions, 5);
    }

    #[test]
    fn interactive_r6_com_uses_actual_host_input_for_echo_and_output() {
        let mut m = machine();
        m.load_com(include_bytes!("../../specimens/retro-r6/interactive.com"))
            .unwrap();
        let result = m.run_with_io(|| Ok(b'A'), |_| Ok(())).unwrap();
        assert_eq!(result.input_char, Some(b'A'));
        assert_eq!(result.exit_code, 0);
        assert_eq!(result.ah09_calls, 2);
        assert_eq!(result.ah01_calls, 1);
        assert_eq!(result.ah02_calls, 5);
        assert_eq!(
            &m.output[..result.output_len],
            b"Press a key: A\r\nYou pressed: A\r\n"
        );
    }

    #[test]
    fn ah01_suspends_without_recounting_and_resumes_like_synchronous_run() {
        let fixture = include_bytes!("../../specimens/retro-r6/interactive.com");
        let mut incremental = machine();
        incremental.load_com(fixture).unwrap();

        assert_eq!(
            incremental.execute_slice(32, None),
            SliceOutcome::WaitingForInput
        );
        let waiting_instructions = incremental.instruction_count();
        let waiting_calls = incremental.ah01_calls;
        let waiting_output = incremental.output_len();
        assert_eq!(waiting_calls, 1);
        assert_eq!(&incremental.output[..waiting_output], b"Press a key: ");

        for _ in 0..5 {
            assert_eq!(
                incremental.execute_slice(32, None),
                SliceOutcome::WaitingForInput
            );
            assert_eq!(incremental.instruction_count(), waiting_instructions);
            assert_eq!(incremental.ah01_calls, waiting_calls);
            assert_eq!(incremental.output_len(), waiting_output);
        }

        let mut outcome = incremental.execute_slice(32, Some(b'A'));
        while outcome == SliceOutcome::Yielded {
            outcome = incremental.execute_slice(32, None);
        }
        let SliceOutcome::Terminated(incremental_result) = outcome else {
            panic!("interactive specimen did not terminate: {outcome:?}");
        };

        let mut synchronous = machine();
        synchronous.load_com(fixture).unwrap();
        let synchronous_result = synchronous.run_with_io(|| Ok(b'A'), |_| Ok(())).unwrap();
        assert_eq!(incremental_result, synchronous_result);
        assert_eq!(incremental.r, synchronous.r);
        assert_eq!(incremental.ip, synchronous.ip);
        assert_eq!(incremental.cf, synchronous.cf);
        assert_eq!(incremental.zf, synchronous.zf);
        assert_eq!(incremental.sf, synchronous.sf);
        assert_eq!(incremental.of, synchronous.of);
        assert_eq!(incremental.mem, synchronous.mem);
        assert_eq!(
            &incremental.output[..incremental.output_len],
            b"Press a key: A\r\nYou pressed: A\r\n"
        );
    }

    #[test]
    fn ah08_suspends_and_resumes_without_echo() {
        let mut m = machine();
        m.load_com(&[0xb4, 0x08, 0xcd, 0x21, 0xb8, 0, 0x4c, 0xcd, 0x21])
            .unwrap();
        assert_eq!(m.execute_slice(8, None), SliceOutcome::WaitingForInput);
        assert_eq!(m.instruction_count(), 2);
        assert_eq!(m.ah08_calls, 1);
        assert_eq!(m.output_len(), 0);
        assert_eq!(m.execute_slice(8, None), SliceOutcome::WaitingForInput);
        assert_eq!(m.instruction_count(), 2);
        assert_eq!(m.ah08_calls, 1);
        let SliceOutcome::Terminated(result) = m.execute_slice(8, Some(b'Z')) else {
            panic!("AH=08h program did not terminate");
        };
        assert_eq!(result.input_char, Some(b'Z'));
        assert_eq!(result.ah08_calls, 1);
        assert_eq!(result.exit_code, 0);
        assert_eq!(result.output_len, 0);
    }

    #[test]
    fn ah09_and_rep_stosb_resume_within_slice_allowance() {
        let mut text_program = machine();
        let mut program = std::vec![
            0xba, 0x0c, 0x01, 0xb4, 0x09, 0xcd, 0x21, 0xb8, 0, 0x4c, 0xcd, 0x21,
        ];
        program.extend_from_slice(&[b'x'; 40]);
        program.push(b'$');
        text_program.load_com(&program).unwrap();
        assert_eq!(text_program.execute_slice(4, None), SliceOutcome::Yielded);
        assert_eq!(text_program.output_len(), 1);
        while text_program.execute_slice(4, None) == SliceOutcome::Yielded {}
        assert_eq!(
            &text_program.output[..text_program.output_len()],
            &[b'x'; 40]
        );
        assert!(text_program.terminated);

        let mut rep = machine();
        rep.load_com(&[
            0xb9, 5, 0, // mov cx,5
            0xb8, b'R', 0, // mov ax,'R'
            0xbf, 0, 2, // mov di,0200h
            0xf3, 0xaa, // rep stosb
            0xb8, 0, 0x4c, 0xcd, 0x21,
        ])
        .unwrap();
        assert_eq!(rep.execute_slice(4, None), SliceOutcome::Yielded);
        assert_eq!(rep.instruction_count(), 4);
        assert_eq!(rep.execute_slice(2, None), SliceOutcome::Yielded);
        assert_eq!(rep.instruction_count(), 6);
        assert_eq!(rep.r[7], 0x0202);
        assert_eq!(rep.r[1], 3);
        while rep.execute_slice(2, None) == SliceOutcome::Yielded {}
        assert_eq!(&rep.mem[PSP_BASE + 0x200..PSP_BASE + 0x205], b"RRRRR");
        assert!(rep.terminated);
    }

    #[test]
    fn total_budget_is_cumulative_across_slices() {
        let mut m = machine();
        m.set_budget(5);
        m.load_com(&[0xeb, 0xfe]).unwrap();
        assert_eq!(m.execute_slice(2, None), SliceOutcome::Yielded);
        assert_eq!(m.instruction_count(), 2);
        assert_eq!(m.execute_slice(2, None), SliceOutcome::Yielded);
        assert_eq!(m.instruction_count(), 4);
        assert_eq!(
            m.execute_slice(2, None),
            SliceOutcome::Failed(Error::InstructionBudget)
        );
        assert_eq!(m.instruction_count(), 5);
    }

    #[test]
    fn r7_com_writes_guest_vga_memory_and_redraws_on_repeated_input() {
        let mut m = machine();
        m.set_budget(250_000);
        m.load_com(include_bytes!("../../specimens/retro-r7/graphics.com"))
            .unwrap();
        let mut keys = [b'd', b'd', b'd', b'd', b's', b's', 0x1b].into_iter();
        let mut frames = std::vec::Vec::new();
        let result = m
            .run_with_graphics_io(
                || {
                    Ok(keys
                        .next()
                        .expect("specimen requests the seven scripted keys"))
                },
                |_| Ok(()),
                |vga| {
                    let mut min_x = 320usize;
                    let mut min_y = 200usize;
                    let mut count = 0usize;
                    for (index, pixel) in vga[..VGA_VISIBLE_BYTES].iter().enumerate() {
                        if *pixel == 12 {
                            min_x = min_x.min(index % 320);
                            min_y = min_y.min(index / 320);
                            count += 1;
                        }
                    }
                    assert_eq!(count, 256);
                    frames.push((min_x, min_y, vga[VGA_MEMORY_SIZE - 1]));
                    Ok(())
                },
            )
            .unwrap();
        assert_eq!(result.video_mode, 0x03);
        assert_eq!(result.mode13_set_count, 1);
        assert_eq!(result.exit_code, 0);
        assert_eq!(result.input_char, Some(0x1b));
        assert_eq!(result.ah08_calls, 7);
        assert_eq!(result.vga_write_count, 64_000 + 256 + 6 * 512);
        assert_eq!(frames.len(), 7);
        assert_eq!(frames[0].0, 152);
        assert_eq!(frames[0].1, 92);
        assert_eq!(frames[4].0, 156);
        assert_eq!(frames[5].1, 93);
        assert_eq!(frames[6].1, 94);
    }

    #[test]
    fn rejects_unsupported_vga_mode_from_assembled_com() {
        let mut m = machine();
        m.load_com(include_bytes!("../../specimens/retro-r7/invalid-mode.com"))
            .unwrap();
        assert_eq!(m.run(), Err(Error::UnsupportedVideoMode(0x12)));
        assert_eq!(m.video_mode(), 0x03);
    }

    #[test]
    fn rep_stosb_rejects_out_of_model_memory() {
        let mut m = machine();
        m.load_com(&[
            0xb8, 0xff, 0xff, 0x8e, 0xc0, // mov ax,ffff / mov es,ax
            0xbf, 0xff, 0xff, // mov di,ffff
            0xb9, 1, 0, // mov cx,1
            0xf3, 0xaa, // rep stosb
        ])
        .unwrap();
        assert_eq!(m.run(), Err(Error::DataBounds));
    }

    #[test]
    fn instruction_budget_stops_loop() {
        let mut m = machine();
        m.set_budget(5);
        m.load_com(&[0xeb, 0xfe]).unwrap();
        assert_eq!(m.run(), Err(Error::InstructionBudget));
    }
    #[test]
    fn register_high_byte_stack_and_direct_memory() {
        let mut m = machine();
        m.load_com(&[
            0xb8, 0x34, 0x12, 0xb4, 0x56, 0x50, 0xb8, 0, 0, 0x58, 0xa3, 0, 2, 0xa1, 0, 2, 0x0f,
        ])
        .unwrap();
        assert_eq!(m.run(), Err(Error::UnsupportedOpcode(0x0f)));
        assert_eq!(m.ax(), 0x5634);
        assert_eq!(m.r[4], 0xfffe);
        assert_eq!(m.read_byte(PSP_SEGMENT, 0x200), Ok(0x34));
        assert_eq!(m.read_byte(PSP_SEGMENT, 0x201), Ok(0x56));
    }
    #[test]
    fn rejects_instruction_fetch_outside_segment_window() {
        let mut m = machine();
        m.load_com(&[0x90]).unwrap();
        m.cs = 0xffff;
        m.ip = 0xffff;
        assert_eq!(m.run(), Err(Error::FetchBounds));
    }
    #[test]
    fn segment_translation_and_bounds() {
        let m = machine();
        assert_eq!(m.read_byte(PSP_SEGMENT, 0x100), Ok(0));
        assert_eq!(m.read_byte(0xffff, 0xffff), Err(Error::DataBounds));
    }
    #[test]
    fn unterminated_string_is_bounded() {
        let mut m = machine();
        m.mem[PSP_BASE + 0x200..PSP_BASE + 0x200 + MAX_OUTPUT].fill(b'x');
        m.r[0] = 0x0900;
        m.r[2] = 0x200;
        assert_eq!(m.interrupt(0x21), Err(Error::UnterminatedString));
    }

    #[test]
    fn conditional_branches_take_and_skip_using_zero_flag() {
        let mut taken = machine();
        // AX=0; CMP AX,0; JZ over MOV AL,1; MOV AL,42; stop at unsupported opcode.
        taken
            .load_com(&[0xb8, 0, 0, 0x3d, 0, 0, 0x74, 2, 0xb0, 1, 0xb0, 42, 0x0f])
            .unwrap();
        assert_eq!(taken.run(), Err(Error::UnsupportedOpcode(0x0f)));
        assert_eq!(taken.r[0] as u8, 42);

        let mut skipped = machine();
        // AX=1; CMP AX,0; JZ skips MOV AL,1; MOV AL,42 is still reached.
        skipped
            .load_com(&[0xb8, 1, 0, 0x3d, 0, 0, 0x74, 2, 0xb0, 1, 0xb0, 42, 0x0f])
            .unwrap();
        assert_eq!(skipped.run(), Err(Error::UnsupportedOpcode(0x0f)));
        assert_eq!(skipped.r[0] as u8, 42);
    }

    #[test]
    fn segment_register_selects_real_mode_physical_address() {
        let mut m = machine();
        m.mem[0x2_0000] = 0x7b;
        m.load_com(&[0xb8, 0x00, 0x20, 0x8e, 0xd8, 0xa0, 0x00, 0x00, 0x0f])
            .unwrap();
        assert_eq!(m.run(), Err(Error::UnsupportedOpcode(0x0f)));
        assert_eq!(m.r[0] as u8, 0x7b);
    }

    #[test]
    fn truncated_instruction_cannot_fetch_zero_filled_memory() {
        let mut m = machine();
        m.load_com(&[0xb8]).unwrap();
        assert_eq!(m.run(), Err(Error::Truncated));
    }

    #[test]
    fn rejects_addresses_above_one_megabyte_without_a20_wrap() {
        let m = machine();
        assert_eq!(m.read_byte(0xffff, 0x0010), Err(Error::DataBounds));
    }
}
