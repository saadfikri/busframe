#!/usr/bin/env python3
"""Compares busframe with pymodbus 3.17.0 on the examples of the specification and on many byte strings.

    python3 compare.py write SEED cases.txt
    (run the program of this folder where cases.txt is, and keep what it prints in answers.txt)
    python3 compare.py check cases.txt answers.txt
    python3 compare.py parts PROGRAM FOLDER COUNT JOBS     both, for the seeds 0 to COUNT - 1, 100,000 cases each

A part has 40,000 answers to reads, 30,000 echoes and 20,000 requests to write, all as bytes to read, and 10,000 writes to
turn into bytes. pymodbus reads the bytes on its own, and does not know what was asked. The functions below ask the rest.
Where the two differ, or where pymodbus gives up, the reason is worked out from the bytes as pymodbus's source does (the
names in brackets are its functions), and must agree with what it did. A case without a reason counts as wrong.
"""
import collections, concurrent.futures, hashlib, json, logging, os, pathlib, random, subprocess, sys
from pymodbus import __version__
from pymodbus.exceptions import ModbusException
from pymodbus.framer import FramerSocket
from pymodbus.pdu import DefinePDU
from pymodbus.pdu.pdu import PDUexception

EXAMPLES = [  # sections 6.1 to 6.6, 6.11, 6.12 and 7
    "answer 1 1 1 19 000100000006010103cd6b05", "answer 1 1 2 22 000100000006010203acdb35",
    "answer 1 1 3 3 000100000009010306022b00000064", "answer 1 1 4 1 0001000000050104" + "02000a", "answer 1 1 1 1 000100000003018102",
    "echo 1 1 5 172 65280 000100000006010500acff00", "echo 1 1 6 1 3 000100000006010600010003",
    "echo 1 1 15 19 10 000100000006010f0013000a", "echo 1 1 16 1 2 000100000006011000010002",
    "write 000100000006010500acff00", "write 000100000006010600010003", "write 000100000009010f0013000a02cd01",
    "write 00010000000b0110000100020" + "4000a0102", "set 1 1 5 172 1", "set 1 1 6 1 3",
    "set 1 1 15 19 1 0 1 1 0 0 1 1 1 0", "set 1 1 16 1 10 258",
]
SIZE = 100_000 + len(EXAMPLES)
ANSWERS, REQUESTS = FramerSocket(False, None), FramerSocket(True, None)
LIMIT = {1: 2000, 2: 2000, 3: 125, 4: 125, 15: 1968, 16: 123}


