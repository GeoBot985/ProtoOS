#!/usr/bin/env python3
"""Export tracked ProtoOS implementation source into readable text volumes."""

from __future__ import annotations

import datetime as _datetime
import os
import re
import subprocess
import sys
import tempfile
from pathlib import Path


MAX_OUTPUT_LINES = 7_500
OUTPUT_DIR_NAME = "Source Code"
SOURCE_SUFFIXES = {
    ".rs",
    ".s",
    ".asm",
    ".c",
    ".h",
    ".cc",
    ".cpp",
    ".hpp",
    ".ld",
}
COMPONENTS = {"dos16", "elf64", "fat", "fwcfg", "gui", "kernel", "pe32"}
EXCLUDED_DIRS = {"test", "tests", "fixture", "fixtures", "specimen", "specimens", "example", "examples"}
TEST_SOURCE_DIRS = {"test", "tests", "fixture", "fixtures", "specimen", "specimens"}
RUST_TEST_CFG = re.compile(r"^\s*#\s*\[\s*cfg\s*\(\s*test\s*\)\s*\]\s*$")
RUST_TEST_ATTR = re.compile(r"^\s*#\s*\[\s*test\s*\]\s*$")


def _run_git(root: Path, *args: str) -> str:
    result = subprocess.run(
        ["git", "-C", str(root), *args],
        check=True,
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        text=True,
        encoding="utf-8",
    )
    return result.stdout


def _repository_root() -> Path:
    root = Path(__file__).resolve().parent.parent
    if not (root / ".git").exists() and not (root / ".git").is_file():
        raise RuntimeError(f"cannot locate Git repository from exporter path: {root}")
    return root


def _is_test_path(path: str) -> bool:
    parts = path.replace("\\", "/").lower().split("/")
    stem = Path(parts[-1]).stem
    return (
        any(part in EXCLUDED_DIRS for part in parts[:-1])
        or stem in {"test", "tests"}
        or stem.startswith("test_")
        or stem.endswith("_test")
        or stem.endswith("_tests")
    )


def _is_candidate(path: str) -> bool:
    normalized = path.replace("\\", "/")
    parts = normalized.split("/")
    if not parts or parts[0] not in COMPONENTS or _is_test_path(normalized):
        return False
    if parts[0] == "kernel" and len(parts) > 1 and parts[1] == "gui21-model":
        return False  # Explicitly experimental test/model crate, not the runtime.
    if parts[0] == "pe32" and parts[1:-1] == ["src", "bin"]:
        return False  # Developer inspection CLI, rather than the PE32 implementation.

    name = parts[-1]
    suffix = Path(name).suffix.lower()
    if suffix in SOURCE_SUFFIXES or name in {"Cargo.toml", "Cargo.lock", "build.rs", "rust-toolchain.toml"}:
        return True
    return name == "config.toml" and ".cargo" in parts[:-1]


def _mask_rust_literals_and_comments(text: str) -> str:
    """Blank Rust comments and literals while keeping offsets and newlines."""
    chars = list(text)
    i = 0
    n = len(text)
    block_depth = 0
    state = "code"
    raw_end = ""

    def blank(start: int, end: int) -> None:
        for k in range(start, end):
            if chars[k] not in "\r\n":
                chars[k] = " "

    while i < n:
        if state == "line_comment":
            if text[i] in "\r\n":
                state = "code"
            else:
                blank(i, i + 1)
            i += 1
            continue
        if state == "block_comment":
            if text.startswith("/*", i):
                block_depth += 1
                blank(i, i + 2)
                i += 2
            elif text.startswith("*/", i):
                block_depth -= 1
                blank(i, i + 2)
                i += 2
                if block_depth == 0:
                    state = "code"
            else:
                blank(i, i + 1)
                i += 1
            continue
        if state == "string":
            if text[i] == "\\":
                blank(i, min(i + 2, n))
                i += 2
            elif text[i] == '"':
                blank(i, i + 1)
                i += 1
                state = "code"
            else:
                blank(i, i + 1)
                i += 1
            continue
        if state == "raw_string":
            close = text.find(raw_end, i)
            if close < 0:
                blank(i, n)
                break
            blank(i, close + len(raw_end))
            i = close + len(raw_end)
            state = "code"
            continue
        if text.startswith("//", i):
            blank(i, i + 2)
            i += 2
            state = "line_comment"
            continue
        if text.startswith("/*", i):
            blank(i, i + 2)
            i += 2
            state = "block_comment"
            block_depth = 1
            continue

        # Raw strings may be written r###"..."### or br###"..."###.
        raw_start = i
        if text.startswith("br", i):
            raw_start = i + 1
        if text[raw_start] == "r":
            quote = raw_start + 1
            while quote < n and text[quote] == "#":
                quote += 1
            if quote < n and text[quote] == '"':
                hashes = text[raw_start + 1 : quote]
                raw_end = '"' + hashes
                blank(i, quote + 1)
                i = quote + 1
                state = "raw_string"
                continue

        if text[i] in "\"":
            blank(i, i + 1)
            i += 1
            state = "string"
            continue
        if text[i] == "'":
            # Character literals are short; a lifetime such as 'a has no closing quote here.
            j = i + 1
            if j < n and text[j] == "\\":
                j += 2
            else:
                j += 1
            if j < n and text[j] == "'":
                blank(i, j + 1)
                i = j + 1
                continue
        i += 1
    return "".join(chars)


