# How to help

The most useful things, in this order:

1. Try `examples/read` on a real device, and say which one it was and what came. It only reads.
2. Read `specs/` against the standard, and look for what it doesn't say.
3. Find a bug that `checks/bugs.py` doesn't plant.

For a change: run `cargo-rattle test`, then `python3 checks/replay.py --no-bugs`. A new promise comes with an example in
`checks/witness` and a planted bug in `checks/bugs.py` that the proof refuses, and that makes a test fail. A new function that
writes to the device goes in `writes`, and not beside the reads.

Versions: until 1.0, a change of the second number (0.1 to 0.2) may break your code, and a change of the third doesn't. A
contract that promises less is a break too. CHANGELOG.md says each one.
