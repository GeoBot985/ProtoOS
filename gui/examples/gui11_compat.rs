use protoos_dos16::{Error, Machine, SliceOutcome};
use protoos_gui::dos_catalog::{CATALOG, ExecutionProfile, ExpectedResult};
use std::env;

fn quote(bytes: &[u8]) -> String {
    let mut result = String::from("\"");
    for &byte in bytes {
        match byte {
            b'"' => result.push_str("\\\""),
            b'\\' => result.push_str("\\\\"),
            b'\n' => result.push_str("\\n"),
            b'\r' => result.push_str("\\r"),
            b'\t' => result.push_str("\\t"),
            0x20..=0x7e => result.push(byte as char),
            _ => result.push_str(&format!("\\u{:04x}", byte)),
        }
    }
    result.push('"');
    result
}

fn fnv1a(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf29ce484222325u64, |hash, byte| {
        (hash ^ *byte as u64).wrapping_mul(0x100000001b3)
    })
}

fn main() {
    std::thread::Builder::new()
        .stack_size(8 * 1024 * 1024)
        .spawn(run)
        .expect("create bounded DOS runner thread")
        .join()
        .expect("DOS runner thread panicked");
}

fn run() {
    let source_commit = env::args().nth(1).unwrap_or_else(|| "UNCOMMITTED".into());
    let mut results = Vec::new();
    for specimen in &CATALOG {
        let mut machine = Machine::new();
        machine.set_budget(specimen.total_budget);
        let mut input_at = 0usize;
        let mut accepted_input = 0u32;
        let mut frames = Vec::new();
        let mut terminal = "ERROR";
        let mut termination_reason = "LOAD_ERROR";
        let mut failure: Option<Error> = None;
        if let Err(error) = machine.load_com(specimen.bytes) {
            failure = Some(error);
        } else if !machine.verify_loaded_com(specimen.bytes) {
            failure = Some(Error::Truncated);
        } else {
            for _ in 0..(specimen.total_budget / specimen.slice_budget + 32) {
                match machine.execute_slice_with_graphics_io(
                    specimen.slice_budget,
                    || {
                        let next = specimen.input_script.get(input_at).copied();
                        if next.is_some() {
                            input_at += 1;
                            accepted_input += 1;
                        }
                        Ok(next)
                    },
                    |_| Ok(()),
                    |frame| {
                        frames.push(fnv1a(&frame[..frame.len().min(64_000)]));
                        Ok(())
                    },
                ) {
                    SliceOutcome::Yielded => {}
                    SliceOutcome::WaitingForInput => {
                        terminal = "WAITING_FOR_INPUT";
                        termination_reason = "INPUT_SCRIPT_EXHAUSTED";
                        break;
                    }
                    SliceOutcome::Terminated(record) => {
                        terminal = "TERMINATED";
                        termination_reason = "DOS_INT21_AH4C";
                        let _ = record;
                        break;
                    }
                    SliceOutcome::Failed(error) => {
                        failure = Some(error);
                        match error {
                            Error::UnsupportedOpcode(_) => {
                                terminal = "UNSUPPORTED_OPCODE";
                                termination_reason = "UNSUPPORTED_OPCODE";
                            }
                            Error::UnsupportedInterrupt(_) => {
                                terminal = "UNSUPPORTED_INTERRUPT";
                                termination_reason = "UNSUPPORTED_INTERRUPT";
                            }
                            Error::UnsupportedDosFunction(_)
                            | Error::UnsupportedVideoFunction(_) => {
                                terminal = "UNSUPPORTED_DOS_SERVICE";
                                termination_reason = "UNSUPPORTED_DOS_SERVICE";
                            }
                            Error::InstructionBudget => {
                                terminal = "BUDGET_EXCEEDED";
                                termination_reason = "INSTRUCTION_BUDGET";
                            }
                            _ => {
                                terminal = "ERROR";
                                termination_reason = "INTERPRETER_ERROR";
                            }
                        }
                        break;
                    }
                }
            }
        }
        let diagnostic = machine.failure_diagnostic();
        let output = &machine.output[..machine.output_len()];
        let expectation_result = match specimen.expected {
            ExpectedResult::ExitAndOutput {
                code,
                output: expected,
            }
            | ExpectedResult::InteractiveText {
                code,
                output: expected,
                ..
            } => {
                if terminal == "TERMINATED"
                    && machine.exit_code() == Some(code)
                    && output == expected
                {
                    "PASS"
                } else {
                    "MISMATCH"
                }
            }
            ExpectedResult::Graphics {
                code,
                initial_fnv1a64,
            } => {
                if terminal == "TERMINATED"
                    && machine.exit_code() == Some(code)
                    && frames.first().copied() == Some(initial_fnv1a64)
                {
                    "PASS"
                } else {
                    "MISMATCH"
                }
            }
            ExpectedResult::UnsupportedOpcode(expected) => {
                if failure == Some(Error::UnsupportedOpcode(expected))
                    && diagnostic.opcode == Some(expected)
                {
                    "EXPECTED_FAILURE"
                } else {
                    "MISMATCH"
                }
            }
            ExpectedResult::UnsupportedDosService(expected) => {
                if failure == Some(Error::UnsupportedDosFunction(expected))
                    && diagnostic.interrupt == Some(0x21)
                    && diagnostic.dos_service == Some(expected)
                {
                    "EXPECTED_FAILURE"
                } else {
                    "MISMATCH"
                }
            }
            ExpectedResult::InstructionBudget => {
                if failure == Some(Error::InstructionBudget) {
                    "EXPECTED_FAILURE"
                } else {
                    "MISMATCH"
                }
            }
        };
        let bytes = diagnostic.instruction_bytes[..diagnostic.instruction_bytes_len as usize]
            .iter()
            .map(|byte| format!("{:02x}", byte))
            .collect::<String>();
        let frame_hash = frames
            .first()
            .map(|value| format!("{:016x}", value))
            .unwrap_or_default();
        let expected_input = quote(specimen.input_script);
        let observed_error = failure
            .map(|error| format!("{:?}", error))
            .unwrap_or_default();
        let profile = match specimen.profile {
            ExecutionProfile::Text => "text",
            ExecutionProfile::Graphics => "graphics",
            ExecutionProfile::Negative => "negative",
        };
        let exit_code = if terminal == "TERMINATED" {
            machine.exit_code().unwrap_or(0).to_string()
        } else {
            "null".into()
        };
        let instruction_count = machine.instruction_count();
        let operation_count = machine.operation_count();
        let video_mode = machine.video_mode();
        let vga_write_count = machine.vga_write_count();
        let output_length = output.len();
        let output_hash = fnv1a(output);
        let output_json = quote(output);
        let frame_hash_json = if frame_hash.is_empty() {
            "null".into()
        } else {
            quote(frame_hash.as_bytes())
        };
        let frame_copies = frames.len();
        let observed_error_json = quote(observed_error.as_bytes());

        machine.reset();
        let local_machine_reset = machine.instruction_count() == 0
            && machine.output_len() == 0
            && machine.exit_code().is_none();
        results.push(format!(
            "{{\"specimen_id\":{},\"specimen_sha256\":{},\"source_commit\":{},\"execution_profile\":{},\"observed_outcome\":{},\"expectation_result\":{},\"termination_reason\":{},\"exit_code\":{},\"instruction_count\":{},\"operation_count\":{},\"last_supported_instruction\":null,\"failure_opcode\":{},\"failure_interrupt\":{},\"failure_dos_service\":{},\"failure_cs\":{},\"failure_ip\":{},\"failure_instruction_bytes_hex\":{},\"failure_registers_ax_bx_cx_dx\":[{},{},{},{}],\"available_instruction_bytes\":{},\"video_mode\":{},\"vga_write_count\":{},\"output_length\":{},\"output_hash_fnv1a64\":\"{:016x}\",\"output_utf8\":{},\"frame_hash_fnv1a64\":{},\"frame_copies\":{},\"accepted_input\":{},\"rejected_input\":0,\"input_script\":{},\"local_machine_reset\":{},\"shared_workspace_release\":\"UNAVAILABLE_HOST_LOCAL_MACHINE\",\"error\":{}}}",
            quote(specimen.id.as_bytes()), quote(specimen.sha256.as_bytes()), quote(source_commit.as_bytes()), quote(profile.as_bytes()), quote(terminal.as_bytes()), quote(expectation_result.as_bytes()), quote(termination_reason.as_bytes()),
            exit_code,
            instruction_count, operation_count,
            diagnostic.opcode.map(|v| v.to_string()).unwrap_or_else(|| "null".into()),
            diagnostic.interrupt.map(|v| v.to_string()).unwrap_or_else(|| "null".into()),
            diagnostic.dos_service.map(|v| v.to_string()).unwrap_or_else(|| "null".into()),
            if failure.is_some() { diagnostic.instruction_cs.to_string() } else { "null".into() },
            if failure.is_some() { diagnostic.instruction_ip.to_string() } else { "null".into() },
            quote(bytes.as_bytes()), diagnostic.registers_ax_bx_cx_dx[0], diagnostic.registers_ax_bx_cx_dx[1], diagnostic.registers_ax_bx_cx_dx[2], diagnostic.registers_ax_bx_cx_dx[3],
            diagnostic.instruction_bytes_len, video_mode, vga_write_count, output_length, output_hash, output_json,
            frame_hash_json, frame_copies, accepted_input, expected_input, local_machine_reset, observed_error_json
        ));
    }
    println!(
        "{{\"schema\":\"protoos-dos-compat-results-v1\",\"source_commit\":{},\"specimens\":[{}]}}",
        quote(source_commit.as_bytes()),
        results.join(",")
    );
}