def _item_end(masked: str, start: int) -> int:
    """Return exclusive character offset for the annotated Rust item."""
    depth = 0
    opened = False
    for i in range(start, len(masked)):
        char = masked[i]
        if char == "{":
            opened = True
            depth += 1
        elif char == "}" and opened:
            depth -= 1
            if depth == 0:
                return i + 1
        elif char == ";" and not opened:
            return i + 1
    raise RuntimeError("could not find end of a #[cfg(test)] or #[test] Rust item")


def _remove_rust_tests(text: str) -> tuple[list[tuple[int, str]], int]:
    """Return retained (original line number, text) pairs and removed line count."""
    lines = text.splitlines(keepends=True)
    if not lines:
        return [], 0
    starts: list[int] = []
    offsets = [0]
    for line in lines:
        offsets.append(offsets[-1] + len(line))
    masked = _mask_rust_literals_and_comments(text)

    i = 0
    while i < len(lines):
        if not (RUST_TEST_CFG.match(lines[i]) or RUST_TEST_ATTR.match(lines[i])):
            i += 1
            continue
        first = i
        item_line = i + 1
        while item_line < len(lines) and lines[item_line].lstrip().startswith("#"):
            item_line += 1
        if item_line >= len(lines):
            raise RuntimeError("test-only Rust attribute without an item")
        end_char = _item_end(masked, offsets[item_line])
        end_line = next((line_idx for line_idx, off in enumerate(offsets[1:], start=0) if off >= end_char), len(lines) - 1)
        # Attributes apply to one item; nested cfg(test) items inside it are removed with it.
        starts.append((first, end_line + 1))
        i = end_line + 1

    removed_lines = sum(end - start for start, end in starts)
    retained: list[tuple[int, str]] = []
    removed_ranges = iter(starts)
    current = next(removed_ranges, None)
    i = 0
    while i < len(lines):
        if current is not None and i == current[0]:
            i = current[1]
            current = next(removed_ranges, None)
            continue
        retained.append((i + 1, lines[i]))
        i += 1
    return retained, removed_lines


def _source_lines(path: str, root: Path) -> tuple[list[tuple[int, str]], int]:
    with (root / Path(path)).open("r", encoding="utf-8", newline="") as source:
        text = source.read()
    if Path(path).suffix.lower() == ".rs":
        return _remove_rust_tests(text)
    return list(enumerate(text.splitlines(keepends=True), start=1)), 0


def _physical_line_count(text: str) -> int:
    return len(text.splitlines())


