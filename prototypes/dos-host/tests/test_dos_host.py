from __future__ import annotations

import subprocess
import sys
from pathlib import Path

import pytest

from dos_host import DosExecutionError, run_com
from dos_host.host import BufferedHost


ROOT = Path(__file__).resolve().parents[1]
EXAMPLES = ROOT / "examples"


@pytest.fixture(scope="session", autouse=True)
def assemble_examples() -> None:
    subprocess.run([sys.executable, str(ROOT / "build_example.py")], check=True)


def execute(name: str, input_bytes: bytes = b""):
    host = BufferedHost(input_bytes=input_bytes)
    result = run_com(EXAMPLES / name, host)
    return host, result


def test_a_real_com_is_assembled_and_executes_guest_instructions() -> None:
    image = (EXAMPLES / "hello.com").read_bytes()
    assert image.startswith(b"\xba")  # assembled MOV DX,imm16 at the real entry point
    host, result = execute("hello.com", b"G")
    assert host.output == b"Enter your initial: GHello, G!\r\n"
    assert result.exit_code == 0
    assert result.instruction_count > 10
    assert result.int21_calls == (0x09, 0x01, 0x09, 0x02, 0x02, 0x09, 0x4C)


def test_b_ah09_and_ah02_write_guest_bytes() -> None:
    host, result = execute("output.com")
    assert host.output == b"Output test: !"
    assert result.exit_code == 0
    assert result.int21_calls == (0x09, 0x02, 0x4C)


@pytest.mark.parametrize(("character", "expected"), [(b"G", b"Enter your initial: GHello, G!\r\n"), (b"A", b"Enter your initial: AHello, A!\r\n")])
def test_c_two_inputs_produce_distinct_responses(character: bytes, expected: bytes) -> None:
    host, result = execute("hello.com", character)
    assert host.output == expected
    assert result.exit_code == 0


def test_d_guest_nonzero_exit_status_is_reported_and_engine_releases() -> None:
    for _ in range(2):
        host, result = execute("exit-code.com")
        assert result.exit_code == host.exit_code == 7


def test_e_unsupported_dos_function_fails_explicitly() -> None:
    host = BufferedHost()
    with pytest.raises(DosExecutionError, match=r"unsupported DOS INT 21h function AH=30h"):
        run_com(EXAMPLES / "unsupported.com", host)
    assert host.exit_code is None


def test_e2_unsupported_interrupt_fails_explicitly() -> None:
    host = BufferedHost()
    with pytest.raises(DosExecutionError, match=r"unsupported software interrupt INT 10h"):
        run_com(EXAMPLES / "unsupported-interrupt.com", host)
    assert host.exit_code is None


def test_f_runaway_guest_is_stopped_by_instruction_limit() -> None:
    host = BufferedHost()
    with pytest.raises(DosExecutionError, match="instruction limit exceeded"):
        run_com(EXAMPLES / "runaway.com", host, instruction_limit=500)
    assert host.exit_code is None


def test_f2_runaway_guest_is_stopped_by_active_execution_time_limit() -> None:
    host = BufferedHost()
    with pytest.raises(DosExecutionError, match=r"guest execution time limit exceeded \(10000 microseconds\)"):
        run_com(EXAMPLES / "runaway.com", host, instruction_limit=100_000, timeout_us=10_000)
    assert host.exit_code is None


def test_g_output_and_exit_are_repeatable() -> None:
    observed = [execute("hello.com", b"Z") for _ in range(3)]
    assert len({(bytes(host.output), result.exit_code, result.int21_calls) for host, result in observed}) == 1
