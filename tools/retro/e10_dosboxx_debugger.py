#!/usr/bin/env python3
"""Drive DOSBox-X's documented loopback debugger MCP control protocol."""

from __future__ import annotations

import argparse
import json
import socket
import subprocess
import sys
from datetime import datetime, timezone
from pathlib import Path


def utc_now() -> str:
    return datetime.now(timezone.utc).isoformat(timespec="milliseconds")


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--exe", required=True, type=Path, help="DOSBox-X executable")
    parser.add_argument("--config", required=True, type=Path, help="isolated DOSBox-X config")
    parser.add_argument("--cwd", required=True, type=Path, help="disposable emulator working directory")
    parser.add_argument("--transcript", required=True, type=Path, help="JSONL request/response transcript")
    parser.add_argument("--port", type=int, default=58991)
    args = parser.parse_args()

    transcript = args.transcript.open("w", encoding="utf-8", newline="\n")
    proc: subprocess.Popen[bytes] | None = None
    listener = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
    listener.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
    listener.bind(("127.0.0.1", args.port))
    listener.listen(1)
    listener.settimeout(30)

    try:
        proc = subprocess.Popen(
            [
                str(args.exe),
                "-conf",
                str(args.config),
                "-fastlaunch",
                "-console",
                "-log-int21",
                "-log-fileio",
            ],
            cwd=args.cwd,
        )
        print(f"[{utc_now()}] emulator_pid={proc.pid}; waiting for loopback debugger on 127.0.0.1:{args.port}", flush=True)
        connection, peer = listener.accept()
        print(f"[{utc_now()}] debugger_connected peer={peer}", flush=True)
        connection.settimeout(30)
        buffer = bytearray()
        sequence = 0

        def request(kind: str, payload: str = "") -> list[str]:
            nonlocal sequence, buffer
            sequence += 1
            request_id = str(sequence)
            suffix = f" {payload}" if payload else ""
            wire_request = f"REQ {request_id} {kind}{suffix}\n".encode("ascii")
            connection.sendall(wire_request)
            marker = f"END {request_id}\n".encode("ascii")
            while marker not in buffer:
                chunk = connection.recv(65536)
                if not chunk:
                    raise ConnectionError("DOSBox-X closed the debugger control socket")
                buffer.extend(chunk)
            boundary = buffer.index(marker)
            raw = bytes(buffer[:boundary])
            del buffer[: boundary + len(marker)]
            lines = raw.decode("utf-8", errors="replace").splitlines()
            record = {"timestamp_utc": utc_now(), "request": f"{kind} {payload}".strip(), "response": lines}
            transcript.write(json.dumps(record, ensure_ascii=False) + "\n")
            transcript.flush()
            print(f"[{utc_now()}] > {kind} {payload}".rstrip(), flush=True)
            for line in lines:
                print(line, flush=True)
            return lines

        request("PING")

        print(f"[{utc_now()}] type debugger commands (CPU, BPINT 31, RUN, BREAK); type :quit to stop", flush=True)
        while True:
            try:
                text = input("e10> ").strip()
            except EOFError:
                text = ":quit"
            if not text:
                continue
            if text == ":quit":
                break
            if text == ":break":
                request("BREAK")
            elif text == ":ping":
                request("PING")
            else:
                request("EXEC", text)
        connection.close()
        return 0
    except (OSError, TimeoutError, ConnectionError) as exc:
        print(f"[{utc_now()}] ERROR: {type(exc).__name__}: {exc}", file=sys.stderr, flush=True)
        return 1
    finally:
        listener.close()
        transcript.close()
        if proc is not None and proc.poll() is None:
            proc.terminate()
            try:
                proc.wait(timeout=5)
            except subprocess.TimeoutExpired:
                proc.kill()
                proc.wait()


if __name__ == "__main__":
    raise SystemExit(main())
