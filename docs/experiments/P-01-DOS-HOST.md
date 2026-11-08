# P-01 — Independent DOS Host Prototype

**Result:** PASS for the bounded P-01 specimen and acceptance criteria A–H.
**Scope:** A genuine 16-bit DOS `.COM` program running as a Windows-hosted application through Unicorn Engine. This is an isolated experiment, not a ProtoOS implementation or approved system interface.

## Governance and scope

Read before implementation: `AGENTS.md`, the Founding Charter, Architecture Decisions, Open Questions, Development Plan and Prototype Portfolio. The applicable decisions are AD-005 (evidence-led bounded prototypes), AD-008 (core/auxiliary boundary philosophy only), and AD-009 (independent prototype portfolio before OS implementation). This owner-authorised P-01 run changes none of them and promotes no interface to a permanent contract. Kernel work, Wine integration and OS construction were out of scope.

## Host and pinned tools

| Component | Observed configuration |
|---|---|
| Host | Windows 11 x64 |
| Python | 3.12.10, isolated virtual environment |
| Unicorn Engine | Python package 2.1.4 (pinned in `pyproject.toml` and `requirements.txt`) |
| pytest | 8.4.2 |
| setuptools | 80.9.0 |
| NASM | 2.16.01 from the already-installed Ubuntu-24.04 WSL distribution; the prototype's builder falls back to that distribution when native `nasm` is absent |

No OS/kernel source, WSL feature, Windows feature or heavyweight runtime was installed for this experiment. The generated `.COM` files and Python environment are ignored by Git. Full observed version and command output is preserved in [`prototypes/dos-host/evidence/verification-2026-11-08.txt`](../../prototypes/dos-host/evidence/verification-2026-11-08.txt).

## Specimen and execution path

`prototypes/dos-host/examples/hello.asm` is assembled by NASM as a raw `.COM` image. It displays a prompt using DOS `INT 21h/AH=09h`, requests one character using `AH=01h`, performs guest `INC BL`/`DEC BL` instructions on the input value, emits `Hello, `, the character, `!` and CRLF through guest DOS calls, then exits through `AH=4Ch` with AL=0. A second input produces the corresponding response. Expected guest output for input `G` is `Enter your initial: GHello, G!\r\n`.

The runner reads the image as bytes, maps a bounded 1 MiB x86 real-mode memory region in Unicorn, builds a small PSP at segment 1000h, loads bytes at CS:0100h, initializes CS/DS/ES/SS, IP and SP, and begins emulation at the specimen entry point. Unicorn executes the machine instructions and raises software interrupts to the Python DOS handler. The temporary host object supplies only one-byte input, byte output and exit reporting. The runner records executed instructions and supported DOS calls; it stops on unsupported calls, invalid memory access, a 100,000-instruction limit or a two-second active guest-execution limit. Host service time (including waiting for keyboard input) is excluded from that execution-time budget. Hooks are deleted after execution so the Unicorn engine finalizer can release its native engine resources.

Only DOS functions `AH=01h`, `02h`, `09h` and `4Ch` on `INT 21h` are supported. Any other interrupt or DOS function fails explicitly. No guest DOS file API or direct host filesystem/device/process access is exposed through the adapter.

## Reproduction

From PowerShell in `prototypes/dos-host`:

```powershell
py -3.12 -m venv .venv
.\.venv\Scripts\python.exe -m pip install -r requirements.txt
.\.venv\Scripts\python.exe -m pip install --no-deps -e .
.\verify.ps1
.\.venv\Scripts\python.exe -m dos_host run examples\hello.com
```

The last command is interactive: type a character at the prompt. If NASM is installed natively, it is used from PATH; otherwise the builder calls `wsl.exe -d Ubuntu-24.04 -- nasm` and translates the source/output path to the WSL drive mount. `verify.ps1 -Interactive` runs the interactive demo after build and automated tests. It does not install dependencies.

### Recorded commands and results

| Activity | Command | Result |
|---|---|---|
| Build real raw binaries | `.venv\Scripts\python.exe build_example.py` | **PASS** — six NASM `.COM` specimens assembled; NASM 2.16.01 identified |
| Automated A–G cases | `.\verify.ps1` (build plus `pytest -q --tb=short -p no:faulthandler`) | **PASS** — 10 tests passed, exit 0 |
| Interactive H | `.venv\Scripts\python.exe -m dos_host run examples\hello.com`, type `G` into the active terminal | **PASS** — prompt displayed, guest echoed `G`, displayed `Hello, G!` followed by CRLF, process exited 0. Input was sent after the prompt had waited longer than two seconds, also checking that host input wait does not consume the guest execution-time budget. |
| Repeatability | Automated tests execute the specimen with repeated identical input and compare output, exit status and DOS-call trace | **PASS** |

