# Security

Report a fault in private with GitHub's "Report a vulnerability" button, under Security. Please don't open an issue for it.

What we call a fault of this project:

- a value, an echo or a request accepted from bytes that the text in `specs/` refuses, or that the standard
  refuses, except what the documentation says is accepted: bits after the last value that are not 0;
- a panic, an endless loop, or memory that grows with what the other side sends;
- a write sent twice, or sent by a `Client`;
- a contract that promises less than its documentation says.

What is not: that Modbus TCP has no password and no encryption. [docs/THREATS.md](docs/THREATS.md) has more.

There is one maintainer, and no promise about how soon an answer comes. Only the newest version gets mends.
