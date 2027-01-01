# Changelog

Nothing is released yet. This is the history of the work, faults included.

## Unreleased

### The base
- Reads the 7-byte header and the requests of functions 1 to 4, and writes these requests.

### Answers
- Reads and writes the answers of functions 1 to 4 and exceptions.
- **A contract that promised too little.** The contract of `read_request` was accepted after a review, nine planted bugs
  had been refused under it, and it was still too weak. It let the function say `Bad` of a request that was not all there,
  once 8 bytes were. The code did not do this. The fault was found by a rule added later: for each promise, prove one
  example from the contract alone. The example "a request cut after 8 bytes gives `More`" could not be proved. A version of
  the code with this bug was then written, and the old contract accepted it. `NotRead` now asks for a whole frame, and that
  version of the code is one of the planted bugs (`cut-after-8`).
- One planted bug (`header-waits`) made no test fail, though the proof refused it. A test was added. The same happened with
  the writes (`echo-longer`, `write-longer`).

### Writes
- The module `writes`: requests of functions 5, 6, 15 and 16, and their echoes.
- `write_request`, `write_bits`, `write_registers` and `write_exception` are now `encode_…`: next to functions that change a
  device, "write registers" was the name of the function that encodes an answer to a read.

### A second check of the contracts
The contracts were checked alone, without the code. The proofs had passed, and all of this was found by that check. We checked points 1, 3 and 5 by a proof under the old contracts before the change.
1. **A request to read could be a write.** `encode_request` took any function, so with 6 it wrote a request that sets a
   register. It now has a `requires`, and stops a caller that isn't proved (planted bug `read-that-writes`, and
   `tests/misuse.rt`).
2. **An old value could be taken for the new one**, if a caller uses a transaction twice. No contract can say it, since no
   frame shows it. The documentation of `encode_request` now does.
3. **`More` for a header that was already refused.** The contracts let a reader wait for the rest of a frame of another
   protocol. The code did not wait (planted bugs `bad-waited-…`).
4. **`Bad` said two things**: close the connection, or answer with an exception. `Frame` and `Write` now have `Other` for
   the second (`owed-is-bad`, `bad-is-owed`, `write-owed-is-bad`).
5. **`Other` said two things**: an answer to another request, which a client skips, or a wrong answer to this one, which it
   must not wait after. `Answer` and `Echo` now have `Wrong` (`wrong-is-other`, `other-is-wrong` and two for echoes). And
   with a count of 0, the device's own exception was `Other`. `read_answer` and `read_echo` now have a `requires`.
6. "The device refused" was not true of every exception. The documentation of `Exception` says what 5, 10 and 11 mean.
7. The documentation says that addresses count from 0, what `addresses_exist` doesn't say, and what a unit may be.

At the same time:
- The variants that hold what was read have named fields, and another crate can't write them.
- The functions with a `requires` have an `assert!` for callers that aren't proved.

### The client
- `busframe_client`: `Client` reads, and `Writer` can also write. One request at a time, one time limit for each request, and no
  request is ever repeated.
- **Two tests were worth nothing at first.** `a_late_answer` passed because the device of the test had stopped, and not because
  the old answer was skipped. It now waits, and asks for the exact value. And the first comparison with a device of pymodbus
  gave 77 differences: it keeps coils by 16, and ours asked for 1000. All devices now have 1008.

### A third check, of the writes, the client and these pages
Everything was checked again. No body was wrong, and no wrong version was found that the contracts
still accept. What was wrong was what we said around them, 18 points. The ones that matter most:
1. **The pages on writes forgot exception 4**, after which a part may be written.
2. **"Reconnect, read, then decide" doesn't settle an `Unknown`.** The old write can still come after the read. The pages now
   say so, and say what may be sent twice.
