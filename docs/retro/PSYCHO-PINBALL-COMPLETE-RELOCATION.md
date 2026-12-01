# GUI-17 — Psycho Pinball Complete Relocation Experiment

**Tested source:** `46949aab2377226238f7c991a8ffa12dcae7f794`  
**Result:** Complete modeled relocation of the inspected LE image using two synthetic object placements and caller-supplied selector maps.

## Inputs and handling

The archive `Psycho-Pinball_DOS_EN-FR-ES-DE-IT.zip` was found under the user's Downloads directory. Its SHA-256 is `fe6d039d5bef2dd43d87c89b5de656ab883ea089f2469b7508e5e6451097038c`. Only `_P_.EXE` was extracted to a temporary directory outside Git. It is 487,871 bytes and has SHA-256 `a7d15ebd9d2c5e970b7386a08feebdc80d76900286a4a880b80050543dbeded6`. Both hashes were rechecked after analysis. No commercial files or relocated object contents are included in the repository.

The image was read as data by GUI-15/GUI-16R tooling and an independent pinned DOS LE parser. No installer, game, extender, or executable instruction was run.

## Inventory and classification

The complete decoder accounts for 15,700 source rows over all 88 fixup page streams (117,860 encoded bytes): 15,693 internal `OFFSET32` records and seven internal `selector16` records. GUI-17 merges 13 exact cross-page continuation pairs into 13 logical OFFSET32 writes; all other OFFSET32 rows are page-local. The resulting plan has 15,680 unique OFFSET32 writes and seven selector writes, for 15,687 logical writes. Every source row is accounted for. Unsupported and unresolved records, and conflicts, are zero for this specimen under the stated interpretation.

Cross-page pair detail is in [LE-CROSS-PAGE-RELOCATION-ANALYSIS.md](LE-CROSS-PAGE-RELOCATION-ANALYSIS.md); selector scope is in [LE-SELECTOR-RELOCATION-FEASIBILITY.md](LE-SELECTOR-RELOCATION-FEASIBILITY.md). The independent implementation reference and its limits are documented in the implementation report and evidence JSON.

## Two-placement result

Placement A uses object bases `0x00100000` and `0x00140000`, selectors `{1: 0x28, 2: 0x30}`. Placement B uses `0x00500000` and `0x00540000`, selectors `{1: 0x38, 2: 0x40}`. Both runs planned and applied successfully in bounded host bytearrays. The independently reconstructed write-set digest matches each plan, every write site matches its expected bytes, and every byte outside the write set remains equal to the materialized input. The external parser byte-matched 425,749 object bytes at each placement, excluding the 14 selector bytes it leaves to the runtime; GUI-17 separately verifies those selector destinations against its explicit map.

The before/after object payload is 851,526 bytes per run, below the implementation's 8 MiB aggregate cap. This payload count excludes Python runtime overhead and is not a process peak-RAM measurement. No power or latency measurement was made.

## Interpretation

This establishes complete relocation feasibility for the inspected image within the explicit modeled input contract. It does not show that the image can start, that the selectors match DOS/4GW, or that any runtime ABI or loader architecture is suitable. Those questions remain open for a separately authorized, isolated reference experiment. **NOT APPLICABLE — no kernel/boot path is in scope.**
