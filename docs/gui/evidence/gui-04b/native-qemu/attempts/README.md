# Preserved GUI-04B attempts

These logs are raw serial captures from unsuccessful intermediate runs. They are retained to show how the final verification was reached; they are not counted as passing evidence.

- `../attempt-01/gui.serial.log`: the first native runtime construction stopped after launching the first app and double-faulted before the input-ready marker. The symbolized frame implicated `core::array::from_fn` constructing the large fixed slot array on the boot stack. Commit `591a49f1f3e782e4c7c196e650e6d080318d3e35` replaced it with const `InstanceSlot::empty()` initialization without increasing stack size.
- `../attempt-02/gui.serial.log`: captured while fixing serial offset accounting for Windows CRLF line endings.
- `../attempt-03/gui.serial.log`: captured while changing acceptance to compare fresh marker offsets for each action, eliminating stale Calculator markers as evidence for later actions.
- `../full-attempt-01/gui.serial.log`: an earlier extended native interaction sequence; kept verbatim as a failed iteration.
- `../full-attempt-03/gui.serial.log`: the extended Editor sibling-close scenario exposed that the window manager already focused Editor 1; clicking its taskbar item again minimized it. Commit `7c5d4ff90e185e4d32f99c9b91efd646033bbeb6` removed the unintended second taskbar click and the final run proved the surviving Editor remained interactive.

Other bounded corrections represented in branch history include targeting a recycled taskbar slot after close and correcting the verifier's parsing of emitted application signals. None changed acceptance requirements. The final successful command/result/log set is in `../final/`.
