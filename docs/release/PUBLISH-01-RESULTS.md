# PROTOOS-PUBLISH-01 — Portfolio publication results

**Status: IN PROGRESS — public binary release not yet authorized by the license gate.**

## Baseline and scope

- Authorized starting revision: `495cbe890b5789bc006d3d760fe309019d537e46`.
- Initial checkout and `origin/main` matched; working tree was clean; no `v0.1.0` tag existed.
- Repository: https://github.com/GeoBot985/ProtoOS (public; owner has repository administration access).
- Scope is release preparation, packaging, documentation and acceptance. No kernel implementation or architecture change is in scope.

## Decisions and open questions

- AD-005/AD-009: retain bounded milestones and avoid new feature scope.
- AD-011: tie claims to the tested source revision, target and actual logs.
- AD-008: preserve the established subsystem boundary; this task adds no core contract.
- AD-016 through AD-019 and the registered GUI22 decisions: describe their bounded existing experiments without implying general OS architecture or ABI.
- OQ-3, OQ-4, OQ-5, OQ-6, OQ-7, OQ-23, OQ-27 and OQ-30 remain open outside their approved experimental scopes.
- No root project license decision is recorded in project history, Cargo package metadata, repository metadata or the current project documents. The publication brief specifically bars adopting MIT without owner approval or an already recorded decision.

## Work prepared

- Reworked the public README with an honest v0.1.0 preview narrative, genuine release/language/CI badge endpoints, limitations, build directions and curated native QEMU screenshots.
- Added an original ProtoOS wordmark and a 1280×640 social preview composed with a genuine 1280×720 QEMU screenshot.
- Prepared changelog, release notes, LinkedIn-ready copy, a no-build QEMU launcher and a package builder that refuses to proceed without a root license and third-party license bundle.
- Added a locked dependency-license inventory for all 34 registry packages in the normal GUI build graph. Strengthened the package builder to reject an empty license-text bundle.
- Primary package only. GUI22 is retained as bounded experimental research; no GUI22 production download is prepared because the current accepted evidence establishes test-enabled lifecycle behavior, not a clean, independently useful production demonstration.
- The commercial Doom shareware test fixture is excluded from release contents.

## Checks completed so far

| Check | Result |
|---|---|
| Clean normal GUI build at starting SHA, production feature `kernel/gui` | PASS; image 4,686,848 bytes; image SHA-256 `c8f0adf4abb286b4b769481e4866058761e8b21937d88f4eb52021a5264c415c`; GUI22 diagnostics absent |
| GitHub Actions runs exactly for starting SHA | None recorded by the connected GitHub API |
| Most recent visible main-branch CI at inspection | Hosted M-01, M-02, M-03, M-04 and documentation workflows completed successfully on `1746d7fa79ae117ff502722aa94ad9c61f06aacc` (2026-11-10); this predates the release starting SHA. Documentation workflow explicitly says it is not an OS build/test. |
| POLISH-04 source-attributed acceptance | Previously recorded PASS at GUI revisions `1485b262fbc343450eece64bc8b4138b21ae5b26` and `61b9760ae5e14d0ae716ad0475d3107ab0d5f5e1`; see linked detailed result/evidence. |
| Display range | 1280×720 accepted; higher requested modes capped by the pinned BIOS boot path |
| Public GitHub license metadata | None; no root `LICENSE` file |
| Public release and tag | Not created |
| Locked dependency inventory | 34 registry packages; captured with nightly `cargo metadata -Z bindeps`; expressions are recorded in `DEPENDENCY-LICENSE-AUDIT.md`, but exact included-component classification and full license texts still require review |
| Release-tool syntax and whitespace | PowerShell parser and `git diff --check` passed after the package guard update |

## Outstanding before release

- Obtain owner approval for the project license and review binary redistribution rights for the bootloader/dependencies and every packaged item.
- Classify the 34 locked registry packages by build-host versus distributed-image use; populate and review all applicable full third-party license texts and attribution.
- Build the final image with the accepted, owner-authored GUI-07 demo fixture; test the extracted archive and launcher outside the checkout.
- Run the requested final normal desktop acceptance and one relevant integrated kernel regression pass on the exact release implementation revision.
- Run hosted CI on the exact release revision; distinguish it from native Windows/QEMU acceptance.
- Finish the GitHub release, tag, assets, hashes, repository description/topics and social preview after the redistribution gate passes.
- Update this ledger and `PROJECT_STATUS.md` with exact final implementation/tag SHA, test outputs, release asset hashes and URLs.

The POLISH-03 evidence archive remains local to the owner machine. No public evidence link is claimed for it. No force push or history rewrite has been made.
