use core::arch::asm;

pub fn cpu_state() -> (u64, u64, u64) {
    let cr0: u64;
    let cr4: u64;
    let efer: u64;
    unsafe {
        asm!("mov {}, cr0", out(reg) cr0, options(nomem, nostack, preserves_flags));
        asm!("mov {}, cr4", out(reg) cr4, options(nomem, nostack, preserves_flags));
        let low: u32;
        let high: u32;
        asm!(
            "rdmsr",
            in("ecx") 0xc000_0080u32,
            out("eax") low,
            out("edx") high,
            options(nomem, nostack, preserves_flags)
        );
        efer = ((high as u64) << 32) | low as u64;
    }
    (cr0, cr4, efer)
}

pub fn breakpoint() {
    unsafe {
        asm!("int3", options(nomem, nostack));
    }
}

pub fn exit_qemu(value: u32) -> ! {
    unsafe {
        asm!("out dx, eax", in("dx") 0xf4u16, in("eax") value, options(nomem, nostack, preserves_flags));
        loop {
            asm!("cli; hlt", options(nomem, nostack));
        }
    }
}

pub mod serial {
    use core::arch::asm;

    const COM1: u16 = 0x3f8;

    pub fn init() {
        unsafe {
            out(COM1 + 1, 0x00);
            out(COM1 + 3, 0x80);
            out(COM1, 0x03);
            out(COM1 + 1, 0x00);
            out(COM1 + 3, 0x03);
            out(COM1 + 2, 0xc7);
            out(COM1 + 4, 0x0b);
        }
    }

    pub fn line(text: &str) {
        self::text(text);
        put(b'\r');
        put(b'\n');
    }

    pub fn text(text: &str) {
        for byte in text.bytes() {
            let mut budget = 100_000u32;
            while unsafe { input(COM1 + 5) } & 0x20 == 0 {
                if budget == 0 {
                    return;
                }
                budget -= 1;
            }
            unsafe {
                out(COM1, byte);
            }
        }
    }

    pub fn hex(prefix: &str, value: u64) {
        for byte in prefix.bytes() {
            put(byte);
        }
        for shift in (0..16).rev() {
            let digit = ((value >> (shift * 4)) & 0xf) as u8;
            put(if digit < 10 {
                b'0' + digit
            } else {
                b'a' + digit - 10
            });
        }
        put(b'\r');
        put(b'\n');
    }

    fn put(byte: u8) {
        let mut budget = 100_000u32;
        while unsafe { input(COM1 + 5) } & 0x20 == 0 {
            if budget == 0 {
                return;
            }
            budget -= 1;
        }
        unsafe {
            out(COM1, byte);
        }
    }

    unsafe fn out(port: u16, value: u8) {
        unsafe {
            asm!("out dx, al", in("dx") port, in("al") value, options(nomem, nostack, preserves_flags));
        }
    }

    unsafe fn input(port: u16) -> u8 {
        let value: u8;
        unsafe {
            asm!("in al, dx", in("dx") port, out("al") value, options(nomem, nostack, preserves_flags));
        }
        value
    }
}