def cases(seed):
    rng = random.Random(seed); yield from EXAMPLES
    def who(): return rng.choice([rng.randint(0, 65535), rng.randint(0, 3)]), rng.randint(0, 255)
    def bit_list(n): return [rng.random() < 0.5 for _ in range(n)]
    def word_list(n): return [rng.randint(0, 65535) for _ in range(n)]
    def frame(framer, pdu): return bytearray(framer.buildFrame(pdu))
    def read(): t, u = who(); f = rng.randint(1, 4); return [t, u, f, rng.randint(1, rng.choice([20, LIMIT[f]]))]
    def answer(t, u, f, n):
        if rng.random() < 0.15: return frame(ANSWERS, PDUexception(u, f, rng.randint(0, 255), transaction_id=t))
        what = {"bits": bit_list(n)} if f < 3 else {"registers": word_list(n)}
        return frame(ANSWERS, DefinePDU.pdu_table[f](False, u, t, **what))
    def write():
        t, u = who(); f = rng.choice([5, 6, 15, 16])
        return [t, u, f, rng.choice([rng.randint(0, 65535), rng.randint(0, 3)]), number(f)]
    def number(f):
        if f == 5: return rng.choice([0, 0xFF00])
        return rng.randint(0, 65535) if f == 6 else rng.randint(1, rng.choice([20, LIMIT[f]]))
    def pdu(request, t, u, f, s, n):
        kind = DefinePDU.pdu_table[f]
        if f == 5: return kind(request, u, t, address=s, bits=[n != 0])
        if f == 6: return kind(request, u, t, address=s, registers=[n])
        if not request: return kind(False, u, t, address=s, count=n)
        return kind(True, u, t, address=s, bits=bit_list(n)) if f == 15 else kind(True, u, t, address=s, registers=word_list(n))
    def echo(t, u, f, s, n):
        if rng.random() < 0.15: return frame(ANSWERS, PDUexception(u, f, rng.randint(0, 255), transaction_id=t))
        return frame(ANSWERS, pdu(False, t, u, f, s, n))
    def spoiled(b):
        act = rng.randint(0, 3)
        if act < 2: b[rng.randrange(min(len(b), 14) if act else len(b))] = rng.randint(0, 255)
        elif act == 2: del b[rng.randrange(len(b)):]
        else: b += rng.randbytes(rng.randint(1, 20))
        return b
    def chance(t, u, functions=()):
        """Bytes by chance, behind nothing or behind a header that is right (and then sometimes one of the functions)."""
        if rng.random() < 0.5: return rng.randbytes(rng.randint(0, 40))
        body = bytearray(rng.randbytes(rng.randint(1, 40)))
        if functions and rng.random() < 0.7:
            body[0] = rng.choice(functions)
            if rng.random() < 0.6: body = (body + bytes(5))[:rng.choice([2, 5])]
        return t.to_bytes(2, "big") + bytes(2) + (len(body) + 1).to_bytes(2, "big") + bytes([u]) + body
    for i in range(40_000):
        ask = read(); way = i % 5
        if way < 2: b = chance(ask[0], ask[1])
        elif way == 2: b = answer(*ask)
        elif way == 3: b = spoiled(answer(*ask))
        else:  # the answer to another request
            old = [new if rng.random() < 0.3 else same for new, same in zip(read(), ask)]
            if rng.random() < 0.5: old[3] = ask[3] + rng.randint(-9, 9)
            old[3] = min(max(old[3], 1), LIMIT[old[2]]); b = answer(*old)
        yield f"answer {' '.join(map(str, ask))} {b.hex()}"
    for i in range(30_000):
        ask = write(); way = i % 5
        if way == 0: b = chance(ask[0], ask[1], (ask[2], ask[2] + 128, 5, 6, 15, 16))
        elif way < 3: b = echo(*ask)
        elif way == 3: b = spoiled(echo(*ask))
        else:  # the echo of another write
            old = [new if rng.random() < 0.3 else same for new, same in zip(write(), ask)]
            if not may_write(old[2], old[4]): old[4] = number(old[2])
            b = echo(*old)
        yield f"echo {' '.join(map(str, ask))} {b.hex()}"
    for i in range(20_000):
        ask = write(); way = i % 4
        b = chance(ask[0], ask[1], (5, 6, 15, 16)) if way == 0 else frame(REQUESTS, pdu(True, *ask))
        if way == 3: b = spoiled(b)
        if way == 2 and rng.random() < 0.5 and ask[2] > 6:  # how many, or the byte count, is another one
            b[rng.choice([11, 12])] = rng.choice([0, 1, rng.randint(0, 255)])
        yield f"write {b.hex()}"
    for i in range(10_000):
        t, u, f, s, n = write()
        values = [n and 1] if f == 5 else [n] if f == 6 else [int(x) for x in bit_list(n)] if f == 15 else word_list(n)
        yield f"set {t} {u} {f} {s} {' '.join(map(str, values))}"


def first_frame(framer, b, t=None):
    """The first frame of the bytes as pymodbus takes it, or what busframe should say of them, and why."""
    used, dev, tid, frame = framer.intern_decode(b); length = b[4] * 256 + b[5] if len(b) > 5 else None
    if len(b) == 7 and (b[2] or b[3] or not 2 <= length <= 254):
        assert not used; return None, "bad", "7 bytes show a bad header, and pymodbus waits for 8 [intern_decode: MIN_SIZE]"
    if len(b) > 7 and not (b[2] or b[3]) and 254 < length <= 258:
        return None, "bad", "a length of 255 to 258, that pymodbus takes; section 4.1 stops at 260 bytes in all [intern_decode: MAX_SIZE = 264]"
    if not used:
        assert len(b) < 7 or len(b) < length + 6; return None, "more", None
    if not frame:
        assert b[2] or b[3] or not 2 <= length <= 254; return None, "bad", None
    if used != length + 6:
        assert length == 2 and len(b) == 9 and used == 9
        said = "wrong" if b[0] * 256 + b[1] == t else "other"
        return None, said, "9 bytes whose length says 8 in all: pymodbus reads 9 [intern_decode: msg_len == 8 and data_len == 9]"
    return (used, dev, tid, frame), None, None


