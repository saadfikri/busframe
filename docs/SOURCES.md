# Where things come from

- Each file here was written for this project. No code or text was copied from Rattle, libmodbus, pymodbus or the standard.
  `LICENSE` is the text of the Apache License 2.0.
- The package depends on nothing but Rattle's standard library, which comes with the compiler.
- What the frames are comes from "MODBUS Application Protocol Specification V1.1b3" and "MODBUS Messaging on TCP/IP
  Implementation Guide V1.0b", both free to read on modbus.org. Some tests use the bytes of their examples.
- [pymodbus](https://github.com/pymodbus-dev/pymodbus) 3.17.0 (BSD) and [libmodbus](https://github.com/stephane/libmodbus) 3.2.0
  (LGPL-2.1) are used to compare, as programs of their own. Nobody needs them to use this.
- The language is [Anthropic's Rattle](https://github.com/anthropics/rattle). The compiler is the Rattle Foundation's
  [0.1.0-preview.4](https://github.com/rattle-foundation/rattle/releases/tag/v0.1.0-preview.4). `checks/replay.py` has its SHA-256.
