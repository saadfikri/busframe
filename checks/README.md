# Checks

| File | What it does |
|---|---|
| `replay.py` | All of it from nothing, on Linux x86-64: the compiler by its SHA-256, the proofs, the tests, the examples, and each planted bug |
| `bugs.py`, `client_bugs.py` | The planted bugs: the text, the change, and what must refuse it. For `busframe`, the exact goals of the proof. For the client, the test that must fail |
| `witness/` | A proved example for each thing that a reader can say, and for each function that writes bytes |
| `demo/` | A proved program in which the contracts are used |
| `reading/` | A proved program that reads and writes with the client |
| `compare/` | Our reader and pymodbus on the same bytes. Each difference must belong to a class that is named from pymodbus's source |
| `interop/` | Our client and device against those of libmodbus and pymodbus, both ways |
| `others.sh` | Builds and runs the two above |
| `docs.py` | Does `docs/API.md` name each public function, and do the links lead to a file? |
| `release.py` | The archive, made twice, with its SHA256SUMS and its list of parts (SPDX) |
| `ci.sh` | What each job of the workflow runs |

`python3 checks/replay.py --no-bugs` leaves the planted bugs out, and `--only-bugs 1/3` does only the first third of them. Neither plants the two bugs of `ONLY_MACOS` in `client_bugs.py`: these were planted by hand on macOS. Each command's whole output goes to `replay-results/`.

`replay.py` needs Linux on x86-64, Python 3.11.4 or newer, 7 GB of memory, 7 GB of disk, and the network for the compiler. `others.sh` also needs a C compiler, `make` and the network, for
pymodbus 3.17.0 and libmodbus 3.2.0. Nothing else of this project uses them.