def decoded(framer, b, used, frame, sizes):
    """What pymodbus makes of the frame, or why it gives up. `sizes` says which sizes are right for the functions that
    busframe reads, from the specification."""
    g = frame[1]; kind = DefinePDU.lookupPduClass(frame)
    try:
        return framer.handleFrame(b[:used], 0, 0)[1], None
    except ModbusException:
        if kind is None:
            assert g not in sizes; return None, "a function that pymodbus doesn't know [lookupPduClass]"
        if kind is PDUexception and framer is REQUESTS: return None, "an exception, where a request should be [handleFrame]"
        assert len(frame) != kind.calculatePduSize(framer is REQUESTS, frame) and (g not in sizes or not sizes[g](frame))
        return None, "the size is not that of this function's frame [calculatePduSize]"


def another(t, u, tid, dev):
    passes = ", that pymodbus lets pass since one is 0 [handleFrame: exp_devid, exp_tid]"
    if tid != t: return "other", "another transaction" + ("" if (u and dev != u) or (t and tid) else passes)
    if dev != u: return "wrong", "another unit" + ("" if u else passes)
    return None, None


def expected_answer(t, u, f, n, b):
    first, said, why = first_frame(ANSWERS, b, t)
    if not first: return said, why
    used, dev, tid, frame = first; g = frame[1]
    said, why = another(t, u, tid, dev)
    if why: return said, why
    least = 1 if f < 3 else 2  # bytes of data: one of bits, or a register, and pymodbus takes no less [calculatePduSize]
    data = lambda x: len(x) > 2 and least <= x[2] == len(x) - 3
    pdu, why = decoded(ANSWERS, b, used, frame, {f: data, f + 128: lambda x: len(x) == 3})
    if why: return "wrong", why
    if g > 128: return (f"exception {frame[2]}", None) if g == f + 128 and pdu.exception_code == frame[2] else ("wrong", "an exception to another function")
    if g != f: return "wrong", "another function"
    if isinstance(pdu, PDUexception):  # `from_bytes` gave a text, and pymodbus made an exception of its own
        if f > 2 and frame[2] % 2: return "wrong", "an odd byte count for registers [from_bytes]"
        assert frame[2] > 250; return "wrong", "more than 125 registers or 2000 bits [verify]"
    if f < 3:
        if len(pdu.bits) != (n + 7) // 8 * 8: return "wrong", "bits for another count, that pymodbus can't see"
        return "bits " + "".join("01"[x] for x in pdu.bits[:n]), None
    if len(pdu.registers) != n: return "wrong", "registers for another count, that pymodbus can't see"
    return "registers" + "".join(f" {x}" for x in pdu.registers), None


def may_write(f, n): return n in (0, 0xFF00) if f == 5 else f == 6 or 1 <= n <= LIMIT[f]


def expected_echo(t, u, f, s, n, b):
    first, said, why = first_frame(ANSWERS, b, t)
    if not first: return said, why
    used, dev, tid, frame = first; g = frame[1]
    said, why = another(t, u, tid, dev)
    if why: return said, why
    pdu, why = decoded(ANSWERS, b, used, frame, {f: lambda x: len(x) == 6, f + 128: lambda x: len(x) == 3})
    if why: return "wrong", why
    if g > 128: return (f"exception {frame[2]}", None) if g == f + 128 and pdu.exception_code == frame[2] else ("wrong", "an exception to another function")
    if g != f: return "wrong", "another function"
    if isinstance(pdu, PDUexception):
        assert not may_write(f, frame[4] * 256 + frame[5]); return "wrong", "a number after the address that no write may have [from_bytes, verify]"
    if pdu.address != s: return "wrong", "the echo of another address, that pymodbus can't see"
    got = pdu.bits[0] * 0xFF00 if f == 5 else pdu.registers[0] if f == 6 else pdu.count
    if got != n: return "wrong", "the echo of another value or of another count, that pymodbus can't see"
    return "done", None