class ExportWriter:
    def __init__(self, output_dir: Path) -> None:
        self.output_dir = output_dir
        self.file_number = 0
        self.lines_in_file = 0
        self.parts: list[str] = []
        self.mappings: dict[str, list[tuple[str, int, int, int, int]]] = {}
        self.last_source_path: str | None = None

    def _new_file(self) -> None:
        if self.parts:
            path = self.output_dir / f"ProtoOS_Source_{self.file_number:02}.txt"
            path.write_text("".join(self.parts), encoding="utf-8", newline="")
        self.file_number += 1
        self.parts = []
        self.lines_in_file = 0

    def _write_header(self, path: str, original_line: int, continuation: bool) -> None:
        header = ["=" * 88 + "\n", f"SOURCE FILE: {path}\n"]
        if continuation:
            header.append(f"CONTINUATION: original source line {original_line}\n")
        header.append("=" * 88 + "\n")
        if self.file_number == 0:
            self._new_file()
        if self.lines_in_file + len(header) > MAX_OUTPUT_LINES:
            self._new_file()
        self.parts.extend(header)
        self.lines_in_file += len(header)

    def add_file(self, path: str, component: str, lines: list[tuple[int, str]]) -> None:
        if not lines:
            return
        self.mappings.setdefault(path, [])
        self._write_header(path, lines[0][0], continuation=False)
        previous_mapping: tuple[str, int, int, int, int] | None = None
        for original_line, content in lines:
            physical_lines = max(1, _physical_line_count(content if content.endswith(("\n", "\r")) else content + "\n"))
            if self.lines_in_file + physical_lines > MAX_OUTPUT_LINES:
                self._write_header(path, original_line, continuation=True)
            output_name = f"ProtoOS_Source_{self.file_number:02}.txt"
            output_line = self.lines_in_file + 1
            written_content = content if content.endswith(("\n", "\r")) else content + "\n"
            self.parts.append(written_content)
            self.lines_in_file += physical_lines
            self.last_source_path = path
            if previous_mapping and previous_mapping[0] == output_name and previous_mapping[2] + 1 == output_line and previous_mapping[4] + 1 == original_line:
                updated = (previous_mapping[0], previous_mapping[1], output_line, previous_mapping[3], original_line)
                self.mappings[path][-1] = updated
                previous_mapping = updated
            else:
                mapping = (output_name, output_line, output_line, original_line, original_line)
                self.mappings[path].append(mapping)
                previous_mapping = mapping

    def finish(self) -> int:
        if self.parts:
            path = self.output_dir / f"ProtoOS_Source_{self.file_number:02}.txt"
            path.write_text("".join(self.parts), encoding="utf-8", newline="")
        return self.file_number


def _excluded_test_line_count(tracked: list[str], root: Path) -> int:
    count = 0
    code_suffixes = SOURCE_SUFFIXES | {".py"}
    for path in tracked:
        suffix = Path(path).suffix.lower()
        parts = path.replace("\\", "/").lower().split("/")
        stem = Path(path).stem.lower()
        if suffix not in code_suffixes:
            continue
        standalone_test = any(part in TEST_SOURCE_DIRS for part in parts[:-1]) or (
            stem in {"test", "tests"}
            or stem.startswith("test_")
            or stem.endswith("_test")
            or stem.endswith("_tests")
        )
        if not standalone_test:
            continue
        with (root / Path(path)).open("r", encoding="utf-8", errors="replace", newline="") as source:
            count += len(source.read().splitlines())
    return count


def _generated_outputs(directory: Path) -> list[Path]:
    return [
        child
        for child in directory.iterdir()
        if child.is_file() and (re.fullmatch(r"ProtoOS_Source_\d+\.txt", child.name) or child.name == "INDEX.txt")
    ]


def _promote_outputs(staging_dir: Path, output_dir: Path) -> None:
    """Replace generated files as a group, rolling back if promotion fails."""
    backup_dir = staging_dir.parent / "previous"
    backup_dir.mkdir()
    old_files = _generated_outputs(output_dir)
    new_files = sorted(staging_dir.iterdir())
    moved_old: list[str] = []
    promoted: list[str] = []
    try:
        for old in old_files:
            os.replace(old, backup_dir / old.name)
            moved_old.append(old.name)
        for new in new_files:
            os.replace(new, output_dir / new.name)
            promoted.append(new.name)
    except OSError:
        for name in promoted:
            (output_dir / name).unlink(missing_ok=True)
        for name in moved_old:
            os.replace(backup_dir / name, output_dir / name)
        raise


def _ensure_output_dir(output_dir: Path) -> None:
    output_dir.mkdir(parents=True, exist_ok=True)


