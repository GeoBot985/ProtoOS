# PROTOOS-PUBLISH-01 — Portfolio publication results

**Status: COMPLETE — v0.1.0 Educational Preview published; active development suspended at this checkpoint.**

## Release record

- Repository: https://github.com/GeoBot985/ProtoOS
- Release: https://github.com/GeoBot985/ProtoOS/releases/tag/v0.1.0
- Release date: 2026-12-11; prerelease: yes.
- Annotated tag `v0.1.0` resolves to source commit `1647673864e417178c396d4d47be8feed914db96`.
- Accepted normal desktop runtime implementation revision: `cfd564deea57a5550470d54d85225a5599e9be75`. The tag contains final release notes and the same `kernel/`, `core/` and `gui/` runtime source; those paths have no changes between runtime acceptance base `d48695c` and the tagged source.
- Post-publication status-ledger update is documentation-only; the release tag and uploaded binaries are not moved or replaced.
- Owner approved MIT for ProtoOS-authored code on 2026-12-11. Third-party components retain their original licenses, notices and attribution.
- Scope is package, publication and documentation only. No new feature or architecture work was undertaken. Applicable decisions: AD-005/AD-009, AD-008, AD-011 and bounded AD-016 through AD-019 / GUI22 decisions. No approved decision or core boundary changed; listed open questions remain open.

## Distribution and independent download verification

Published assets:

| Asset | Size | SHA-256 |
|---|---:|---|
| `ProtoOS-v0.1.0-QEMU-Demo.zip` | 625,589 bytes | `efe4459d4e84bad63b27b8e38e1b5cf433024a4d07985d7e8eaf40028afaafe2` |
| `ProtoOS-v0.1.0-QEMU-Demo.zip.sha256` | 96 bytes | GitHub asset digest `f90c8ec646cfce8f0189eb20e9b9789df11934d0601abe92fb05635f27884230` |
| `ProtoOS.img` inside ZIP | 13,075,456 bytes | `3cba162b9e936219a40285c9c218b65e3edf72d16e84dce37a617c73623945fc` |

- The ZIP was built from a clean checkout of the tagged commit with the production feature `kernel/gui`; build output records target `x86_64-unknown-none`, `nightly-2026-11-08`, native Windows, the accepted FAT fixture (`76f7da5afb61c01d9e7f99589ae3a5f718911b0b5179472c413bec4bf359b4cd`), and no GUI22 test feature.
- `tools/release/package-demo.ps1` completed successfully. Its release image is the accepted 1280×720 BIOS image. The image size/hash match the exact-source build result.
- The published ZIP and sidecar were downloaded using `gh release download`; downloaded ZIP SHA-256 matched the sidecar, and GitHub reported the same SHA-256 asset digest. The downloaded archive was extracted to a separate directory. `SHA256SUMS.txt` matched the extracted image, all required launcher/license/readme files were present, and all 69 indexed third-party `.txt` license texts were present.
- The actual `Launch-ProtoOS.cmd` from the downloaded package was run outside the checkout and without compilation or elevation. QEMU opened the ProtoOS desktop; the Welcome and Quick Settings windows and built-in app shortcuts were visible. The packaged image hash remained unchanged after the run. The launcher uses a snapshot disk, 256 MiB guest RAM, and `-nic none`; it does not access a physical disk. QEMU is an external host prerequisite and is not bundled. 256 MiB is the tested configuration, not a measured minimum.

## License and redistribution review

- Root `LICENSE` applies the approved MIT terms to ProtoOS-authored code. It does not relicense third-party materials.
- `docs/release/DEPENDENCY-LICENSE-AUDIT.md` inventories 38 locked package-version entries (34 target plus 4 native Windows build-host entries) and 69 full candidate license texts. The package includes all 69 indexed texts and a third-party notice identifying the included bootloader components, build-only tools, upstream attributions and QEMU's excluded/external status. The texts were checked against the corresponding locked registry license sources; both MIT and Apache choices are retained where package expressions offer alternatives, as are applicable Unlicense/Unicode texts.
- Included boot code and linked bootloader API retain upstream licensing and notices. Project-authored FAT/DOS demonstration fixtures and original GUI assets are included. Commercial Doom shareware and QEMU are excluded. No GUI22 executable or diagnostic build is bundled.
- No material redistribution issue remained in the reviewed release contents. This is a provenance and scope record, not legal advice.

## Acceptance evidence

### Hosted CI

On runtime implementation commit `cfd564deea57a5550470d54d85225a5599e9be75`, all required hosted jobs succeeded:

| Workflow | Run | Result |
|---|---:|---|
| M-01 QEMU kernel regression | `48818266194` | PASS |
| M-02 memory lifecycle regression | `48818266115` | PASS |
| M-03 execution lifecycle | `48818266273` | PASS |
| M-04 native application foundation | `48818266239` | PASS |
| Documentation integrity | `48818266237` | PASS — document integrity only; not OS build/boot evidence |

