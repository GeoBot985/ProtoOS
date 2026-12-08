//! Adapts desktop file requests to the read-only RAM disk.
use protoos_gui::desktop::InteractiveDesktop;

pub(super) fn service_file_explorer(
    desktop: &mut InteractiveDesktop,
    window: protoos_gui::window::WindowId,
    code: u16,
    value: u64,
    ramdisk_len: u64,
) {
    use protoos_gui::file_explorer::FsAction;
    let Some(request) = desktop.file_explorer_request(window, code, value) else {
        desktop.fail_file_explorer_request(window);
        crate::serial::line("GUI|FILESYSTEM|REQUEST|REJECTED");
        return;
    };
    if ramdisk_len == 0 {
        desktop.mark_file_explorer_unavailable(window);
        crate::serial::line("GUI|FILESYSTEM|EXPLORER|UNAVAILABLE");
        return;
    }
    let path = &request.path[..request.path_len as usize];
    if request.action == FsAction::UnsupportedNameEncoding {
        desktop.reject_unsupported_filename_encoding(window);
        crate::serial::line("GUI|FILESYSTEM|UNSUPPORTED_FILENAME_ENCODING");
        return;
    }
    if request.action != FsAction::Open {
        match crate::arch::x86_64::fat_ramdisk::gui_list(ramdisk_len, path, request.page) {
            Ok(page) => {
                if desktop.apply_file_explorer_page(window, path, page) {
                    crate::serial::line("GUI|FILESYSTEM|DIRECTORY|PASS");
                    crate::serial::text("GUI|FILESYSTEM|PATH|");
                    crate::serial::line(if path.is_empty() {
                        "/"
                    } else {
                        core::str::from_utf8(path).unwrap_or("?")
                    });
                    crate::serial::hex("GUI|FILESYSTEM|DIRECTORY|ENTRIES|", page.total as u64);
                } else {
                    desktop.fail_file_explorer_request(window);
                    crate::serial::line("GUI|FILESYSTEM|DIRECTORY|APPLY_FAILED");
                }
            }
            Err(error) => {
                desktop.fail_file_explorer_request(window);
                crate::serial::line("GUI|FILESYSTEM|DIRECTORY|REJECTED");
                crate::serial::line(error.code());
            }
        }
        return;
    }
    let filename = path.rsplit(|byte| *byte == b'/').next().unwrap_or(path);
    if filename.len() < 4 || !filename[filename.len() - 4..].eq_ignore_ascii_case(b".TXT") {
        desktop.fail_file_explorer_request(window);
        crate::serial::line("GUI|FILESYSTEM|DOCUMENT|UNSUPPORTED_TYPE");
        return;
    }
    let mut text = [0u8; protoos_gui::file_explorer::DOCUMENT_CAPACITY];
    match crate::arch::x86_64::fat_ramdisk::gui_read_file_chunk(ramdisk_len, path, 0, &mut text) {
        Ok((length, file_len)) => {
            let name = core::str::from_utf8(filename).unwrap_or("Document");
            let hash = document_hash(&text[..length]);
            if let Some(viewer_window) =
                desktop.open_readonly_file(name, path, &text[..length], file_len, 0)
            {
                crate::serial::hex("GUI|FILESYSTEM|DOCUMENT|WINDOW|", viewer_window.0 as u64);
                crate::serial::line("GUI|FILESYSTEM|DOCUMENT|OPENED|PASS");
                crate::serial::hex("GUI|FILESYSTEM|DOCUMENT|BYTES|", file_len);
                crate::serial::hex("GUI|FILESYSTEM|DOCUMENT|CHUNK_BYTES|", length as u64);
                crate::serial::hex("GUI|FILESYSTEM|DOCUMENT|CHUNK_OFFSET|", 0);
                crate::serial::hex("GUI|FILESYSTEM|DOCUMENT|FNV64|", hash);
            } else {
                desktop.fail_file_explorer_request(window);
                crate::serial::line("GUI|FILESYSTEM|DOCUMENT|REJECTED");
            }
        }
        Err(error) => {
            desktop.fail_file_explorer_request(window);
            crate::serial::line("GUI|FILESYSTEM|DOCUMENT|READ_FAILED");
            crate::serial::line(error.code());
        }
    }
}

pub(super) fn service_document_chunk(
    desktop: &mut InteractiveDesktop,
    window: protoos_gui::window::WindowId,
    code: u16,
    value: u64,
    ramdisk_len: u64,
) {
    use protoos_gui::file_explorer::DocumentChunkDirection;
    let Some(request) = desktop.document_read_request(window, code, value) else {
        desktop.fail_document_read(window);
        crate::serial::line("GUI|FILESYSTEM|DOCUMENT|CHUNK_REJECTED");
        return;
    };
    let mut text = [0u8; protoos_gui::file_explorer::DOCUMENT_CAPACITY];
    let result = match request.direction {
        DocumentChunkDirection::Forward => crate::arch::x86_64::fat_ramdisk::gui_read_file_chunk(
            ramdisk_len,
            &request.path[..request.path_len as usize],
            request.offset,
            &mut text,
        )
        .map(|(length, file_len)| (length, file_len, request.offset)),
        DocumentChunkDirection::Backward => {
            crate::arch::x86_64::fat_ramdisk::gui_read_file_chunk_before(
                ramdisk_len,
                &request.path[..request.path_len as usize],
                request.offset,
                &mut text,
            )
        }
    };
    match result {
        Ok((length, file_len, actual_offset)) => {
            if desktop.apply_document_chunk(
                window,
                request,
                &text[..length],
                file_len,
                actual_offset,
            ) {
                crate::serial::line("GUI|FILESYSTEM|DOCUMENT|CHUNK|PASS");
                crate::serial::line(match request.direction {
                    DocumentChunkDirection::Forward => {
                        "GUI|FILESYSTEM|DOCUMENT|CHUNK_DIRECTION|FORWARD"
                    }
                    DocumentChunkDirection::Backward => {
                        "GUI|FILESYSTEM|DOCUMENT|CHUNK_DIRECTION|BACKWARD"
                    }
                });
                crate::serial::hex("GUI|FILESYSTEM|DOCUMENT|CHUNK_WINDOW|", window.0 as u64);
                crate::serial::hex("GUI|FILESYSTEM|DOCUMENT|CHUNK_OFFSET|", actual_offset);
                crate::serial::hex("GUI|FILESYSTEM|DOCUMENT|CHUNK_BYTES|", length as u64);
                let hash = document_hash(&text[..length]);
                crate::serial::hex("GUI|FILESYSTEM|DOCUMENT|CHUNK_FNV64|", hash);
            } else {
                desktop.fail_document_read(window);
                crate::serial::line("GUI|FILESYSTEM|DOCUMENT|CHUNK_REJECTED");
            }
        }
        Err(error) => {
            desktop.fail_document_read(window);
            crate::serial::line("GUI|FILESYSTEM|DOCUMENT|READ_FAILED");
            crate::serial::line(error.code());
        }
    }
}

fn document_hash(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |hash, byte| {
        (hash ^ u64::from(*byte)).wrapping_mul(0x0000_0100_0000_01b3)
    })
}
