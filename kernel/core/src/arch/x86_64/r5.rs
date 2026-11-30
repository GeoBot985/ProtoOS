//! Private DOS .COM feasibility runtime. This is not a permanent DOS ABI.
use protoos_dos16::{Error, Machine, PSP_BASE};

static mut MACHINE: Machine = Machine::new();

pub fn run(_kernel_root: u64) -> ! {
    crate::serial::line("R5|START");
    let before = super::memory::counts();
    let payload = match unsafe { super::m04::read_r3_payload() } {
        Ok(bytes) if !bytes.is_empty() => bytes,
        _ => reject("INPUT_REJECTED", before),
    };
    let machine = unsafe { &mut *core::ptr::addr_of_mut!(MACHINE) };
    if let Err(error) = machine.load_com(payload) {
        report_error(error, machine, before);
    }
    if !machine.verify_loaded_com(payload) {
        reject("LOADED_BYTES_MISMATCH", before);
    }
    crate::serial::line("R5|DOS|LOAD|MATCH|PASS");
    crate::serial::hex("R5|DOS|BYTES|", payload.len() as u64);
    crate::serial::hex("R5|DOS|ENTRY|", 0x100);
    crate::serial::hex("R5|DOS|PSP_SEGMENT|", protoos_dos16::PSP_SEGMENT as u64);
    crate::serial::hex("R5|DOS|PSP_PHYSICAL|", PSP_BASE as u64);
    crate::serial::hex(
        "R5|DOS|RUNTIME_MEMORY_BYTES|",
        core::mem::size_of::<Machine>() as u64,
    );
    match machine.run() {
        Ok(result) => {
            let text = match core::str::from_utf8(&machine.output[..result.output_len]) {
                Ok(text) => text,
                Err(_) => reject("OUTPUT_NOT_UTF8", before),
            };
            crate::serial::line("R5|DOS|OUTPUT|BEGIN");
            crate::serial::line(text);
            crate::serial::line("R5|DOS|OUTPUT|END");
            crate::serial::hex("R5|DOS|EXIT|", result.exit_code as u64);
            crate::serial::hex("R5|DOS|INSTRUCTIONS|", result.instructions as u64);
            crate::serial::hex("R5|DOS|AX|", result.ax as u64);
            crate::serial::hex("R5|DOS|INT21|AH09|COUNT|", result.ah09_calls as u64);
            crate::serial::hex("R5|DOS|INT21|AH4C|COUNT|", result.ah4c_calls as u64);
            if result.exit_code != 42
                || &machine.output[..result.output_len] != b"Hello from ProtoOS DOS\r\n"
                || result.instructions == 0
                || result.ah09_calls != 1
                || result.ah4c_calls != 1
            {
                reject("SPECIMEN_RESULT", before);
            }
            if super::memory::counts() != before {
                reject("RESOURCE_LEAK", before);
            }
            crate::serial::line("R5|DOS|RETURNED_TO_PROTOOS|PASS");
            crate::serial::line("R5|RESOURCE|CLEAN|PASS");
            crate::serial::line("R5|SCENARIO|PASS");
            crate::exit_qemu(0x10)
        }
        Err(error) => report_error(error, machine, before),
    }
}

fn report_error(error: Error, machine: &Machine, before: (usize, usize, usize)) -> ! {
    let (name, code) = match error {
        Error::Empty => ("EMPTY", 1),
        Error::TooLarge => ("TOO_LARGE", 2),
        Error::Truncated => ("TRUNCATED", 3),
        Error::BadEntry => ("BAD_ENTRY", 4),
        Error::FetchBounds => ("FETCH_BOUNDS", 5),
        Error::DataBounds => ("DATA_BOUNDS", 6),
        Error::StackBounds => ("STACK_BOUNDS", 7),
        Error::UnsupportedOpcode(_) => ("OPCODE", 8),
        Error::OutputTooLarge => ("OUTPUT_TOO_LARGE", 14),
        Error::UnsupportedInterrupt(_) => ("INTERRUPT", 9),
        Error::UnsupportedDosFunction(_) => ("DOS_FUNCTION", 10),
        Error::UnterminatedString => ("UNTERMINATED_STRING", 11),
        Error::InstructionBudget => ("INSTRUCTION_BUDGET", 12),
        Error::MissingTermination => ("MISSING_TERMINATION", 13),
        Error::InputTimeout => ("INPUT_TIMEOUT", 15),
        Error::UnsupportedInput(_) => ("UNSUPPORTED_INPUT", 16),
        Error::UnsupportedVideoMode(_) => ("VIDEO_MODE", 17),
        Error::UnsupportedVideoFunction(_) => ("VIDEO_FUNCTION", 18),
        Error::GraphicsPresentation => ("GRAPHICS_PRESENTATION", 19),
    };
    crate::serial::line("R5|DOS|REJECT|BEGIN");
    crate::serial::line(name);
    crate::serial::hex("R5|DOS|ERROR|", code);
    crate::serial::hex("R5|DOS|INSTRUCTIONS|", machine.instruction_count() as u64);
    crate::serial::line("R5|DOS|SUCCESS_MARKER|ABSENT");
    report_resource_cleanup(before);
    crate::serial::line("R5|SCENARIO|REJECT|PASS");
    crate::exit_qemu(0x11)
}

fn reject(reason: &str, before: (usize, usize, usize)) -> ! {
    crate::serial::line("R5|DOS|REJECT|BEGIN");
    crate::serial::line(reason);
    crate::serial::line("R5|DOS|SUCCESS_MARKER|ABSENT");
    report_resource_cleanup(before);
    crate::serial::line("R5|SCENARIO|REJECT|PASS");
    crate::exit_qemu(0x11)
}

fn report_resource_cleanup(before: (usize, usize, usize)) {
    if super::memory::counts() == before {
        crate::serial::line("R5|RESOURCE|CLEAN|PASS");
    } else {
        crate::serial::line("R5|RESOURCE|CLEAN|FAIL");
    }
}
