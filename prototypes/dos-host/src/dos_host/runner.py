"""Bounded 16-bit .COM loader and execution loop using Unicorn Engine."""

from __future__ import annotations

from dataclasses import dataclass
from pathlib import Path
from time import monotonic

from unicorn import Uc, UcError, UC_ARCH_X86, UC_HOOK_CODE, UC_HOOK_INTR, UC_HOOK_MEM_INVALID, UC_MODE_16, UC_PROT_ALL
from unicorn.x86_const import UC_X86_REG_CS, UC_X86_REG_DS, UC_X86_REG_ES, UC_X86_REG_EIP, UC_X86_REG_ESP, UC_X86_REG_SS

from .dos import DosInt21, DosServiceError
from .host import ConsoleHost, HostServices

MEMORY_BASE = 0x10000
MEMORY_SIZE = 0x100000
LOAD_SEGMENT = 0x1000
COM_OFFSET = 0x0100
MAX_COM_SIZE = 0xFF00
DEFAULT_INSTRUCTION_LIMIT = 100_000
DEFAULT_TIMEOUT_US = 2_000_000


class DosExecutionError(Exception):
    """Controlled DOS guest, service, or resource-limit failure."""


@dataclass(frozen=True)
class ExecutionResult:
    exit_code: int
    instruction_count: int
    int21_calls: tuple[int, ...]


class DosHost:
    """Run one conventional, single-segment DOS .COM image."""

    def __init__(self, host: HostServices, *, instruction_limit: int = DEFAULT_INSTRUCTION_LIMIT,
                 timeout_us: int = DEFAULT_TIMEOUT_US, memory_size: int = MEMORY_SIZE,
                 max_com_size: int = MAX_COM_SIZE) -> None:
        if instruction_limit <= 0 or timeout_us <= 0:
            raise ValueError("instruction and time limits must be positive")
        self.host = host
        self.instruction_limit = instruction_limit
        self.timeout_us = timeout_us
        self.memory_size = memory_size
        self.max_com_size = min(max_com_size, MEMORY_BASE + memory_size - ((LOAD_SEGMENT << 4) + COM_OFFSET))

    def run_bytes(self, image: bytes) -> ExecutionResult:
        if not image:
            raise DosExecutionError("empty .COM image")
        if len(image) > self.max_com_size:
            raise DosExecutionError(f".COM image is {len(image)} bytes; limit is {self.max_com_size}")

        uc = Uc(UC_ARCH_X86, UC_MODE_16)
        uc.mem_map(MEMORY_BASE, self.memory_size, UC_PROT_ALL)
        psp_address = LOAD_SEGMENT << 4
        psp = bytearray(256)
        psp[0:2] = b"\xCD\x20"
        psp[2:4] = b"\x00\x20"
        psp[0x80] = 0
        psp[0x81] = 0x0D
        uc.mem_write(psp_address, bytes(psp))
        uc.mem_write(psp_address + COM_OFFSET, image)

        for register in (UC_X86_REG_CS, UC_X86_REG_DS, UC_X86_REG_ES, UC_X86_REG_SS):
            uc.reg_write(register, LOAD_SEGMENT)
        uc.reg_write(UC_X86_REG_EIP, COM_OFFSET)
        uc.reg_write(UC_X86_REG_ESP, 0xFFFE)

        dos = DosInt21(uc, self.host)
        faults: list[str] = []
        count = 0
        execution_started = 0.0
        host_service_seconds = 0.0

        def on_interrupt(engine: Uc, number: int, _user_data: object) -> None:
            nonlocal host_service_seconds
            service_started = monotonic()
            try:
                dos.handle(number)
            except DosServiceError as exc:
                faults.append(str(exc))
                engine.emu_stop()
            finally:
                # Host input can legitimately block for minutes. It is not guest
                # CPU execution and must not consume the emulation time budget.
                host_service_seconds += monotonic() - service_started

        def on_instruction(engine: Uc, _address: int, _size: int, _user_data: object) -> None:
            nonlocal count
            count += 1
            active_seconds = monotonic() - execution_started - host_service_seconds
            if active_seconds > self.timeout_us / 1_000_000:
                faults.append(f"guest execution time limit exceeded ({self.timeout_us} microseconds)")
                engine.emu_stop()

        def on_invalid_memory(_engine: Uc, access: int, address: int, size: int, value: int, _data: object) -> bool:
            faults.append(f"invalid guest memory access type={access} address=0x{address:X} size={size} value=0x{value:X}")
            return False

        hooks = [
            uc.hook_add(UC_HOOK_INTR, on_interrupt),
            uc.hook_add(UC_HOOK_CODE, on_instruction),
            uc.hook_add(UC_HOOK_MEM_INVALID, on_invalid_memory),
        ]
        begin = (LOAD_SEGMENT << 4) + COM_OFFSET
        execution_started = monotonic()
        try:
            # Apply the wall-time limit from an instruction hook so time spent
            # waiting in a host service is excluded. The instruction limit remains
            # an independent hard stop.
            uc.emu_start(begin, MEMORY_BASE + self.memory_size, timeout=0, count=self.instruction_limit)
        except UcError as exc:
            if faults:
                raise DosExecutionError(faults[-1]) from exc
            raise DosExecutionError(f"Unicorn stopped guest execution: {exc}") from exc
        finally:
            # Unregister callbacks that close over guest state so the Uc object's
            # finalizer can close its native engine promptly after this call.
            for hook in hooks:
                uc.hook_del(hook)

        if faults:
            raise DosExecutionError(faults[-1])
        if not dos.exit_requested:
            if count >= self.instruction_limit:
                raise DosExecutionError(f"guest instruction limit exceeded ({self.instruction_limit})")
            raise DosExecutionError("guest stopped without DOS termination")
        exit_code = getattr(self.host, "exit_code", None)
        if exit_code is None:
            raise DosExecutionError("host termination service did not record an exit code")
        return ExecutionResult(exit_code, count, tuple(dos.calls))


def run_com(path: str | Path, host: HostServices | None = None, **limits: int) -> ExecutionResult:
    file_path = Path(path)
    try:
        image = file_path.read_bytes()
    except OSError as exc:
        raise DosExecutionError(f"cannot read guest image {file_path}: {exc}") from exc
    return DosHost(host or ConsoleHost(), **limits).run_bytes(image)