def expected_write(b):
    first, said, why = first_frame(REQUESTS, b)
    if not first: return said, why
    used, dev, tid, frame = first; g = frame[1]
    one = lambda x: len(x) == 6
    several = lambda x: len(x) > 7 and len(x) == 7 + x[6]
    pdu, why = decoded(REQUESTS, b, used, frame, {5: one, 6: one, 15: several, 16: several})
    if why: return "other", why
    if g not in (5, 6, 15, 16): return "other", "a function that isn't a write of ours"
    if isinstance(pdu, PDUexception):
        n = frame[4] * 256 + frame[5]
        if not may_write(g, n): return "other", "a number after the address that no write may have [from_bytes, verify]"
        assert g > 6 and frame[6] != ((n + 7) // 8 if g == 15 else 2 * n); return "other", "a byte count that is not that of the count [from_bytes]"
    who = f"{tid} {dev} {pdu.address}"
    if g == 5: return f"coil {who} {int(pdu.bits[0])}", None
    if g == 6: return f"register {who} {pdu.registers[0]}", None
    if g == 15: return f"coils {who} " + "".join("01"[x] for x in pdu.bits), None
    return f"registers {who}" + "".join(f" {x}" for x in pdu.registers), None


def expected_set(t, u, f, s, *values):
    what = {"bits": [x != 0 for x in values]} if f in (5, 15) else {"registers": list(values)}
    return REQUESTS.buildFrame(DefinePDU.pdu_table[f](True, u, t, address=s, **what)).hex(), None


def expected(line):
    kind, *rest = line.split(" ")
    if kind == "set": return expected_set(*map(int, rest))
    return {"answer": expected_answer, "echo": expected_echo, "write": expected_write}[kind](*map(int, rest[:-1]), bytes.fromhex(rest[-1]))


def write(seed, path):
    with open(path, "w") as out: out.writelines(line + "\n" for line in cases(seed))


def check(path, answers):
    lines = open(path).read().splitlines(); got = open(answers).read().splitlines()
    assert len(lines) == len(got) == SIZE, (len(lines), len(got))
    rules, seen, wrong = collections.Counter(), collections.Counter(), []
    for line, said in zip(lines, got):
        kind = line.split(" ", 1)[0]
        try:
            want, rule = expected(line)
        except AssertionError:
            want, rule = "no reason found", None
        seen[kind + ": " + ("bytes" if kind == "set" else want.split(" ")[0])] += 1
        rules[f"{kind:6} {rule}"] += rule is not None
        if want != said: wrong.append(f"{line}\n  read_answer: {said}\n  expected:    {want}")
    return {"cases": len(lines), "answers": seen, "rules": +rules, "wrong": len(wrong), "first": wrong[:3]}


def part(program, folder, seed):
    logging.disable(logging.CRITICAL)
    here = pathlib.Path(folder) / f"part-{seed}"; here.mkdir(parents=True); write(seed, here / "cases.txt")
    with open(here / "answers.txt", "w") as out: subprocess.run([program], cwd=here, stdout=out, check=True)
    found = check(here / "cases.txt", here / "answers.txt"); found["sha256"] = hashlib.sha256((here / "cases.txt").read_bytes()).hexdigest()
    for name in ("cases.txt", "answers.txt"): os.remove(here / name)
    here.rmdir(); return seed, found


def report(total, parts=1):
    print(f"parts: {parts}, cases: {total['cases']}", dict(sorted(total["answers"].items())))
    for rule, count in total["rules"].most_common(): print(f"  {count:8}  {rule}")
    for text in total["first"]: print("DIFFERENT", text)
    print("different:", total["wrong"]); sys.exit(bool(total["wrong"]))


if __name__ == "__main__":
    logging.disable(logging.CRITICAL); how, *rest = sys.argv[1:]
    if __version__ != "3.17.0": sys.exit(f"this needs pymodbus 3.17.0, and this is {__version__}")
    if how == "write": write(int(rest[0]), rest[1])
    elif how == "check": report(check(rest[0], rest[1]))
    else:
        total = {"cases": 0, "answers": collections.Counter(), "rules": collections.Counter(), "wrong": 0, "first": []}
        with concurrent.futures.ProcessPoolExecutor(int(rest[3])) as pool:
            for seed, found in pool.map(part, *zip(*[(os.path.abspath(rest[0]), rest[1], s) for s in range(int(rest[2]))])):
                for key in total: total[key] += found[key]
                print(f"part {seed}: {found['cases']} cases, {found['wrong']} different, sha256 {found['sha256']}", flush=True)
        report(total, int(rest[2]))
