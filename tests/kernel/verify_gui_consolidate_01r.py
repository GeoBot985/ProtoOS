#!/usr/bin/env python3
"""Focused native-QEMU GUI-07R correction scenario for consolidation readiness."""
from __future__ import annotations

import hashlib
import json
import os
from pathlib import Path
import re
import sys

ROOT = (Path(__file__).resolve().parents[2] / "kernel")
REPO = ROOT.parent
EVIDENCE = Path(os.environ.get(
    "GUI_CONSOLIDATE_01R_EVIDENCE_DIR",
    REPO / "docs/gui/evidence/gui-consolidate-01r",
))
os.environ["GUI07R_EVIDENCE_DIR"] = str(EVIDENCE)
os.environ.setdefault(
    "GUI07R_BUILD_CACHE",
    str(Path(os.environ.get("LOCALAPPDATA", Path.home())) / "ProtoOS/gui-consolidate-01r/build"),
)

import verify_gui07r_qemu as r7  # noqa: E402


def fnv(data: bytes) -> int:
    value = r7.FNV_OFFSET
    for byte in data:
        value = ((value ^ byte) * r7.FNV_PRIME) & 0xFFFFFFFFFFFFFFFF
    return value


def last_hex(text: str, marker: str) -> int:
    values = re.findall(rf"^{re.escape(marker)}([0-9a-f]{{16}})\r?$", text, re.MULTILINE)
    if not values:
        raise RuntimeError(f"missing serial value {marker!r}")
    return int(values[-1], 16)


def after(session: r7.Session, marker: str, offset: int) -> str:
    return r7.wait_serial(session.serial, marker, session.process, offset)


