# busframe

Modbus TCP for [Rattle](https://github.com/rattle-foundation/rattle): a reader and a writer of frames with a machine-checked
proof, and a small client on top, which is tested.

Modbus TCP is how many meters, pumps and controllers say what they measure. It is simple and old, and its readers still have
bugs of the same kind: they believe a length or a count that the other side chose.

**Status: 0.1.0 is not released. Nobody runs this in a plant that we know of, and we have tried no real device.**

## The first five minutes

You need Linux on x86-64, on a processor with AVX2, and Python 3.11.4 or newer. **Rattle 0.1.0-preview.4 has no compiler for
macOS.** It has one for Windows, where we have tried nothing.

Install the compiler. This is [Rattle's own script](https://rattlefoundation.org/install/), and it writes to `~/.rattle`:

```console
$ curl -fsSL https://rattlefoundation.org/install.sh | sh -s -- --version v0.1.0-preview.4
$ . ~/.rattle/env
```

It stops if it sees no AVX2. We ran these commands as printed on Ubuntu 24.04, on GitHub's machines.

Get this project, and start the example device in it. No real device is needed: [examples/device](examples/device/src/main.rs)
is a small one in memory.

```console
$ git clone https://github.com/saadfikri/busframe && cd busframe
$ cd examples/device && cargo-rattle run -- 1502
```

It says `ready` and stays there. In a second terminal, in the folder `busframe`, ask it for ten registers, from address 0, of unit 1:

```console
$ cd examples/read && cargo-rattle run -- 127.0.0.1:1502 1 0 10
```

After a few lines of the compiler, [examples/read](examples/read/src/main.rs) prints each address and its value. In a new device
all are 0:

```text
0 0
1 0
2 0
```

and so on, to `9 0`. For a real device, give its address, its unit, and the registers of its manual. It only reads.

## In your own program

This package is in no index yet, so add its folder. Beside the folder of this project, here called `busframe`:

```console
$ cargo-rattle new plant && cd plant
$ cargo-rattle add --path ../busframe
$ sed -i 's/"std"/"std", "busframe_client"/' Rattle.json
$ rm src/main.rt
```

The third line lets your program use the crate. Then write this in `src/main.rs`:

```rust
use busframe_client::Client;
use std::time::Duration;

fn main() {
    let address = "127.0.0.1:1502".parse().unwrap();
    let mut client = Client::connect(address, Duration::from_secs(2)).unwrap();
    match client.read_holding_registers(1, 0, 10) {
        Ok(values) => println!("{:?}", values),
        Err(error) => println!("{}", error),
    }
}
```

With the device of before still there, `cargo-rattle run` prints `[0, 0, 0, 0, 0, 0, 0, 0, 0, 0]`. A connection that is kept
may be closed by the device while it is quiet: read ["After a pause"](docs/OPERATION.md) before you write.

## The two crates

| Crate | What it does | How sure |
|---|---|---|
| `busframe` | Bytes to requests, answers and echoes, and back. Functions 1 to 6, 15 and 16, and exceptions. No I/O | Each public function has a contract, and is proved to keep it, to end, and not to panic if the caller keeps its `requires` |
| `busframe_client` | One connection, one request at a time, one time limit for each request. Writing needs another type, `Writer` | Proved not to panic, and that a read gives as many values as were asked for. The rest is tested, also that it asks for the right function and address, and that a `Client` never writes |

Not there: Modbus RTU, TLS, a server, async, functions other than these eight, and a meaning for the registers (sign, scale,
two registers that make one number).

## What is proved

The text that the proof is about is [specs/Lib.antt](specs/Lib.antt) and [specs/Writes.antt](specs/Writes.antt), with the
contracts in [src/](src). In words:

- A value comes from a whole frame with the transaction, unit, function and size of the request, and from its own place there.
- An echo is accepted for the same function, address, and value or count as the write.
- `Bad`, `Other`, `Wrong` and `More` are each said only for their reason. So always refusing would not be proved.
- What one function writes, the other reads back the same.
- `encode_request` can't write a request that changes the device.

"Proved" means proved by `cargo-rattle prove` of Rattle 0.1.0-preview.4, for Linux on x86-64. We ran it on GitHub's
Ubuntu 24.04 machines, and in a container on a Mac that translates x86-64. On a Mac the proofs pass too, but with a development
build of the compiler that takes the contracts of the standard library as given: that is not the official command.

Two programs are proved as a whole: [checks/demo](checks/demo/src/main.rt) uses `busframe` alone, and
[checks/reading](checks/reading/src/main.rt) reads and writes with the client. Of the client this says what the table says: no panic,
and as many values as were asked for.

[checks/witness](checks/witness/src/lib.rt) has a proved example for each thing that a reader can say, and for each function
that writes bytes, so that no contract is true for nothing.

## What is not

- **That the device tells the truth.** An answer has no address in it. A device that reads the wrong registers, and copies
  the rest, is believed.
- **That a write was done.** An echo is the device's word. For functions 15 and 16 it doesn't even repeat the values. Without
  an echo, the write may have been done, or may still come: the client says `Unknown`, closes the connection, and never sends
  it again.
- **Who answered.** Modbus TCP has no password, no signature and no secret. Whoever can reach the device can change it.
- **That our text is the standard.** The proof is about what we wrote after reading it. Later checks of the
  contracts found faults that no proof had shown: see [CHANGELOG.md](CHANGELOG.md).
- **That your program is right.** It is about this crate, and not about the program that calls it. Another crate can't make an
  `Answer::Registers`, but it can change one that it holds.
- **The ground under it:** the compiler, its proof checker, and the contracts of Rattle's standard library. We add no axiom.
- There was no audit, and there is no certificate for safety systems.

## How it was checked

| What | Where | Result |
|---|---|---|
| The proofs of both crates, of the examples in `checks/witness`, and of two programs, one with the client | Linux x86-64: GitHub's Ubuntu 24.04, and a container on an Apple M1 Pro that translates x86-64 | `Proved` |
| 84 bugs planted in `busframe`, one at a time | The same | The proof refuses each, with the goals written in `checks/bugs.py` |
| 92 tests, and 31 bugs planted in the client | The same. The client's tests and its bugs also on macOS, with one more test and 2 more bugs that only macOS shows | The tests pass, and each bug makes its test fail |
| Against pymodbus 3.17.0: 9,001,300 random and damaged messages read (answers, echoes and requests to write), and 1,000,400 requests to write made. Requests to read, and the answers that a device makes, are not in this comparison | macOS | 0 differences that `compare.py` can't name from pymodbus's source. It lists the named ones, such as an echo of another address, that pymodbus can't see |
| 20,036 requests of each pair: our client with the devices of libmodbus 3.2.0 and pymodbus, and their clients with ours | macOS | 0 different from what a model expects |
| One hour of requests, one after the other, to a device of libmodbus | macOS | The memory of the client is the same at each minute after the first |

**Speed.** 20,000 reads of 125 registers on the same machine, one at a time, the start of the program included, best of five on a
busy Apple M4 Pro: libmodbus 0.42 s, `busframe_client` 0.82 s (built without optimization), pymodbus 2.67 s.
`checks/interop/speed.py` measures it.

**Not checked:** a real device, a real network, Linux on arm64, and Windows.

Run it again with one command, on Linux x86-64 with Python 3.11.4 or newer: `python3 checks/replay.py`. It downloads the compiler,
checks its SHA-256, proves, runs the tests, and plants each bug. [checks/README.md](checks/README.md) has the rest.

## More

[The API](docs/API.md), [running it in a plant](docs/OPERATION.md), [what could go wrong, and who could do it](docs/THREATS.md),
[security reports](SECURITY.md), [changes](CHANGELOG.md), [how to help](CONTRIBUTING.md).

## Built with

- **The language** is [Rattle](https://github.com/anthropics/rattle), which Anthropic created and released under Apache 2.0.
- **The compiler, `cargo-rattle` and the standard library** are those of the
  [Rattle Foundation](https://github.com/rattle-foundation/rattle), release
  [0.1.0-preview.4](https://github.com/rattle-foundation/rattle/releases/tag/v0.1.0-preview.4), commit `9e5782279`. It is a modified
  version of Anthropic's Rattle and of [Open Rattle](https://github.com/openrattleorg/rattle). With Anthropic's own version we
  have tried nothing.
- **The code here** was written for this project. [Where things come from](docs/SOURCES.md) says more.

This project is not affiliated with or endorsed by Anthropic, the Rattle Foundation or Open Rattle.

Copyright 2026 Saad Fikri. License: [Apache-2.0](LICENSE).

Modbus is a trademark of its owner. This project is not connected with the Modbus Organization.
