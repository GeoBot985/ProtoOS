#![no_std]

//! Pure, bounded GUI-20 instruction semantics. This crate performs no I/O,
//! pointer access, exception handling, or architecture-specific operations.

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Instruction {
    Cli,
    Sti,
    OutImmAl(u8),
    OutDxAl,
    InAlImm(u8),
    InAlDx,
    Outsb,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DecodeError {
    Truncated,
    Unsupported,
}

pub fn decode(bytes: &[u8]) -> Result<(Instruction, usize), DecodeError> {
    let opcode = *bytes.first().ok_or(DecodeError::Truncated)?;
    let (instruction, length) = match opcode {
        0xfa => (Instruction::Cli, 1),
        0xfb => (Instruction::Sti, 1),
        0xee => (Instruction::OutDxAl, 1),
        0xec => (Instruction::InAlDx, 1),
        0x6e => (Instruction::Outsb, 1),
        0xe6 | 0xe4 => {
            if bytes.len() < 2 {
                return Err(DecodeError::Truncated);
            }
            (
                if opcode == 0xe6 {
                    Instruction::OutImmAl(bytes[1])
                } else {
                    Instruction::InAlImm(bytes[1])
                },
                2,
            )
        }
        _ => return Err(DecodeError::Unsupported),
    };
    Ok((instruction, length))
}

pub const OUTPUT_PORT: u16 = 0x00e0;
pub const INPUT_PORT: u16 = 0x00e1;
pub const OUTPUT_CAPACITY: usize = 32;
pub const MEDIATION_BUDGET: u8 = 64;
pub const INPUT_BYTE: u8 = 0x5a;

/// Check that a nonempty address span lies wholly within an owned region.
pub const fn contains_span(region_start: u32, region_len: u32, address: u32, len: u32) -> bool {
    if len == 0 {
        return false;
    }
    let Some(region_end) = region_start.checked_add(region_len) else {
        return false;
    };
    let Some(access_end) = address.checked_add(len) else {
        return false;
    };
    address >= region_start && access_end <= region_end
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Reject {
    UnauthorizedPort,
    OutputFull,
    DirectionFlagSet,
    MissingSource,
    BudgetExhausted,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Registers {
    pub eax: u32,
    pub edx: u32,
    pub esi: u32,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct VirtualDevice {
    output: [u8; OUTPUT_CAPACITY],
    output_len: u8,
}

impl VirtualDevice {
    pub const fn new() -> Self {
        Self {
            output: [0; OUTPUT_CAPACITY],
            output_len: 0,
        }
    }

    pub fn output(&self) -> &[u8] {
        &self.output[..self.output_len as usize]
    }

    fn append(&mut self, byte: u8) -> Result<(), Reject> {
        let index = self.output_len as usize;
        if index == OUTPUT_CAPACITY {
            return Err(Reject::OutputFull);
        }
        self.output[index] = byte;
        self.output_len += 1;
        Ok(())
    }
}

impl Default for VirtualDevice {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct State {
    pub virtual_if: bool,
    pub device: VirtualDevice,
    pub successful: u8,
    pub rejected: u8,
}

impl State {
    pub const fn new() -> Self {
        Self {
            virtual_if: false,
            device: VirtualDevice::new(),
            successful: 0,
            rejected: 0,
        }
    }

    /// Apply one decoded operation atomically with respect to all modeled
    /// state. The caller performs ownership-checked source-byte reads.
    pub fn apply(
        &mut self,
        instruction: Instruction,
        registers: &mut Registers,
        source_byte: Option<u8>,
        direction_flag: bool,
    ) -> Result<(), Reject> {
        if self.successful >= MEDIATION_BUDGET {
            self.rejected = self.rejected.saturating_add(1);
            return Err(Reject::BudgetExhausted);
        }

        let mut next_registers = *registers;
        let mut next_if = self.virtual_if;
        let mut output_byte = None;
        match instruction {
            Instruction::Cli => next_if = false,
            Instruction::Sti => next_if = true,
            Instruction::OutImmAl(port) => {
                if port as u16 != OUTPUT_PORT {
                    self.rejected = self.rejected.saturating_add(1);
                    return Err(Reject::UnauthorizedPort);
                }
                output_byte = Some(next_registers.eax as u8);
            }
            Instruction::OutDxAl => {
                if next_registers.edx as u16 != OUTPUT_PORT {
                    self.rejected = self.rejected.saturating_add(1);
                    return Err(Reject::UnauthorizedPort);
                }
                output_byte = Some(next_registers.eax as u8);
            }
            Instruction::InAlImm(port) => {
                if port as u16 != INPUT_PORT {
                    self.rejected = self.rejected.saturating_add(1);
                    return Err(Reject::UnauthorizedPort);
                }
                next_registers.eax = (next_registers.eax & !0xff) | INPUT_BYTE as u32;
            }
            Instruction::InAlDx => {
                if next_registers.edx as u16 != INPUT_PORT {
                    self.rejected = self.rejected.saturating_add(1);
                    return Err(Reject::UnauthorizedPort);
                }
                next_registers.eax = (next_registers.eax & !0xff) | INPUT_BYTE as u32;
            }
            Instruction::Outsb => {
                if direction_flag {
                    self.rejected = self.rejected.saturating_add(1);
                    return Err(Reject::DirectionFlagSet);
                }
                if next_registers.edx as u16 != OUTPUT_PORT {
                    self.rejected = self.rejected.saturating_add(1);
                    return Err(Reject::UnauthorizedPort);
                }
                let Some(byte) = source_byte else {
                    self.rejected = self.rejected.saturating_add(1);
                    return Err(Reject::MissingSource);
                };
                output_byte = Some(byte);
                next_registers.esi = next_registers.esi.wrapping_add(1);
            }
        }

        if let Some(byte) = output_byte {
            if let Err(error) = self.device.append(byte) {
                self.rejected = self.rejected.saturating_add(1);
                return Err(error);
            }
        }
        *registers = next_registers;
        self.virtual_if = next_if;
        self.successful += 1;
        Ok(())
    }
}

impl Default for State {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_exact_supported_lengths_and_rejects_prefixes() {
        assert_eq!(decode(&[0xfa]), Ok((Instruction::Cli, 1)));
        assert_eq!(decode(&[0xfb]), Ok((Instruction::Sti, 1)));
        assert_eq!(decode(&[0xe6, 0xe0]), Ok((Instruction::OutImmAl(0xe0), 2)));
        assert_eq!(decode(&[0xe4, 0xe1]), Ok((Instruction::InAlImm(0xe1), 2)));
        assert_eq!(decode(&[0xee]), Ok((Instruction::OutDxAl, 1)));
        assert_eq!(decode(&[0xec]), Ok((Instruction::InAlDx, 1)));
        assert_eq!(decode(&[0x6e]), Ok((Instruction::Outsb, 1)));
        for bytes in [
            &[0xf3, 0x6e][..],
            &[0xf0, 0xee],
            &[0x66, 0xee],
            &[0x67, 0x6e],
            &[0x2e, 0x6e],
        ] {
            assert_eq!(decode(bytes), Err(DecodeError::Unsupported));
        }
        assert_eq!(decode(&[]), Err(DecodeError::Truncated));
        assert_eq!(decode(&[0xe6]), Err(DecodeError::Truncated));
        assert_eq!(decode(&[0xe4]), Err(DecodeError::Truncated));
        assert_eq!(decode(&[0xf4]), Err(DecodeError::Unsupported));
    }

    #[test]
    fn virtual_interrupt_state_is_private_and_gprs_are_preserved() {
        let mut state = State::new();
        let mut regs = Registers {
            eax: 0x12345678,
            edx: 0x55,
            esi: 9,
        };
        state
            .apply(Instruction::Cli, &mut regs, None, false)
            .unwrap();
        assert!(!state.virtual_if);
        assert_eq!(
            regs,
            Registers {
                eax: 0x12345678,
                edx: 0x55,
                esi: 9
            }
        );
        state
            .apply(Instruction::Sti, &mut regs, None, false)
            .unwrap();
        assert!(state.virtual_if);
        assert_eq!(
            regs,
            Registers {
                eax: 0x12345678,
                edx: 0x55,
                esi: 9
            }
        );
    }

    #[test]
    fn output_input_and_outsb_have_bounded_register_semantics() {
        let mut state = State::new();
        let mut regs = Registers {
            eax: 0x12345641,
            edx: 0xe0,
            esi: 0x40010008,
        };
        state
            .apply(Instruction::OutImmAl(0xe0), &mut regs, None, false)
            .unwrap();
        regs.eax = (regs.eax & !0xff) | 0x42;
        state
            .apply(Instruction::OutDxAl, &mut regs, None, false)
            .unwrap();
        regs.eax = 0xabcdef00;
        state
            .apply(Instruction::InAlImm(0xe1), &mut regs, None, false)
            .unwrap();
        assert_eq!(regs.eax, 0xabcdef5a);
        regs.eax = 0x76543200;
        regs.edx = 0xe1;
        state
            .apply(Instruction::InAlDx, &mut regs, None, false)
            .unwrap();
        assert_eq!(regs.eax, 0x7654325a);
        regs.edx = 0xe0;
        state
            .apply(Instruction::Outsb, &mut regs, Some(0x11), false)
            .unwrap();
        assert_eq!(regs.esi, 0x40010009);
        assert_eq!(state.device.output(), &[0x41, 0x42, 0x11]);
        assert_eq!(regs.edx, 0xe0);
    }

    #[test]
    fn rejected_operations_are_atomic_and_capacity_is_enforced() {
        let mut state = State::new();
        let original = Registers {
            eax: 0x11223344,
            edx: 0xe2,
            esi: 7,
        };
        let mut regs = original;
        assert_eq!(
            state.apply(Instruction::OutDxAl, &mut regs, None, false),
            Err(Reject::UnauthorizedPort)
        );
        assert_eq!(regs, original);
        assert!(state.device.output().is_empty());
        regs.edx = 0xe0;
        assert_eq!(
            state.apply(Instruction::Outsb, &mut regs, Some(1), true),
            Err(Reject::DirectionFlagSet)
        );
        assert_eq!(regs.esi, original.esi);
        assert!(state.device.output().is_empty());
        assert_eq!(
            state.apply(Instruction::Outsb, &mut regs, None, false),
            Err(Reject::MissingSource)
        );
        assert!(state.device.output().is_empty());
        for _ in 0..OUTPUT_CAPACITY {
            state
                .apply(Instruction::OutDxAl, &mut regs, None, false)
                .unwrap();
        }
        let before = regs;
        assert_eq!(
            state.apply(Instruction::Outsb, &mut regs, Some(2), false),
            Err(Reject::OutputFull)
        );
        assert_eq!(regs, before);
        assert_eq!(state.device.output().len(), OUTPUT_CAPACITY);
    }

    #[test]
    fn mediation_budget_counts_only_success_and_rejects_the_next_operation() {
        let mut state = State::new();
        let mut regs = Registers {
            eax: 0,
            edx: 0,
            esi: 0,
        };
        for _ in 0..MEDIATION_BUDGET {
            state
                .apply(Instruction::Cli, &mut regs, None, false)
                .unwrap();
        }
        assert_eq!(
            state.apply(Instruction::Cli, &mut regs, None, false),
            Err(Reject::BudgetExhausted)
        );
        assert_eq!(state.successful, MEDIATION_BUDGET);
        assert_eq!(state.rejected, 1);
    }

    #[test]
    fn outs_byte_span_must_be_fully_inside_the_owned_object() {
        assert!(contains_span(0x4001_0000, 8192, 0x4001_0008, 1));
        assert!(contains_span(0x4001_0000, 8192, 0x4001_1fff, 1));
        assert!(!contains_span(0x4001_0000, 8192, 0x4001_2000, 1));
        assert!(!contains_span(0x4001_0000, 8192, 0x4000_ffff, 1));
        assert!(!contains_span(0x4001_0000, 8192, 0xffff_ffff, 2));
        assert!(!contains_span(0x4001_0000, 8192, 0x4001_0000, 0));
    }
}
