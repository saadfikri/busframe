#!/usr/bin/env python3
"""The client of busframe against devices of libmodbus and pymodbus, and their clients against a device made of busframe.

    python3 interop.py all CLIENT DEVICE LM FOLDER [SEED] [COUNT]     every pair
    python3 interop.py ours CLIENT DEVICE FOLDER [SEED] [COUNT]       the client and the device of busframe alone, and two requests sent at once
    python3 interop.py server PORT | client PORT FILE                 the device and the client of pymodbus

CLIENT, DEVICE and LM are the programs made from client.rs, ../device/main.rs and lm.c. Each client does the same COUNT
requests on a new device, and a model of the device in this file says what each must give.
"""
import random, socket, subprocess, sys, time
from pathlib import Path

SIZE = 1008  # the bits of a device of pymodbus come by 16


def device():
    return {"c": [0] * SIZE, "d": [int(i * 7 % 3 == 0) for i in range(SIZE)], "h": [0] * SIZE, "i": [i * 40503 % 65536 for i in range(SIZE)]}


def script(seed, count):
    """The requests, and what each must give."""
    rng = random.Random(seed); memory = device(); lines, want = [], []
    def start(n): return rng.randint(0, SIZE - n) if rng.random() < 0.93 else rng.choice([SIZE - n + 1, SIZE, 65536 - n])
    for _ in range(count):
        kind = rng.choice(["rc", "rd", "rh", "ri", "wc", "wr", "wcs", "wrs"]); unit = rng.randint(1, 247)
        bit = kind in ("rc", "rd", "wcs")
        most = {"rc": 1000, "rd": 1000, "rh": 125, "ri": 125, "wcs": 1000, "wrs": 123}.get(kind, 1)
        n = rng.randint(1, rng.choice([most, min(most, 20)])); s = start(n); fits = s + n <= SIZE
        if kind[0] == "r":
            lines.append(f"{kind} {unit} {s} {n}"); got = memory[kind[1]][s:s + n]
            want.append(("" if bit else " ").join(map(str, got)) if fits else "exception 2"); continue
        values = [rng.randint(0, 1) if kind in ("wc", "wcs") else rng.randint(0, 65535) for _ in range(n)]
        lines.append(f"{kind} {unit} {s} {' '.join(map(str, values))}")
        if fits: memory["c" if kind in ("wc", "wcs") else "h"][s:s + n] = values
        want.append("ok" if fits else "exception 2")
    for k in "cdhi":  # all of the memory at the end
        for s in range(0, SIZE, 112): lines.append(f"r{k} 1 {s} 112"); want.append(("" if k in "cd" else " ").join(map(str, memory[k][s:s + 112])))
    return lines, want


def server(port):
    from pymodbus.server import StartTcpServer
    from pymodbus.simulator import DataType, SimData, SimDevice
    m = device(); block = lambda k, as_bool: [SimData(0, values=[bool(x) for x in m[k]] if as_bool else m[k], datatype=DataType.BITS if as_bool else DataType.REGISTERS)]
    print("ready", flush=True)
    StartTcpServer(SimDevice(0, simdata=(block("c", True), block("d", True), block("h", False), block("i", False))), address=("127.0.0.1", port))


def client(port, path):
    from pymodbus.client import ModbusTcpClient
    c = ModbusTcpClient("127.0.0.1", port=port, timeout=20, retries=0); assert c.connect()
    for line in Path(path).read_text().splitlines():
        kind, *n = line.split(" "); u, s, *rest = map(int, n)
        call = {"rc": c.read_coils, "rd": c.read_discrete_inputs, "rh": c.read_holding_registers, "ri": c.read_input_registers}.get(kind)
        if call: r = call(s, count=rest[0], device_id=u)
        elif kind == "wc": r = c.write_coil(s, bool(rest[0]), device_id=u)
        elif kind == "wr": r = c.write_register(s, rest[0], device_id=u)
        elif kind == "wcs": r = c.write_coils(s, [bool(x) for x in rest], device_id=u)
        else: r = c.write_registers(s, rest, device_id=u)
        if r.isError(): print("exception", r.exception_code)
        elif not call: print("ok")
        elif kind in ("rc", "rd"): print("".join("01"[x] for x in r.bits[:rest[0]]))
        else: print(*r.registers)


def pair(name, serve, ask, want):
    device = subprocess.Popen(serve, stdout=subprocess.PIPE, text=True)
    try:
        assert device.stdout.readline() == "ready\n"; time.sleep(1)
        r = subprocess.run(ask, capture_output=True, text=True)
    finally:
        device.kill(); device.wait()
    got = r.stdout.splitlines(); wrong = [i for i in range(max(len(got), len(want))) if got[i:i + 1] != want[i:i + 1]]
    print(f"{name}: {len(want)} requests, {len(wrong)} different, exit status {r.returncode} {r.stderr.strip()[-300:]}", flush=True)
    for i in wrong[:3]: print("  line", i, "got", got[i:i + 1], "expected", want[i:i + 1])
    return len(wrong) + (r.returncode != 0)


def together(device):
    """A write and a read of the same register, sent at once: the device answers both, in their order."""
    write, read = bytes.fromhex("000100000006010600050102"), bytes.fromhex("000200000006010300050001")
    want = write + bytes.fromhex("0002000000050103020102"); served = subprocess.Popen([device, "15011"], stdout=subprocess.PIPE, text=True)
    try:
        assert served.stdout.readline() == "ready\n"; got = b""
        with socket.create_connection(("127.0.0.1", 15011), 20) as s:
            s.sendall(write + read)
            while len(got) < len(want) and (more := s.recv(260)): got += more
    except OSError as error:
        got = repr(error).encode()
    finally:
        served.kill(); served.wait()
    print("two requests sent at once:", "both answered" if got == want else f"got {got}, expected {want}"); return got != want


def alone(ours, device, folder, seed=1, count=2000):
    lines, want = script(int(seed), int(count)); file = Path(folder) / "requests.txt"; file.write_text("\n".join(lines) + "\n")
    return pair("busframe client, busframe device", [device, "15010"], [ours, "127.0.0.1:15010", str(file)], want) + together(device)


def everything(ours, device, lm, folder, seed=1, count=20000):
    lines, want = script(int(seed), int(count)); file = Path(folder) / "requests.txt"; file.write_text("\n".join(lines) + "\n")
    me = [sys.executable, "-B", str(Path(__file__).resolve())]; f = str(file); port = 15020
    def at(i): return str(port + i)
    wrong = pair("busframe client, libmodbus device", [lm, "server", at(1)], [ours, f"127.0.0.1:{at(1)}", f], want)
    wrong += pair("busframe client, pymodbus device", [*me, "server", at(2)], [ours, f"127.0.0.1:{at(2)}", f], want)
    wrong += pair("busframe client, busframe device", [device, at(3)], [ours, f"127.0.0.1:{at(3)}", f], want)
    wrong += pair("libmodbus client, busframe device", [device, at(4)], [lm, "client", at(4), f], want)
    wrong += pair("pymodbus client, busframe device", [device, at(5)], [*me, "client", at(5), f], want)
    print("different in all:", wrong); return wrong


if __name__ == "__main__":
    how, *rest = sys.argv[1:]
    if how == "server": server(int(rest[0]))
    elif how == "client": client(int(rest[0]), rest[1])
    elif how == "ours": sys.exit(bool(alone(*rest)))
    else: sys.exit(bool(everything(*rest)))
