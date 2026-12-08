# REM-02R focused evidence

All build metadata in this directory identifies source commit
`dbe56af4fab77c62d57eb1d87b699149219e6c5c` and source tree
`7023d4dafa2c885f588e9ed7151db1275de38fdc`.

- `normal-execution-summary.json`: normal `gui22` build and freshly generated
  no-file fixture. The two contexts exited with status zero without GUI-22 test
  features, specimen-witness markers, or file-service requests.
- `gui22-desktop-default/`: ordinary desktop build metadata and image; effective
  features contain only `kernel/gui22-desktop`.
- `gui22-test-profile/`: explicit test-profile direct and preemption acceptance
  evidence, including controlled fault containment. Validate with:

  ```powershell
  python kernel/scripts/verify_gui22_qemu.py `
    --evidence docs/audit/remediation/rem-02-evidence/r2-accepted/dbe56af4fab77c62d57eb1d87b699149219e6c5c/gui22-test-profile `
    --source-sha dbe56af4fab77c62d57eb1d87b699149219e6c5c --profile preemption
  ```

The different-image concurrent launch question is not established by these
runs. The current loader's single-plan constraint and T04 status are documented
in `docs/audit/remediation/REM-02-RESULTS.md`.
