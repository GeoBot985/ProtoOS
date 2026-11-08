"""Temporary host I/O boundary for the DOS Host experiment."""

from __future__ import annotations

from dataclasses import dataclass, field
from typing import Protocol


class HostServices(Protocol):
    def read_char(self) -> int: ...
    def write(self, data: bytes) -> None: ...
    def terminate(self, exit_code: int) -> None: ...


class HostInputExhausted(Exception):
    """Raised when DOS asks for a character but host input has ended."""


@dataclass
class BufferedHost:
    """Deterministic host used by automated tests."""

    input_bytes: bytes = b""
    output: bytearray = field(default_factory=bytearray)
    exit_code: int | None = None
    _position: int = 0

    def read_char(self) -> int:
        if self._position >= len(self.input_bytes):
            raise HostInputExhausted("DOS requested input after the host input stream ended")
        value = self.input_bytes[self._position]
        self._position += 1
        return value

    def write(self, data: bytes) -> None:
        self.output.extend(data)

    def terminate(self, exit_code: int) -> None:
        self.exit_code = exit_code & 0xFF


class ConsoleHost:
    """Ordinary console host; DOS guest bytes go to stdout only."""

    def __init__(self) -> None:
        import sys

        self._stdin = sys.stdin.buffer
        self._stdout = sys.stdout.buffer
        self.exit_code: int | None = None

    def read_char(self) -> int:
        import os

        if os.name == "nt":
            import msvcrt

            byte = msvcrt.getch()
            if byte in (b"\x00", b"\xe0"):
                msvcrt.getch()
                raise HostInputExhausted("extended console keys are not DOS character input")
            return byte[0]
        if self._stdin.isatty():
            import termios
            import tty

            fd = self._stdin.fileno()
            old = termios.tcgetattr(fd)
            try:
                tty.setraw(fd)
                byte = self._stdin.read(1)
            finally:
                termios.tcsetattr(fd, termios.TCSADRAIN, old)
        else:
            byte = self._stdin.read(1)
        if not byte:
            raise HostInputExhausted("end of host input while DOS function AH=01h was waiting")
        return byte[0]

    def write(self, data: bytes) -> None:
        self._stdout.write(data)
        self._stdout.flush()

    def terminate(self, exit_code: int) -> None:
        self.exit_code = exit_code & 0xFF