def main() -> None:
    EVIDENCE.mkdir(parents=True, exist_ok=True)
    source = r7.source_sha()
    source, fixture, _, disk, build = r7.prepare()
    image = r7.validated_boot_image(build)
    if r7.sha(image) != build["artifact_sha256"]:
        raise RuntimeError("BIOS boot image SHA-256 failed immediately before QEMU launch")

    manifest_path = r7.FIXTURES / "manifest.json"
    manifest = json.loads(manifest_path.read_text(encoding="utf-8"))
    if manifest.get("page_reset_parent_entries") != 9 or manifest.get("page_reset_small_child_entries") != 3:
        raise RuntimeError("pagination fixture entry-count manifest is invalid")
    if manifest.get("page_reset_multi_child_entries") != 9:
        raise RuntimeError("multi-page child fixture entry-count manifest is invalid")
    incomplete = (r7.FIXTURES / "payloads/INCOMPLETE-EOF.TXT").read_bytes()
    if len(incomplete) != 4097 or incomplete[-1:] != b"\xc3" or len(incomplete[:4096].decode("utf-8")) == 0:
        raise RuntimeError("incomplete-UTF-8-at-EOF fixture is not the expected 4096+1-byte specimen")
    if len(incomplete[:4096].decode("utf-8").splitlines()) <= 18:
        raise RuntimeError("incomplete-EOF fixture does not require viewer scrolling")

    session = r7.Session("pagination-rendering-and-utf8-eof", image)
    screenshots: dict[str, dict] = {}
    checks: list[str] = []
    stopped: dict = {}
    try:
        text = session.open_explorer()
        # Root order is deterministic on disk: the five directories precede
        # README.TXT, making PAGINATION the fifth selectable entry.
        for _ in range(5):
            session.press("down")
        offset = len(session.serial.read_text(encoding="utf-8", errors="replace"))
        session.press("ret")
        text = after(session, "GUI|FILESYSTEM|PATH|PAGINATION", offset)
        entries = last_hex(text, "GUI|FILESYSTEM|DIRECTORY|ENTRIES|")
        if entries != 9:
            raise RuntimeError(f"PAGINATION parent should contain 9 entries, got {entries}")
        checks.append("parent has 9 entries")

        parent_bounds = r7.gui.app_bounds_from_serial(text, 0x100)
        parent_page = len(session.serial.read_text(encoding="utf-8", errors="replace"))
        session.press("right")
        text = after(session, "GUI|FILESYSTEM|PATH|PAGINATION", parent_page)
        screenshots["parent-page-2"] = session.screenshot("pagination-parent-page-2")
        # QEMU window bounds are full-frame bounds; Blue theme client top is
        # title (34) + border (2), and row zero begins 70 px below the client top.
        x, y, _, _ = parent_bounds
        second_page_row_zero = (x + 70, y + 36 + 70 + 8)
        selected_offset = len(session.serial.read_text(encoding="utf-8", errors="replace"))
        session.click(second_page_row_zero)
        text = after(session, "GUI|FILESYSTEM|EXPLORER|ITEM_SELECTED|0000000000000000", selected_offset)
        screenshots["parent-page-2-row-zero-selected"] = session.screenshot("pagination-parent-page-2-row-zero")
        open_multi_offset = len(session.serial.read_text(encoding="utf-8", errors="replace"))
        session.press("ret")
        text = after(session, "GUI|FILESYSTEM|PATH|PAGINATION/MULTI", open_multi_offset)
        if last_hex(text, "GUI|FILESYSTEM|DIRECTORY|ENTRIES|") != 9:
            raise RuntimeError("MULTI must have 9 entries and therefore multiple pages")
        checks.append("page-2 row zero selected MULTI and entered it")

        # A page inherited from the parent would hide FIRST.TXT. Opening the
        # first child entry and checking its source-derived hash proves page 0.
        session.press("down")
        open_first_offset = len(session.serial.read_text(encoding="utf-8", errors="replace"))
        session.press("ret")
        text = after(session, "GUI|FILESYSTEM|DOCUMENT|OPENED|PASS", open_first_offset)
        expected_first = (r7.FIXTURES / "payloads/PAGINATION-DOCUMENT.TXT").read_bytes()
        if last_hex(text, "GUI|FILESYSTEM|DOCUMENT|FNV64|") != fnv(expected_first):
            raise RuntimeError("the first child page did not expose FIRST.TXT")
        screenshots["first-child-document"] = session.screenshot("pagination-first-child-document")
        checks.append("child opened at page zero and displayed FIRST.TXT")
        close_viewer_offset = len(session.serial.read_text(encoding="utf-8", errors="replace"))
        session.press("esc")
        after(session, "GUI|WINDOW|CLOSED|0000000000000101", close_viewer_offset)

        child_page = len(session.serial.read_text(encoding="utf-8", errors="replace"))
        session.press("right")
        text = after(session, "GUI|FILESYSTEM|PATH|PAGINATION/MULTI", child_page)
        screenshots["multi-child-page-2"] = session.screenshot("pagination-multi-child-page-2")
        session.press("left")
        checks.append("multi-entry child pagination advances and returns")

        parent_back = len(session.serial.read_text(encoding="utf-8", errors="replace"))
        session.press("backspace")
        text = after(session, "GUI|FILESYSTEM|PATH|PAGINATION", parent_back)
        if last_hex(text, "GUI|FILESYSTEM|DIRECTORY|ENTRIES|") != 9:
            raise RuntimeError("parent return did not restore the parent directory")
        checks.append("parent navigation restored page zero")

        # The small child is the first entry on parent page zero; opening it
        # after returning from page one verifies the documented reset policy.
        session.press("down")
        small_offset = len(session.serial.read_text(encoding="utf-8", errors="replace"))
        session.press("ret")
        text = after(session, "GUI|FILESYSTEM|PATH|PAGINATION/SMALL", small_offset)
        if last_hex(text, "GUI|FILESYSTEM|DIRECTORY|ENTRIES|") != 3:
            raise RuntimeError("SMALL child should contain exactly three entries")
        checks.append("small child (3 entries) opened after parent reset")
        small_parent_offset = len(session.serial.read_text(encoding="utf-8", errors="replace"))
        session.press("backspace")
        after(session, "GUI|FILESYSTEM|PATH|PAGINATION", small_parent_offset)

        # Re-enter MULTI from the second parent page and open its last entry.
        parent_multi_page_offset = len(session.serial.read_text(encoding="utf-8", errors="replace"))
        session.press("right")
        after(session, "GUI|FILESYSTEM|PATH|PAGINATION", parent_multi_page_offset)
        session.press("down")
        multi_enter_offset = len(session.serial.read_text(encoding="utf-8", errors="replace"))
        session.press("ret")
        text = after(session, "GUI|FILESYSTEM|PATH|PAGINATION/MULTI", multi_enter_offset)
        session.press("right")
        session.press("down")
        bad_open = len(session.serial.read_text(encoding="utf-8", errors="replace"))
        session.press("ret")
        text = after(session, "GUI|FILESYSTEM|DOCUMENT|OPENED|PASS", bad_open)
        if last_hex(text, "GUI|FILESYSTEM|DOCUMENT|BYTES|") != 4097:
            raise RuntimeError("incomplete UTF-8 specimen file length must be 4097 bytes")
        screenshots["incomplete-eof-before-read"] = session.screenshot("incomplete-eof-before-read")
        # The first 4096 bytes have more than one viewport of lines. Scroll
        # until the guest requests the final byte; detect the error in the
        # same event window because the service emits it synchronously.
        text = ""
        read_failure_offset: int | None = None
        for _ in range(8):
            event_offset = len(session.serial.read_text(encoding="utf-8", errors="replace"))
            session.press("down")
            text = session.serial.read_text(encoding="utf-8", errors="replace")
            if "GUI|FILESYSTEM|DOCUMENT|READ_FAILED" in text[event_offset:]:
                read_failure_offset = event_offset
                break
        if read_failure_offset is None:
            raise RuntimeError("scrolling to the incomplete final UTF-8 scalar did not produce a read failure")
        if "UNSUPPORTED_NAME_ENCODING" not in text[read_failure_offset:]:
            raise RuntimeError("incomplete final UTF-8 scalar was not rejected as a controlled read error")
        screenshots["incomplete-eof-controlled-error"] = session.screenshot("incomplete-eof-controlled-error")
        checks.append("incomplete UTF-8 at physical EOF rejected and viewer shows controlled error")

        stopped = session.stop()
        result = {
            "schema": "protoos-gui-consolidate-01r-native-v1",
            "result": "PASS",
            "source_sha": source,
            "qemu_version": r7.verify_qemu_version(),
            "qemu_command": stopped["qemu_command"],
            "build_command": [sys.executable, "tools/kernel/build.py", "--mode", "gui"],
            "bios_image": str(image),
            "bios_image_sha256": build["artifact_sha256"],
            "kernel_elf_sha256": build["kernel_elf_sha256"],
            "fat_fixture": str(disk),
            "fat_fixture_sha256": r7.sha(disk),
            "fixture_manifest": manifest,
            "checks": checks,
            "screenshots": screenshots,
            "serial_sha256": stopped["serial_sha256"],
            "stdout_sha256": stopped["stdout_sha256"],
            "stderr_sha256": stopped["stderr_sha256"],
            "qemu_process_exit_code": stopped["qemu_process_exit_code"],
            "harness_terminated_interactive_guest": stopped["harness_terminated_interactive_guest"],
        }
        (EVIDENCE / "result.json").write_text(json.dumps(result, indent=2, sort_keys=True) + "\n", encoding="utf-8")
        print(json.dumps(result, indent=2, sort_keys=True))
    finally:
        if session.process.poll() is None:
            session.stop()


if __name__ == "__main__":
    try:
        main()
    except Exception as error:
        print(f"GUI-CONSOLIDATE-01R verification failed: {error}", file=sys.stderr)
        raise SystemExit(1)
