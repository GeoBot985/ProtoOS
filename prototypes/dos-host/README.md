# P-01 — Independent DOS Host Prototype

This isolated experiment executes a genuine 16-bit x86 `.COM` image using Unicorn Engine and supplies only a temporary `INT 21h` host adapter. It is not ProtoOS and proposes no permanent system interface.

## Setup

Use Python 3.11–3.13 and NASM (the recorded Windows setup uses NASM 2.16.01 from its existing Ubuntu 24.04 WSL distribution; NASM 3.02 also supports the used instructions). Create an isolated environment:

```powershell
py -3.12 -m venv .venv
.\.venv\Scripts\python.exe -m pip install -r requirements.txt
.\.venv\Scripts\python.exe -m pip install --no-deps -e .
```

The build helper uses `nasm` from PATH or falls back to `wsl.exe -d Ubuntu-24.04 -- nasm`. Set `NASM_EXE` to use a particular Windows NASM executable. Verify `nasm -v` (or the corresponding WSL command) and do not commit the virtual environment or generated `.COM` file.

## Build and run

```powershell
.\.venv\Scripts\python.exe build_example.py
.\.venv\Scripts\python.exe -m dos_host run examples/hello.com
```

Type one character at the prompt. DOS function AH=01h reads and echoes that byte immediately; the guest then executes real CPU instructions, displays a response containing the character and exits through AH=4Ch.

## Automated tests

Run the repeatable build and test entry point:

```powershell
.\verify.ps1
```

The tests assemble and execute the real guest and cover output functions AH=02h/09h, two input values, nonzero termination, unsupported calls and interrupts, bounded runaway execution, active execution time limits and deterministic repetition. `verify.ps1` disables pytest's faulthandler plugin because Unicorn's Windows implementation intentionally triggers first-chance access violations while committing reserved code pages; see the experiment report for the upstream issue. This avoids misleading diagnostic dumps while retaining normal test failure/exit reporting.

To run the interactive console demonstration after the tests, use `.\verify.ps1 -Interactive` (or invoke the `dos_host run` command directly). Enter a character at the prompt.

## Deliberate limitations

- One single-segment `.COM` image, loaded at CS:0100h with a small PSP and conventional segment setup.
- Only INT 21h AH=01h, 02h, 09h and 4Ch are implemented.
- Program size, emulated memory, string scanning, instruction count and execution time are bounded.
- No BIOS hardware model, disk/file services, DOS shell, relocation, scheduler, privilege isolation or hardened sandbox is provided.
- Guest host access is limited to the temporary input/output/termination adapter; unsupported interrupts fail explicitly.

See `docs/experiments/P-01-DOS-HOST.md` for evidence and findings.
