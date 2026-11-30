//! Fixed, audited DOS specimens used by the GUI-11 compatibility harness.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExecutionProfile {
    Text,
    Graphics,
    Negative,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExpectedResult {
    ExitAndOutput {
        code: u8,
        output: &'static [u8],
    },
    InteractiveText {
        code: u8,
        input: u8,
        output: &'static [u8],
    },
    Graphics {
        code: u8,
        initial_fnv1a64: u64,
    },
    UnsupportedOpcode(u8),
    UnsupportedDosService(u8),
    InstructionBudget,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DosSpecimen {
    pub id: &'static str,
    pub name: &'static str,
    pub category: &'static str,
    pub source_path: &'static str,
    pub sha256: &'static str,
    pub bytes: &'static [u8],
    pub input_script: &'static [u8],
    pub slice_budget: u32,
    pub total_budget: u32,
    pub profile: ExecutionProfile,
    pub expected: ExpectedResult,
    pub limitations: &'static str,
}

pub const CATALOG: [DosSpecimen; 6] = [
    DosSpecimen {
        id: "COM-01",
        name: "Hello.COM",
        category: "Text",
        source_path: "specimens/retro-r5/hello.com",
        sha256: "afc77cebd6f7058a29db432617e0abeb8404cea405772b38ef996d1aaa6a548e",
        bytes: include_bytes!("../../specimens/retro-r5/hello.com"),
        input_script: b"",
        slice_budget: 32,
        total_budget: 10_000,
        profile: ExecutionProfile::Text,
        expected: ExpectedResult::ExitAndOutput {
            code: 42,
            output: b"Hello from ProtoOS DOS\r\n",
        },
        limitations: "COM only; modeled DOS output and AH=4Ch termination.",
    },
    DosSpecimen {
        id: "COM-02",
        name: "Interactive.COM",
        category: "Keyboard/Text",
        source_path: "specimens/retro-r6/interactive.com",
        sha256: "4a9fce28c28757f50f80fb425bc04fbcda1c2b3f7735565981f337bf3b7c5668",
        bytes: include_bytes!("../../specimens/retro-r6/interactive.com"),
        input_script: b"A",
        slice_budget: 32,
        total_budget: 10_000,
        profile: ExecutionProfile::Text,
        expected: ExpectedResult::InteractiveText {
            code: 0,
            input: b'A',
            output: b"Press a key: A\r\nYou pressed: A\r\n",
        },
        limitations: "One bounded ASCII input byte; no DOS line editor.",
    },
    DosSpecimen {
        id: "COM-03",
        name: "Graphics.COM",
        category: "VGA",
        source_path: "specimens/retro-r7/graphics.com",
        sha256: "93b0f6c16d68b29b9d2ba31dbee7ecd7766d2505ec857bdf18127f99e32bd47f",
        bytes: include_bytes!("../../specimens/retro-r7/graphics.com"),
        input_script: b"ddddss\x1b",
        slice_budget: 4096,
        total_budget: 250_000,
        profile: ExecutionProfile::Graphics,
        expected: ExpectedResult::Graphics {
            code: 0,
            initial_fnv1a64: 0xc1a6_e98c_90ae_2725,
        },
        limitations: "Static 320x200 Mode 13h snapshot and the specimen's A/D/W/S controls.",
    },
    DosSpecimen {
        id: "COM-04",
        name: "Unsupported Opcode",
        category: "Negative test",
        source_path: "specimens/gui-11/unsupported-opcode.com",
        sha256: "dc0e9c3658a1a3ed1ec94274d8b19925c93e1abb7ddba294923ad9bde30f8cb8",
        bytes: include_bytes!("../../specimens/gui-11/unsupported-opcode.com"),
        input_script: b"",
        slice_budget: 32,
        total_budget: 128,
        profile: ExecutionProfile::Negative,
        expected: ExpectedResult::UnsupportedOpcode(0x0f),
        limitations: "Single audited opcode byte; no broader instruction corpus.",
    },
    DosSpecimen {
        id: "COM-05",
        name: "Unsupported Service",
        category: "Negative test",
        source_path: "specimens/gui-11/unsupported-service.com",
        sha256: "0f3e3cc0d729e00e6092ecc9aacfca426d707f515dab77b8af3c37c3af9dd387",
        bytes: include_bytes!("../../specimens/gui-11/unsupported-service.com"),
        input_script: b"",
        slice_budget: 32,
        total_budget: 128,
        profile: ExecutionProfile::Negative,
        expected: ExpectedResult::UnsupportedDosService(0xff),
        limitations: "One unsupported INT 21h function; no general DOS API inventory.",
    },
    DosSpecimen {
        id: "COM-06",
        name: "Budget Exhaustion",
        category: "Negative test",
        source_path: "specimens/gui-11/budget-exhaustion.com",
        sha256: "34dfe0b0eaab153ac0c52aa124e3eb09251e848844f3d01a68e3bf195dc7d987",
        bytes: include_bytes!("../../specimens/gui-11/budget-exhaustion.com"),
        input_script: b"",
        slice_budget: 32,
        total_budget: 64,
        profile: ExecutionProfile::Negative,
        expected: ExpectedResult::InstructionBudget,
        limitations: "Two-byte infinite jump; stopped at the fixed interpreter instruction budget.",
    },
];

pub fn get(index: usize) -> Option<&'static DosSpecimen> {
    CATALOG.get(index)
}

pub const fn metadata_bytes() -> usize {
    core::mem::size_of::<DosSpecimen>() * CATALOG.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_has_stable_unique_ids_and_bounded_profiles() {
        assert_eq!(CATALOG.len(), 6);
        for (index, specimen) in CATALOG.iter().enumerate() {
            assert_eq!(specimen.id, CATALOG[index].id);
            assert!(!specimen.bytes.is_empty());
            assert!(specimen.slice_budget > 0 && specimen.total_budget > 0);
            assert!(CATALOG[..index].iter().all(|prior| prior.id != specimen.id));
        }
        assert_eq!(CATALOG[5].total_budget, 64);
    }
}