3. **`NotSent` after `Unknown`** is true of the second call only, and the page called it safe to send again.
4. **"Wait, then ask again" after exception 5** was written for all requests. For a write it is wrong.
5. **A server that followed the documentation of `Other` could be stopped** by one frame of function 128. `Frame::Other` and
   `Write::Other` now say when there is no answer.
6. **No test of the client had a write that succeeded.** `writes_that_are_echoed` now does, with the bytes of each request, and
   three more bugs are planted in the client.
7. One point was not so: a very long time limit was said to end at once. We tried it on Linux and macOS, and it doesn't
   (`a_very_long_time`).
8. Nine functions that write bytes had no example in `checks/witness`, and the page said that each had one.

### A fourth check, of everything, with other bugs
It had other planted bugs, its own model of the frames, and devices that lie. In `busframe` it found nothing
wrong: 214,448 cases of its model without a difference, and each of its bugs refused.
1. **A client that always read address 0 passed the proof and all 15 tests.** So did one that asked function 2 for coils, 1 for
   inputs, or 3 for input registers. Only the comparison with other libraries saw them, and `replay.py` didn't run it.
   `reads_that_are_answered` now compares the bytes of each read with a list written by hand, the four bugs are planted, and
   `replay.py` sends 2,036 requests from our client to our device.
2. The README said things whose output we didn't have yet.
3. The errors had no `Debug`, `Display` or `Error`, so `unwrap()` and `?` didn't compile.
4. The pages now say that nothing warns about the unread result of a write, that an answer may come before its request, and
   what unit 0 means.

### Each line of the client, undone
Each condition, number, error and statement of the client was undone alone, 98 changes, with all tests. Four tests were missing:
the smallest and greatest counts, `reconnect` with a part of a frame waiting, a connection that the system says is reset, and a
write that can't leave. One test was too gentle: its device now sends without a pause. Five more bugs are planted. Of the 98,
55 made a test fail. Of the 23 that made none fail, the proof refuses at least three. The other 20 didn't compile, so they
said nothing.

### A test that failed on a busy machine
`a_device_that_says_nothing` had a limit of 1.5 s for a time limit of 150 ms, and once failed in a full run on a busy machine.
No test now needs a busy machine to be fast: `the_time_is_kept` asks that none of its requests ends early, and that one of
twenty ends within a fifth of its time.

### A planted bug that had no end
With `the-time-never-ends` the client waits for ever, and so did its test, since its device had no end either. `replay.py` then
stood still. The device now stops after 6 s, the test measures the time, and `replay.py` stops a step after an hour.

### The same question, asked of the contracts
Parts of the contracts were taken away, one at a time: 160 in a first round, and 91 parts of `specs/` in a second. Some could
go with every proof still passing, since no example used them. Among them: that `Other` is a whole frame, which lengths a
frame can have, that a good header says protocol 0, that the spare bits of coils are 0, that a whole request to write is not
`Other`, where the values of a write are in its bytes, and that a read of the client gives as many values as were asked for.
`checks/witness` now has examples and callers for these. For each result, a caller states what it says of any bytes.

Six parts can still go, and no caller could tell: five repeat what the function asks of its caller, and the others already say
the sixth, that an unfinished frame says a length of 2 or more.

The client was also changed in ways that our list of 98 didn't have. Seven kinds of change passed all tests, and six tests
were added for them: the time of a write that leaves slowly, the time to connect, each code of an exception, `into_client`,
the words of each error, and a connection that is reset while nobody uses it.

### A last check before the first release
No code was wrong. What was missing:
1. **A device that closes a quiet connection makes the next write `Unknown`**, and no page said so. docs/OPERATION.md now says what
   to do after a pause, and `a_quiet_connection` tests it.
2. The README didn't say how to install the compiler, nor how to add this package to a program.
3. No proved program used the client. `checks/reading` does.
4. "10,001,700 random and damaged messages" was too wide: 1,000,400 of them are requests to write that we made, and requests to read
   were not in that comparison.
5. The pages now give advice for each exception code, also after a write.
