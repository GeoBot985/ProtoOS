"""Small, explicit INT 21h compatibility handler for selected DOS calls."""

from __future__ import annotations

from dataclasses import dataclass, field

from unicorn.x86_const import UC_X86_REG_AH, UC_X86_REG_AL, UC_X86_REG_DX, UC_X86_REG_DL, UC_X86_REG_DS

from .host import HostInputExhausted, HostServices


class DosServiceError(Exception):
    pass


@dataclass
class DosInt21:
    uc: object
    host: HostServices
    max_string_bytes: int = 4096
    calls: list[int] = field(default_factory=list)
    exit_requested: bool = False

    def handle(self, interrupt_number: int) -> None:
        if interrupt_number != 0x21:
            raise DosServiceError(f"unsupported software interrupt INT {interrupt_number:02X}h")

        ah = self.uc.reg_read(UC_X86_REG_AH)
        self.calls.append(ah)
        if ah == 0x01:
            try:
                value = self.host.read_char()
            except HostInputExhausted as exc:
                raise DosServiceError(str(exc)) from exc
            self.host.write(bytes((value,)))
            self.uc.reg_write(UC_X86_REG_AL, value)
        elif ah == 0x02:
            value = self.uc.reg_read(UC_X86_REG_DL) & 0xFF
            self.host.write(bytes((value,)))
            self.uc.reg_write(UC_X86_REG_AL, value)
        elif ah == 0x09:
            self._write_dollar_string()
            self.uc.reg_write(UC_X86_REG_AL, 0x24)
        elif ah == 0x4C:
            code = self.uc.reg_read(UC_X86_REG_AL) & 0xFF
            self.host.terminate(code)
            self.exit_requested = True
            self.uc.emu_stop()
        else:
            raise DosServiceError(f"unsupported DOS INT 21h function AH={ah:02X}h")

    def _write_dollar_string(self) -> None:
        segment = self.uc.reg_read(UC_X86_REG_DS) & 0xFFFF
        offset = self.uc.reg_read(UC_X86_REG_DX) & 0xFFFF
        address = (segment << 4) + offset
        data = bytearray()
        for delta in range(self.max_string_bytes):
            current = offset + delta
            if current > 0xFFFF:
                raise DosServiceError("AH=09h string crossed the 16-bit offset boundary")
            try:
                byte = self.uc.mem_read(address + delta, 1)[0]
            except Exception as exc:
                raise DosServiceError(f"AH=09h could not read DS:DX: {exc}") from exc
            if byte == ord("$"):
                self.host.write(bytes(data))
                return
            data.append(byte)
        raise DosServiceError(f"AH=09h string has no '$' terminator within {self.max_string_bytes} bytes")
