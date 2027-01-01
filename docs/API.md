# The API

The comments in the source say more, and the contracts there are exact. This page is a list.

## `busframe_client`

`Client` can only read. Each method blocks for about the time limit
that `connect` was given, at most: the system may wake the program a little late.

| Method | Gives |
|---|---|
| `Client::connect(address, timeout)` | A connection, or the error of the system |
| `reconnect()` | Closes the connection if it is open, and makes a new one. It sends nothing |
| `close()` | Closes the connection |
| `is_open()` | Whether this side has it open. That the device closed it, only the next request finds out: see "After a pause" in [OPERATION.md](OPERATION.md) |
| `read_coils(unit, start, count)` | `Vec<bool>`, function 1, 1 to 2000 |
| `read_discrete_inputs(unit, start, count)` | `Vec<bool>`, function 2, 1 to 2000 |
| `read_holding_registers(unit, start, count)` | `Vec<u16>`, function 3, 1 to 125 |
| `read_input_registers(unit, start, count)` | `Vec<u16>`, function 4, 1 to 125 |
| `into_writer()` | The `Writer` on the same connection |

| `Error` | |
|---|---|
| `NoSuchRequest` | The protocol has no such request. Nothing was sent |
| `Closed` | The connection was closed before, by an error or by `close`. This call sent nothing |
| `Timeout` | The whole answer was not there in time |
| `Lost` | The device closed the connection, or the system gave an error |
| `NotModbus` | Bytes that are no Modbus frame |
| `WrongAnswer` | An answer to this request with another unit, function or size |
| `Exception(code)` | The device's exception |

After each error but `NoSuchRequest` and `Exception`, the connection is closed.

`Writer` has `client()` to read, `into_client()` to give up writing, and:

| Method | |
|---|---|
| `write_coil(unit, address, on)` | Function 5 |
| `write_register(unit, address, value)` | Function 6 |
| `write_coils(unit, start, values)` | Function 15, 1 to 1968 |
| `write_registers(unit, start, values)` | Function 16, 1 to 123 |

| `WriteError` | |
|---|---|
| `NotSent(error)` | The device did not get the whole request of this call |
| `Unknown(error)` | It may have done it, or may still do it |
| `Exception(code)` | The device's exception. 4, 5, 10 and 11 don't say that nothing was written |

## `busframe`

No I/O. Each function that reads takes all the bytes that are there. `header` needs 7 of them, and the others say `More` until the
frame is whole, or `Bad` as soon as its header is wrong.

| Function | |
|---|---|
| `header(bytes)` | `Header`: the transaction, the unit, and the size of the whole frame |
| `allowed(function, count)` | May a request to read have them? |
| `addresses_exist(start, count)` | Is the last address at most 65535? |
| `encode_request(transaction, unit, function, start, count)` | A request to read. It never writes another one |
| `read_answer(transaction, unit, function, count, bytes)` | `Answer`: the values, if it is the answer to this request |
| `read_request(bytes)` | `Frame`: for a device |
| `encode_bits`, `encode_registers`, `encode_exception` | Answers, for a device |

In `busframe::writes`:

| Function | |
|---|---|
| `may_write(function, number)`, `coil(on)` | May a write have this value or count? And the number that says on or off |
| `set_coil`, `set_register`, `set_coils`, `set_registers` | Requests that change the device |
| `read_echo(transaction, unit, function, start, number, bytes)` | `Echo`: did the device say that it did this write? |
| `read_write(bytes)` | `Write`: for a device |
| `encode_echo(transaction, unit, function, start, number)` | The echo, for a device |

What the results have in common:

| | |
|---|---|
| `More` | Not a whole frame yet. Read more bytes |
| `Bad` | Not Modbus TCP, or a length that no frame has. Close the connection |
| `Other` | For a client: a frame about another request. Skip it. For a device: a request to answer with an exception, or to hang up on if its function is 128 or more |
| `Wrong` | It is about this request, and it isn't the answer. Don't wait for another one |

Functions whose names end in `_and_back` write and read a value again. They are there for their contracts.

A caller must keep what `requires` says. `cargo-rattle prove` checks it for a proved program. In another program, an `assert!`
stops it before anything is written. `set_coils` and `set_registers` don't look at the last address: ask `addresses_exist`.