def main() -> int:
    root = _repository_root()
    tracked = sorted(_run_git(root, "ls-files", "-z").split("\0"))
    tracked = [path for path in tracked if path]
    candidates = sorted(path for path in tracked if _is_candidate(path))
    if len(candidates) != len(set(candidates)):
        raise RuntimeError("duplicate source paths discovered")
    if not candidates:
        raise RuntimeError("no eligible tracked implementation files discovered")

    output_dir = root / OUTPUT_DIR_NAME
    _ensure_output_dir(output_dir)
    with tempfile.TemporaryDirectory(prefix=".source-export-", dir=output_dir) as temporary:
        staging_dir = Path(temporary) / "generated"
        staging_dir.mkdir()
        writer = ExportWriter(staging_dir)
        component_counts: dict[str, int] = {}
        exported_lines = 0
        inline_test_lines = 0

        for path in candidates:
            component = path.split("/", 1)[0]
            lines, removed = _source_lines(path, root)
            inline_test_lines += removed
            component_counts[component] = component_counts.get(component, 0) + len(lines)
            exported_lines += len(lines)
            writer.add_file(path, component, lines)

        output_count = writer.finish()
        if set(writer.mappings) != set(candidates):
            missing = sorted(set(candidates) - set(writer.mappings))
            unexpected = sorted(set(writer.mappings) - set(candidates))
            raise RuntimeError(f"source path mismatch: missing={missing}; unexpected={unexpected}")
        mapped_lines = sum(
            original_end - original_start + 1
            for ranges in writer.mappings.values()
            for _, _, _, original_start, original_end in ranges
        )
        if mapped_lines != exported_lines:
            raise RuntimeError(f"source mapping mismatch: mapped {mapped_lines}, exported {exported_lines}")

        output_paths = sorted(staging_dir.glob("ProtoOS_Source_*.txt"))
        if len(output_paths) != output_count:
            raise RuntimeError("output file count does not match generated volumes")
        for output_path in output_paths:
            line_count = len(output_path.read_text(encoding="utf-8").splitlines())
            if line_count > MAX_OUTPUT_LINES:
                raise RuntimeError(f"{output_path.name} has {line_count} lines, above the {MAX_OUTPUT_LINES}-line limit")

        sha = _run_git(root, "rev-parse", "HEAD").strip()
        working_tree = "clean" if not _run_git(root, "status", "--porcelain").strip() else "dirty"
        generated = _datetime.datetime.now(_datetime.timezone.utc).replace(microsecond=0).isoformat()
        excluded_test_lines = _excluded_test_line_count(tracked, root) + inline_test_lines

        index: list[str] = [
            "ProtoOS Consolidated Source Export\n",
            f"Source commit SHA: {sha}\n",
            f"Generated at (UTC): {generated}\n",
            f"Working-tree status: {working_tree}\n",
            f"Original files included: {len(candidates)}\n",
            f"Exported source lines (headers excluded): {exported_lines}\n",
            f"Excluded test source lines: {excluded_test_lines}\n",
            f"Consolidated files: {output_count}\n",
            f"Maximum physical lines per consolidated file: {MAX_OUTPUT_LINES}\n",
            "\n",
            "Component source-line counts:\n",
        ]
        for component in sorted(component_counts):
            index.append(f"  {component}: {component_counts[component]}\n")
        index.extend(["\n", "Original source paths and consolidated output ranges:\n"])
        for path in candidates:
            ranges = writer.mappings.get(path, [])
            rendered = "; ".join(
                f"{filename}:{out_start}-{out_end} (original {src_start}-{src_end})"
                for filename, out_start, out_end, src_start, src_end in ranges
            )
            index.append(f"  {path} -> {rendered}\n")
        (staging_dir / "INDEX.txt").write_text("".join(index), encoding="utf-8", newline="")

        total_bytes = sum(path.stat().st_size for path in staging_dir.iterdir() if path.is_file())
        _promote_outputs(staging_dir, output_dir)
    print(f"Source commit: {sha}")
    print(f"Working tree at generation: {working_tree}")
    print(f"Included files: {len(candidates)}")
    print(f"Exported source lines: {exported_lines}")
    print(f"Excluded test source lines: {excluded_test_lines}")
    print(f"Consolidated files: {output_count}")
    print(f"Total export size: {total_bytes} bytes")
    return 0


if __name__ == "__main__":
    try:
        sys.exit(main())
    except (OSError, RuntimeError, subprocess.CalledProcessError) as error:
        print(f"export_source: {error}", file=sys.stderr)
        sys.exit(1)
