# What could go wrong, and who could do it

**Against what this is made:** bytes that are wrong, cut, late, too long, or made to harm the reader.

| Who | What they can do | What happens |
|---|---|---|
| A broken or hostile device | Send any bytes | A value, an echo, an exception or an error. No panic and no reading outside the bytes received (proved, for Linux on x86-64: see the [README](../README.md)). At most 520 bytes wait in the client, and it keeps values only for a whole frame of the right size: at most 2000 |
| The same | Send nothing, or a byte now and then, or frames about other requests for ever | `Timeout`, counted from the start of the request (tested) |
| The same | Send an answer or an echo before its request, since transactions are 1, 2, 3 | It is taken for the answer. So an `Ok` doesn't show that the device got the request. It could lie in time just as well |
| The same | Send the wrong values in a right frame | **They are believed.** No frame shows it |
| Anybody on the network between | Read and change everything, answer in place of the device, or write to it | **They succeed.** Modbus TCP has nothing against it. Keep it in a network of its own, or inside a VPN |
| A hostile client, if you build a server of `busframe` | Send a request of function 128 or more | `Other`, and no answer exists. A server that calls `encode_exception` for it is stopped by an `assert!`: hang up instead, as `examples/device` does |
| The program that calls this | Ask for what the protocol doesn't have | `NoSuchRequest` from the client. In `busframe`, a proved program can't, and another one is stopped by an `assert!` |
| The same | Use a transaction twice with `busframe` alone | A late answer may be taken for the new one. The client counts through all 65,536, and closes the connection when an answer doesn't come |
| The same | Write without meaning to | Needs `into_writer`, and then a method with `write` in its name |

**Bugs of this kind in other Modbus code**, and why the proof excludes them here: CVE-2019-14462 and CVE-2019-14463 (a server
believed the count of functions 15 and 16), CVE-2026-29972 (a client believed the byte count of an answer).
Each has a planted bug or a test here.

**Not looked at:** how long things take as a hint to somebody who watches, and a system that runs out of memory. Errors hold no
bytes of the other side, only a kind and the code of an exception.