The tag source also passed documentation integrity (run `48833953307`). Hosted CI is distinct from native Windows/QEMU acceptance.

### Native Windows/QEMU and host checks

- Final release implementation GUI-11 standalone acceptance on `cfd564d`: **PASS**, production `kernel/gui` feature, QEMU 11.1.0. The evidence includes interactive DOS input and exit, seven Graphics.COM frame updates, expected unsupported-opcode failure, fresh relaunch, native Counter responsiveness during DOS, and clean source attribution.
- At runtime-equivalent source `d48695c`, existing native validators passed: GUI-07, GUI-10, GUI-20 (7/7), GUI-21 (7/7), and R-11 (10 cases, including negative/rollback scenarios). The `kernel/`, `core/` and `gui/` runtime paths are unchanged through tagged source `1647673`.
- Host Python validation suite: **176 passed at exact tagged source `1647673`** with `S01_FIXTURE_DIR=tests/fixtures/s01`; focused M-04 validator tests: 18 passed after the event-order correction. M-04 hosted regression passed on `cfd564d`, including cold-boot and rollback coverage.
- GUI library tests: 112 passed with default features and 131 passed with `dos-console`, at `d48695c`.
- Pinned `rustfmt --check --edition 2024`: passed on all 36 tracked `kernel/` Rust files at the tag-equivalent source; the tagged `kernel/` tree is identical on main. A broader `cargo fmt --all --check` could not load the kernel workspace because its artifact dependency manifests require `-Z bindeps`; direct `rustfmt` over all 77 tracked `.rs` files encounters an existing integration-test module whose source is included from another directory. No broader formatting pass is claimed.
- The exact tagged source was rebuilt by the release package command, which completed successfully with `kernel/gui` and the expected output hash. No new test framework was introduced.
- A prior attempt to run a nonexistent local `tools/release/verify-doc-integrity.ps1` was not a valid check. The successful authoritative documentation-integrity result is the hosted Actions run listed above.

### Resource and scope claims

- The guest configuration tested is 256 MiB and 1280×720 BGR888. This is not a measured minimum RAM requirement.
- Existing measured normal-desktop workload recorded zero idle repaint activity and zero dropped input events for its specified accepted workloads in POLISH-04 evidence. These are bounded host/QEMU workload observations, not physical power-efficiency claims.
- No physical-hardware, ARM64, writable-storage, networking, higher native-resolution, general application-isolation, full CPU-state, or broad DOS/Windows compatibility claim is made.

## GUI22 disposition

GUI22 remains documented experimental research and has no downloadable package. Existing POLISH-03/04 test-enabled acceptance verifies bounded two-context behavior, lifecycle cleanup/relaunch and the tested GPR/x87/SSE subset. The production package does not expose a sufficiently meaningful end-user protected-execution demonstration without diagnostic/test features, so no GUI22 diagnostic build is presented as a product. Its shared image plan, incomplete broader CPU-state verification, deferred C-03/D-03 findings, and lack of a general untrusted-application safety or general DOS compatibility claim remain explicit in [GUI-22 documentation](../../gui/GUI-22-IMPLEMENTATION-REPORT.md) and [POLISH-03 results](../audit/remediation/PROTOOS-POLISH-03-RESULTS.md).

## Public presentation and handoff

- README, MIT badge, prominent direct ZIP/checksum links, quick start, feature/limitation summary, architecture, source build directions and genuine screenshots are in place.
- Seven 1280×720 QEMU screenshots are in [`docs/screenshots`](../screenshots/). The [GUI-11 capture provenance](PUBLISH-01-GUI11-CAPTURE.md) identifies the DOS Hello image as a genuine accepted capture.
- Repository description and 12 requested topics were confirmed through GitHub. The original social-preview image is retained at `docs/assets/protoos-social-preview.png` (1280×640). The GitHub settings upload control did not expose a usable local-file selection in the browser session. Manual configuration is therefore still needed for that optional preview: open repository **Settings → General → Social preview → Edit → Upload an image**, select `docs/assets/protoos-social-preview.png`, then save.
- [LinkedIn-ready material](LINKEDIN-DRAFT.md) includes title, short/long descriptions, eight skills, repository/release links, three recommended screenshots and captions. It is prepared for the owner and was **not posted**, as required.
- The POLISH-03 raw evidence archive remains local to the owner machine; no public archive link is claimed.
- A targeted search of the current checkout and reachable Git history found no common high-confidence credential markers (cloud keys, GitHub tokens, API-key prefixes, Slack tokens or private-key headers). Historical source documentation does contain Windows host paths for reproduction/evidence; those paths are not in the downloadable package.
- Active development is suspended at v0.1.0. Future work remains in the existing plan as possibilities, not commitments. No further feature milestone is authorized by this release.
