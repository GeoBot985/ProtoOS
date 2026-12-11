# PROTOOS-POLISH-03 evidence index

This directory preserves the source, run manifests, raw serial/QMP traces, fixtures, validator output and diagnostic failures for the execution remediation. The assessment and finding dispositions are in [`PROTOOS-POLISH-03-RESULTS.md`](../../audit/remediation/PROTOOS-POLISH-03-RESULTS.md).

## Source identities

- Starting implementation revision: `42f5ae28fd941c0e326c6823c3fbc6b30bb19e01`.
- Original remediation acceptance before final feature-gate and specimen-only edits: `1936c01cd1aed9a5081493e896f712bfc535f02b`.
- Final implementation revision: `ef08b3197ec621be492f850e6f146b62ec6f29d8` (tree `2bd03afefdd675c9a0eca6c6de77bc49e2d1aea7`).
- The reports/status/evidence-index commit follows the tested source and does not modify implementation.

## Evidence layout

- [`baseline/`](baseline/) — exact-source baseline reproduction, paired-window diagnostics, old fixture failures, flag/dispatch traces, and recovered fixture-generation material. The old fixture's removed marker dependency is diagnostic evidence, not a passing run.
- [`final/`](final/) — accepted regression matrix and final-source reruns. In particular:
  - `gui22-final-source/` holds the final-source desktop normal/test build manifests, completed 20-cycle state/lifecycle run, distinct-context CPU-state fixture, invalid-RIP/RSP and budget-relaunch cases, and earlier no-RAM-disk failure attempts.
  - `gui22-direct-preemption-ef08/` holds the final-source direct/preemption package and validator output.
  - `gui22-desktop-ef08/` is the self-contained offline desktop validation package; `offline-desktop-validation.json` records `PASS` for the final source and desktop profile.
  - `m02/`, `m03/`, `r11/`, `gui20*`, `gui21*`, `gui07*`, `gui08`–`gui11`, and `normal-gui-qmp*` retain the corresponding integrated runs.
- `final/kernel-host-tests-ef08.log` and `final/gui-host-tests-ef08.log` are the host regressions from the final implementation source.
- `final/gui-fmt-check-ef08.log` records the formatter check's existing three-hunk failure in `gui/src/applications/dos.rs`.

## Reading the GUI22 evidence

For exact-source validation, begin with the `.provenance.json`, `.validation.json`, `.steps.jsonl`, and `.serial.log` files named `gui22-state-dual-pattern-ef08-r2` in `final/gui22-final-source/`. The boot image hash, GUI22 test-only effective features, explicit FAT fixture hash, source SHA/tree, and validation summary are in the provenance/validation pair. `gui22-direct-preemption-ef08/summary.json` provides the 8-run validator result, including the QEMU baseline and both timer cases. The separate `normal-gui22-build-result-ef08.json` records only `kernel/gui22-desktop`.

The first final-source desktop attempts omitted `S01_RAMDISK_PATH`; their manifests show `ramdisk_sha256: null` and the launch-without-peer-progress timeout. They are retained as setup diagnostics, not accepted regressions. The accepted runs use FAT image SHA-256 `ea8fd0d53635bd4efb13dba168ec768a8d671be1978aeccde29c926b3931cfc6`. The final production image is `gui22-final-source/normal-gui22-production-ef08.m01-bios.img`, SHA-256 `f48db144b6e33414921b1de3d5041325ab8dd5198db7f0bb93b041184ba57df6`; it was built with only `kernel/gui22-desktop`. An early combined CPU-state run used a timer fixture without the CPU-state observation marker; the unchanged validator rejected missing raw observations. The regenerated fixture enabled both timer preemption and CPU-state capture and passed all checks.

The QEMU host working-set measurements are process-level observations from the bounded run. No calibrated energy, physical-device, or general efficiency evidence is present.

## Recovering the archived raw bundle

The bulky original bundle is preserved in the owner machine's sibling archive at `../ProtoOS-POLISH-03-archive/PROTOOS-POLISH-03-evidence.zip`. Its SHA-256 is `4563a099bd57da0b55eaad03cea6cb3fc6bc374795904f0b63e4b4db289eac94`; it contains 1,165 files and 593,824,102 uncompressed bytes. The per-file manifest is retained here as [`ARCHIVE-MANIFEST.json`](ARCHIVE-MANIFEST.json). The ZIP passed `testzip`, and a complete extraction was checked against every manifest size and SHA-256 before raw files were removed from this active tree.

To recover a separate inspection copy in PowerShell from the repository root:

```powershell
$archive = Join-Path (Split-Path (Get-Location) -Parent) 'ProtoOS-POLISH-03-archive\PROTOOS-POLISH-03-evidence.zip'
$recovery = Join-Path (Split-Path (Get-Location) -Parent) 'ProtoOS-POLISH-03-recovered'
Expand-Archive -LiteralPath $archive -DestinationPath $recovery
```

The extracted tree includes `docs/evidence/PROTOOS-POLISH-03/` at its original archive paths. The archive is a local owner-machine copy and is not hosted by the repository remote; transfer the ZIP and this manifest together when recovery is needed elsewhere.

The active tree retains reports, source and artifact manifests, checksums, fixture inputs, validators, machine-readable validation results, and representative PNG screenshots. Large build images, raw PPM framebuffer captures, and verbose raw logs are available in the verified archive.
