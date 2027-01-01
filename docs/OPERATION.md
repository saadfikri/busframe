# Running it in a plant

Start with a program that only has a `Client`. It can't change anything.

**Before the first connection**
- Find out the unit, and whether the manual counts from 0 or from 1: here address 0 is often "register 1" or "40001".
- Many devices take one connection only, or a few. This client keeps one.
- The standard takes unit 255 for a device that is on the network itself, and lets 0 be one too. Behind a gateway, 0 is for
  every device on the line: a write to it may change all of them, and if no echo comes, the client gives `Unknown(Timeout)` and
  closes the connection. The client sends unit 0 as any other.
- Choose the time limit from the device's manual, plus the network. It is for the whole request.

**Each error of a read, and what to do**

| Error | The connection | What to do |
|---|---|---|
| `NoSuchRequest` | open | Mend the program: nothing was sent |
| `Exception(1)`, `(2)`, `(3)` | open | The device doesn't have the function, one of the addresses, or the count. Mend the program |
| `Exception(4)` | open | The device failed. Look at it |
| `Exception(5)`, `Exception(6)` | open | Wait, then ask again |
| `Exception(8)` | open | The device found a fault in its own memory. Ask again. It may need a repair |
| `Exception(10)`, `Exception(11)` | open | Look at the gateway and the line behind it |
| `Exception` with another code | open | The standard doesn't have it. Look in the manual of the device |
| `Timeout`, `Lost` | closed | Wait, `reconnect`, then ask again. Wait longer each time, or a device that is starting gets a storm |
| `NotModbus`, `WrongAnswer` | closed | Look at the other side before you go on. It may be another service, another unit, or a fault of the device |
| `Closed` | closed | An earlier error closed it, or `close`: `reconnect` |

**After a pause**

Many devices close a connection that is quiet for some time. The client doesn't notice: `is_open()` still says `true`, and the
next request gives `Lost`. For a read this does no harm. For a write it is `Unknown(Lost)`, though the device never got it, since
the client can't know that. So, before the first write after a pause:

1. Read something from the device. A value that the write depends on is best.
2. If that gives `Lost`, `reconnect`, and read again.
3. If it gives the value, write at once.

```rust
/// Is there a connection now? It changes nothing in the device.
fn ready(writer: &mut Writer, unit: u8, address: u16) -> bool {
    let client = writer.client();
    match client.read_holding_registers(unit, address, 1) {
        Ok(_) => true,
        Err(Error::Lost) | Err(Error::Closed) => client.reconnect().is_ok()
            && client.read_holding_registers(unit, address, 1).is_ok(),
        Err(_) => false,
    }
}
```

The device can still close the connection between the read and the write. Then the write is `Unknown`, and what follows holds.
`Closed` here can come after an `Unknown` of an earlier write: settle that one first.
Or don't keep the connection: `close()` after each round, and `reconnect()` before the next one.

**Writes**
- Look at each result. The compiler doesn't warn about a write whose result nobody reads.
- `NotSent`: the device did not get the whole request of this call. That says nothing of an earlier call: after `Unknown`, the
  next call gives `NotSent(Closed)`, and the first write may still have been done.
- `Unknown`: the device may have done it, or may still do it. Reconnect and **read**. If the new value is there, somebody wrote
  it. If it isn't, the write may still come: the network or a gateway can hold it. No read settles this. Wait for longer than
  they can hold it, and only send again what does no harm twice: "set to 50" often, "start" not.
- `Exception(1)`, `(2)`, `(3)`: a device that follows the standard looks at these before it writes, so it wrote nothing. Mend the
  program. `Exception(6)`: the device was busy and didn't take it. Send it again later.
- `Exception(4)`: a part may be written. `Exception(5)`: the device took it and is still working, so **don't send it again**.
  `Exception(8)`, `(10)`, `(11)` and every other code: nobody says what the device did. Read.
- After `Ok`, read the value back if it matters. The echo of functions 15 and 16 doesn't have the values.
- Don't let this be the only thing between a mistake and a person. Limits belong in the device.

**What to log:** the address of the device, the unit, the function, the first address, the count, and the error. Nothing of
this is secret to somebody who can see the network.

**What to watch:** `Timeout` and `Lost` by device. One `WrongAnswer` is worth a look.