`pytest`'s Windows faulthandler can print `Windows fatal exception: access violation` at `mem_map` even while Unicorn handles its expected first-chance access violations for reserved executable pages. The repeatable verification command disables that reporting plugin for this prototype test process; test exit status and assertions remain enabled. See the [upstream Unicorn Engine discussion](https://github.com/unicorn-engine/unicorn/issues/2264) and [Unicorn FAQ](https://github.com/unicorn-engine/unicorn/blob/master/docs/FAQ.md). Without that option, the suite was also observed to finish with all tests passing and exit status 0, but emitted the misleading access-violation diagnostics.

## Acceptance matrix

| Test | Status | Evidence |
|---|---|---|
| A — Genuine assembled executable executes guest instructions and reaches DOS calls | **PASS** | NASM output is loaded as bytes; test asserts actual output, guest instruction count and `INT 21h` sequence. |
| B — `AH=09h` and `AH=02h` output | **PASS** | Exact output bytes asserted. |
| C — Two inputs produce corresponding responses | **PASS** | `G` and `A` specimens produce their respective output. |
| D — Nonzero termination and engine cleanup | **PASS** | `AH=4Ch` exit code 7 observed on two sequential executions; hooks are removed after each run. |
| E — Unsupported DOS function and software interrupt | **PASS** | `AH=30h` and `INT 10h` fail with explicit diagnostics and no fabricated exit code. |
| F — Invalid/runaway work bounded | **PASS** | Infinite loop is stopped by instruction limit; separate assertion checks active execution-time limit. |
| G — Repeatable output and lifecycle | **PASS** | Three identical runs compare equal on output, exit status and call trace. |
| H — Interactive demonstration | **PASS** | Active terminal interaction with input `G` produced echoed input, guest response and exit code 0. |

The recorded automated output and concise interactive-session transcript are in `prototypes/dos-host/evidence/verification-2026-11-08.txt`. The actual `.COM` outputs are build products and are not committed.

## Findings: requirements versus DOS-specific mechanisms

### Behaviours an application expects from this DOS specimen

- A finite executable image must enter at a defined instruction with a coherent initial machine state.
- The specimen needs writable memory for its small data and stack use, one-byte console input, byte output, and a process result/termination event.
- Execution must resume after a serviced software interrupt and stop on termination or a reported fault.

These are observed needs of this DOS workload. This experiment does **not** establish which ProtoOS module provides them, their permanent ABI, or whether any implementation belongs in the kernel or an auxiliary service.

### DOS-specific and emulator-specific choices

- Real-mode segment registers, `.COM` entry at offset 0100h, a PSP, and `INT 21h` function numbers are DOS conventions, not ProtoOS architecture requirements.
- Unicorn provides CPU instruction emulation and guest memory mapping. It does not provide DOS services, a DOS filesystem, BIOS, hardware devices, process isolation, or a hardened sandbox.
- The Python handler and console adapter are temporary Windows-host implementation choices. `AH=09h` `$`-string rules and `AH=01h` echo behavior are compatibility semantics for this limited specimen.
- The initial register/PSP state is sufficient for the assembled specimens only; the prototype is not a complete DOS loader.

### Limits and safety

The guest is not isolated by hardware privilege or a security boundary. Safety is limited to the emulated address space, a maximum image size, bounded DOS string scans, instruction/time limits and the intentionally tiny interrupt surface. The specimen cannot request DOS file services, and unsupported DOS calls terminate explicitly. No boot process, DOS shell, disk, BIOS, graphics, relocation, multitasking, privilege isolation or external DOS binary compatibility is claimed. Performance, memory overhead, power consumption, exception fidelity, other DOS versions and other CPU emulators were not measured.

## Disposition

- **REUSABLE CODE:** No production ProtoOS code is recommended for adoption. The experiment code may be reused as isolated lab tooling to repeat the same demonstration.
- **REUSABLE DESIGN:** For disposable experiments, keep the guest compatibility handler separate from host input/output/lifecycle operations; inject a deterministic buffered host for tests; bound guest execution and fail explicitly for unsupported calls.
- **KNOWLEDGE ONLY:** A real assembled guest can exercise a small input/output/termination path without constructing an OS or DOS shell. The observed guest behavior is achievable via a CPU emulator plus a deliberately narrow host adapter.
- **INCONCLUSIVE:** This gives no evidence for native ProtoOS CPU execution, process isolation, privilege placement, service topology, permanent interfaces, production use of Unicorn, or how much of DOS can be supported economically.

## Changed paths and review state

Implementation is isolated under `prototypes/dos-host/`; the findings are recorded here, with navigation updates in `PROJECT_STATUS.md` and `PROTOTYPE_PORTFOLIO.md`. The pushed commit SHA is included in the completion handoff so this evidence can be inspected against its exact source revision.
