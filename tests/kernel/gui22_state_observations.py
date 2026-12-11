"""Independent checks for raw GUI-22 protected x87/SSE observations."""
from __future__ import annotations

import re


PREFIX = "GUI22|STATE-TEST|"


def _records(text: str, section: str) -> list[dict[str, int]]:
    rows: list[dict[str, int]] = []
    current: dict[str, int] | None = None
    for line in text.splitlines():
        match = re.fullmatch(re.escape(PREFIX + section + "|") + r"([A-Z0-9-]+)\|([0-9a-fA-F]+)", line)
        if not match:
            continue
        key, value = match.group(1), int(match.group(2), 16)
        if key == "CONTEXT":
            current = {"CONTEXT": value}
            rows.append(current)
        elif key.endswith("-QWORD") and current is not None:
            current.setdefault(key + "_VALUES", []).append(value)
            current[key] = value
        elif current is not None:
            current[key] = value
    return rows


def validate_state_test_observations(text: str) -> dict[str, object]:
    """Validate guest-captured initial state and independently checked kernel state."""
    initial = _records(text, "INITIAL")
    kernel = _records(text, "KERNEL-RETURN")
    if not initial or not kernel:
        raise ValueError("missing raw protected-state observations")

    required_initial = {"CONTEXT", "CW", "FSW", "FTW", "MXCSR", "DIRECT-CW", "DIRECT-MXCSR",
                        "XMM0-QWORD", "XMM1-QWORD"}
    by_context: dict[int, list[dict[str, int]]] = {0: [], 1: []}
    for row in initial:
        context = row["CONTEXT"]
        if context not in by_context:
            raise ValueError(f"unexpected initial-state context {context}")
        if required_initial - row.keys():
            raise ValueError(f"incomplete initial-state record for context {context}")
        xmm_zero = (row.get("XMM0-QWORD_VALUES") == [0, 0]
                    and row.get("XMM1-QWORD_VALUES") == [0, 0])
        if (row["CW"], row["FSW"], row["FTW"], row["MXCSR"], row["DIRECT-CW"],
            row["DIRECT-MXCSR"]) != (0x037F, 0, 0, 0x1F80, 0x037F, 0x1F80) or not xmm_zero:
            raise ValueError(f"context {context} began with non-sanitized x87/SSE state: {row}")
        by_context[context].append(row)
    if any(not rows for rows in by_context.values()):
        raise ValueError("initial x87/SSE state was not observed for both protected contexts")

    kernel_by_context: dict[int, list[dict[str, int]]] = {0: [], 1: []}
    required_kernel = {"CONTEXT", "CHECKS", "FAILURES", "CW", "MXCSR"}
    for row in kernel:
        context = row["CONTEXT"]
        if context not in kernel_by_context or required_kernel - row.keys():
            raise ValueError(f"incomplete or unexpected kernel-return state record: {row}")
        if row["CHECKS"] == 0 or row["FAILURES"] != 0:
            raise ValueError(f"kernel x87/SSE state restoration failed: {row}")
        if (row["CW"], row["MXCSR"]) != (0x077F, 0x3F80):
            raise ValueError(f"kernel x87/SSE sentinel was not restored: {row}")
        kernel_by_context[context].append(row)
    if any(not rows for rows in kernel_by_context.values()):
        raise ValueError("kernel x87/SSE return state was not checked for both protected contexts")
    return {
        "initial_state": {str(context): {"observations": len(rows), "cw": 0x037F,
                                          "mxcsr": 0x1F80, "direct_cw": 0x037F,
                                          "direct_mxcsr": 0x1F80, "x87_status": 0,
                                          "x87_tag": 0, "xmm0_xmm1_zero": True}
                          for context, rows in by_context.items()},
        "kernel_return_state": {str(context): {"checks": sum(row["CHECKS"] for row in rows),
                                                "failures": sum(row["FAILURES"] for row in rows),
                                                "cw": 0x077F, "mxcsr": 0x3F80}
                                for context, rows in kernel_by_context.items()},
    }
