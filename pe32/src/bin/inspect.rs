use std::{env, fs, process};

use protoos_pe32::{PAGE_SIZE, PERM_EXECUTE, PERM_READ, PERM_WRITE, parse, parse_r4};

fn main() {
    let mut args = env::args_os().skip(1);
    let first = args.next().unwrap_or_else(|| {
        eprintln!("usage: inspect-pe32 [--r4] <bounded PE32 file>");
        process::exit(2);
    });
    let (r4, path) = if first == "--r4" {
        (
            true,
            args.next().unwrap_or_else(|| {
                eprintln!("usage: inspect-pe32 --r4 <bounded PE32 file>");
                process::exit(2);
            }),
        )
    } else {
        (false, first)
    };
    if args.next().is_some() {
        eprintln!("usage: inspect-pe32 [--r4] <bounded PE32 file>");
        process::exit(2);
    }
    let bytes = fs::read(path).unwrap_or_else(|error| {
        eprintln!("could not read PE32 file: {error}");
        process::exit(2);
    });
    let plan = if r4 {
        let r4_plan = parse_r4(&bytes).unwrap_or_else(|error| {
            eprintln!("Rust R4 PE32 parser rejected specimen: {error:?}");
            process::exit(1);
        });
        for binding in r4_plan.imports.bindings {
            println!(
                "R4_IMPORT function={:?} lookup_rva={:#x} iat_rva={:#x} iat_va={:#010x} original={:#010x} patch={:#010x}",
                binding.function,
                binding.lookup_rva,
                binding.iat_rva,
                binding.iat_va,
                binding.original_iat_value,
                binding.patch_value
            );
        }
        println!(
            "R4_PARSER_STORAGE imports={} plan={}",
            core::mem::size_of::<protoos_pe32::Imports>(),
            core::mem::size_of::<protoos_pe32::R4Plan>()
        );
        r4_plan.image
    } else {
        parse(&bytes).unwrap_or_else(|error| {
            eprintln!("Rust PE32 parser rejected specimen: {error:?}");
            process::exit(1);
        })
    };
    eprintln!(
        "OBSERVED image_base={:#010x} image_size={:#x} entry={:#010x} sections={} pages={}",
        plan.image_base, plan.image_size, plan.entry, plan.section_count, plan.page_count
    );
    if r4 {
        if plan.image_base != 0x4000_0000
            || plan.image_size == 0
            || plan.image_size > protoos_pe32::MAX_IMAGE_SIZE
            || plan.section_count == 0
            || plan.section_count > protoos_pe32::MAX_SECTIONS
        {
            eprintln!("Rust R4 PE32 parser plan exceeds the bounded image policy");
            process::exit(1);
        }
        println!(
            "RUST_R4_PE32_PLAN_PASS image_base={:#010x} image_size={:#x} entry={:#010x} sections={} pages={}",
            plan.image_base, plan.image_size, plan.entry, plan.section_count, plan.page_count
        );
        for page in plan.pages.iter().take(plan.page_count) {
            println!(
                "PAGE rva={:#06x} perms={:#04x} file_offset={:#06x} file_bytes={}",
                page.rva, page.permissions, page.file_offset, page.file_bytes
            );
        }
        return;
    }
    for page in plan.pages.iter().take(plan.page_count) {
        eprintln!(
            "OBSERVED_PAGE rva={:#06x} perms={:#04x} file_offset={:#06x} file_bytes={}",
            page.rva, page.permissions, page.file_offset, page.file_bytes
        );
    }
    let expected = [
        (0, PERM_READ, 1024),
        (PAGE_SIZE, PERM_READ | PERM_EXECUTE, 512),
        (2 * PAGE_SIZE, PERM_READ | PERM_WRITE, 512),
        (3 * PAGE_SIZE, PERM_READ | PERM_WRITE, 0),
    ];
    if plan.image_base != 0x4000_0000
        || plan.image_size != 0x4000
        || plan.entry != 0x4000_1000
        || plan.section_count != 3
        || plan.page_count != expected.len()
        || plan
            .pages
            .iter()
            .take(expected.len())
            .zip(expected)
            .any(|(page, expected)| {
                (page.rva, page.permissions, page.file_bytes as u32) != expected
            })
    {
        eprintln!("Rust PE32 parser plan differs from the independently inspected specimen");
        process::exit(1);
    }
    println!(
        "RUST_PE32_PLAN_PASS image_base={:#010x} image_size={:#x} entry={:#010x} sections={} pages={}",
        plan.image_base, plan.image_size, plan.entry, plan.section_count, plan.page_count
    );
    for page in plan.pages.iter().take(plan.page_count) {
        println!(
            "PAGE rva={:#06x} perms={:#04x} file_offset={:#06x} file_bytes={}",
            page.rva, page.permissions, page.file_offset, page.file_bytes
        );
    }
}
