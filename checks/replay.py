#!/usr/bin/env python3
"""Proves busframe again from nothing, on Linux x86-64, and checks that each planted bug of bugs.py is refused.

    python3 replay.py [--work DIR] [--results DIR] [--archive FILE | --compiler DIR] [--jobs N]
                      [--no-bugs | --only-bugs K/N]

Needs Python 3.11.4 or newer, about 7 GB of memory and 7 GB of disk. It downloads the compiler package of Rattle
0.1.0-preview.4 (314 MB) from its release page, and stops if its SHA-256 is not the one below. --archive takes a copy
that you downloaded, and --compiler a folder where it is unpacked (each of its files is then checked). It changes
nothing outside --work (default: ./replay-work) and --results (default: ./replay-results). The package is
copied into --work, so a folder inside the package is refused, except below a name of LEFT_OUT, as the defaults are.

Each command's full output is a file in --results. Exit status: 0 if every step gave what is written here, 1 if one
didn't or had no end after an hour, 2 if the steps could not be run.
"""
import argparse, hashlib, os, platform, re, shutil, signal, subprocess, sys, tarfile, time, urllib.request
from pathlib import Path

from bugs import BUGS, MISUSE
from client_bugs import CLIENT_BUGS

VERSION = "0.1.0-preview.4"
LIMIT = 3600  # seconds for one step
URL = f"https://github.com/rattle-foundation/rattle/releases/download/v{VERSION}/rattle-x86_64-linux.tar.xz"
ARCHIVE = "28c8ecdd1abdf68c17d87b962b176458b3c00cf6e19b6eb7bab692b1baa77ef8"
SUMS = "e5c23282657ce4fbbd148525b562474f5aa7957ec72c596392dcf2b7d37d193d"  # the file SHA256SUMS in the archive
ROOT = Path(__file__).resolve().parent.parent
LEFT_OUT = shutil.ignore_patterns("target", ".git", "replay-work", "replay-results", "dist", "__pycache__")
EXAMPLES = ("examples/read", "examples/device", "checks/compare", "checks/interop/client")
TESTS = [7, 10, 21, 25, 29]  # of each file of tests/, the smallest first
PRINTED = [
    "guide: a request to read", "cut: not a whole frame yet", "length 255: not Modbus",
    "function 6: to be answered with an exception", "there and back: a request to read", "answer: registers",
    "answer to request 2: about another request", "answer to a request for 4: a wrong answer to this request",
    "exception: an exception", "registers and back: registers", "bits and back: bits", "write: one coil",
    "echo: the device says that it wrote", "echo of coil 0xad: a wrong echo of this write", "write several: several registers"]


FORGED = ["Answer::Bits { values: vec![true] }", "Echo::Done", "Write::Coil { transaction: 1, unit: 1, address: 0, on: true }",
          "Frame::Read { transaction: 1, unit: 1, function: 3, start: 0, count: 1 }"]
REFUSED = re.compile(r"^error: this (type has private fields, or may gain more|doesn't match how a struct or a variant is declared)", re.M)


def proof_names(output, proofs):
    """The answers of proofs/Lib.antt that an error is in: a goal with its own answer is not listed as a goal."""
    lines = proofs.splitlines()
    for at in re.findall(r"^error: (?!`[\w-]+` has goals|module )[^\n]*\n +--> \S*proofs/Lib\.antt:(\d+):", output, re.M):
        yield "proof of " + [x.split()[1] for x in lines[:int(at)] if x.startswith("pub ")][-1]


def passed(output):
    return sorted(int(x) for x in re.findall(r"test result: ok\. (\d+) passed; 0 failed", output) if x != "0")


def failed(output):
    return set(re.findall(r"^test (\w+)[^\n]* FAILED$", output, re.M))


def proved(output, crate):
    return bool(re.search(rf"Proved .*`{crate}`", output))


def stop(why):
    print("cannot run:", why); sys.exit(2)


def sha256(path):
    with open(path, "rb") as f:
        return hashlib.file_digest(f, "sha256").hexdigest()


def compiler(args, work):
    if args.compiler:
        folder = Path(args.compiler).resolve(); sums = folder / "SHA256SUMS"
        if not sums.is_file() or sha256(sums) != SUMS:
            stop(f"{folder} is not the package of {VERSION}")
        for line in sums.read_text().splitlines():
            want, name = line.split(" *", 1)
            if not (folder / name).is_file() or sha256(folder / name) != want:
                stop(f"{folder / name} is not the file of the release")
        return folder, f"{folder}, each file checked against SHA256SUMS ({SUMS})"
    archive = Path(args.archive).resolve() if args.archive else work / "rattle-x86_64-linux.tar.xz"
    if not args.archive and not archive.is_file():
        print("downloading", URL, flush=True)
        part = archive.with_suffix(".part")
        with urllib.request.urlopen(URL, timeout=60) as source, open(part, "wb") as out:
            shutil.copyfileobj(source, out, 1 << 20)
        part.rename(archive)
    if not archive.is_file() or sha256(archive) != ARCHIVE:
        stop(f"{archive} does not have the SHA-256 {ARCHIVE}")
    folder = work / "compiler"; shutil.rmtree(folder, ignore_errors=True)
    with tarfile.open(archive) as t:
        t.extractall(folder, filter="data")
    return folder / "rattle-x86_64-linux", f"{URL if not args.archive else archive}, SHA-256 {ARCHIVE}"


def readme(copy, rattle, check):
    """The program of README.md builds."""
    folder = copy / "examples/readme"; (folder / "src").mkdir(parents=True)
    shutil.copy(copy / "examples/read/Rattle.json", folder)
    (folder / "src/main.rs").write_text(re.search(r"```rust\n(.*?)```", (copy / "README.md").read_text(), re.S)[1])
    check("build-readme", folder, [*rattle, "build"], lambda c, o: c == 0)


def device(copy, rattle, check):
    """The two examples talk to each other."""
    at = copy / "examples/device"
    served = subprocess.Popen([str(at / "target/debug/device"), "15502"], stdout=subprocess.PIPE, text=True)
    try:
        served.stdout.readline()
        for name, ask, lines in (("registers", ["1", "0", "2"], ["0 0", "1 0"]), ("past-the-end", ["1", "1008", "1"], ["the device answered with exception 2"]),
                                 ("too-many", ["1", "0", "126"], ["the protocol has no such request: 1 to 125 registers, and none past 65535"])):
            check(f"run-read-{name}", copy / "examples/read", ["target/debug/read", "127.0.0.1:15502", *ask],
                  lambda c, o: c == (name != "registers") and o.splitlines() == lines)
    finally:
        served.kill(); served.wait()
    check("requests", copy, [sys.executable, "-B", "checks/interop/interop.py", "ours", "checks/interop/client/target/debug/interop",
                             "examples/device/target/debug/device", "."], lambda c, o: c == 0 and "2036 requests, 0 different" in o)


def reading(copy, prove, check):
    """A whole program that reads and writes with the client is proved, and then talks to the example device."""
    at = copy / "checks/reading"; binary = at / "target/prove/bin/reading"
    check("prove-client-program", at, prove, lambda c, o: c == 0 and proved(o, "busframe_client") and "Made the proved program" in o)
    served = subprocess.Popen([str(copy / "examples/device/target/debug/device"), "15503"], stdout=subprocess.PIPE, text=True)
    try:
        served.stdout.readline()
        check("run-client-program", at, [str(binary) if binary.is_file() else "false"],
              lambda c, o: c == 0 and o.splitlines() == ["Some((0, 0))", "the device says that it wrote: true", "Some((0, 258))"])
    finally:
        served.kill(); served.wait()


def main():
    p = argparse.ArgumentParser(description="Proves busframe again, and planted bugs that must be refused.")
    p.add_argument("--work", default="replay-work"); p.add_argument("--results", default="replay-results")
    p.add_argument("--archive"); p.add_argument("--compiler"); p.add_argument("--jobs", default="2")
    some = p.add_mutually_exclusive_group(); some.add_argument("--no-bugs", action="store_true", help="leave out the planted bugs, which take most of the time")
    some.add_argument("--only-bugs", metavar="K/N", help="only the K-th of N parts of the planted bugs; 0/1 only fetches the compiler")
    args = p.parse_args()
    which, parts = 0, 0
    if args.only_bugs is not None:
        if not re.fullmatch(r"0/1|[1-9]\d?/[1-9]\d?", args.only_bugs): p.error("--only-bugs takes K/N, as 1/3")
        which, parts = (int(x) for x in args.only_bugs.split("/"))
        if which > parts or parts > len(BUGS): p.error(f"--only-bugs takes K/N with K at most N, and N at most {len(BUGS)}")
    for folder in (Path(args.work).resolve(), Path(args.results).resolve()):
        if folder.is_relative_to(ROOT) and not LEFT_OUT("", folder.relative_to(ROOT).parts):
            p.error(f"{folder} would be copied with the package: take a folder outside {ROOT}, or the default")
    if sys.version_info < (3, 11, 4): stop("this needs Python 3.11.4 or newer")
    if platform.system() != "Linux" or platform.machine() != "x86_64": stop("this needs Linux on x86-64")
    work, results = Path(args.work).resolve(), Path(args.results).resolve()
    work.mkdir(parents=True, exist_ok=True); results.mkdir(parents=True, exist_ok=True)
    try:
        kit, origin = compiler(args, work)
    except (OSError, tarfile.TarError) as error:
        stop(error)
    summary, wrong = [], 0

    def say(line):
        print(line, flush=True); summary.append(line)
        (results / "summary.txt").write_text("\n".join(summary) + "\n")

    def run(name, folder, command):
        start = time.time()
        r = subprocess.Popen(command, cwd=folder, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, errors="replace", start_new_session=True)
        try:
            out, code = r.communicate(timeout=LIMIT)[0], r.returncode
        except subprocess.TimeoutExpired:
            os.killpg(r.pid, signal.SIGKILL); out, code = r.communicate()[0], None
        end = f"exit status {code}" if code is not None else f"stopped after {LIMIT} s"
        (results / f"{name}.txt").write_text(f"$ {' '.join(command)}\n{out}[{end}, {time.time() - start:.1f} s]\n")
        return code, out, time.time() - start

    def check(name, folder, command, good):
        nonlocal wrong
        code, out, seconds = run(name, folder, command); ok = code is not None and good(code, out); wrong += not ok
        say(f"{'as expected' if ok else 'NOT AS EXPECTED':15} {seconds:6.1f} s  {name}: {'no end' if code is None else f'exit status {code}'}")

    def fresh():
        copy = work / "copy"; shutil.rmtree(copy, ignore_errors=True); shutil.copytree(ROOT, copy, ignore=LEFT_OUT); return copy

    def planted(file, old, new, name):
        """A copy of the package with one text of a source file replaced."""
        copy = fresh(); path = copy / file; source = path.read_text()
        if source.count(old) != 1: stop(f"the text of `{name}` is not in {file} exactly once")
        path.write_text(source.replace(old, new)); return copy

    def mine(bugs):
        return [] if args.no_bugs else bugs if not parts else [b for i, b in enumerate(bugs) if which and i % parts == which - 1]

    rattle = [sys.executable, str(kit / "cargo-rattle")]; prove = [*rattle, "prove", "--no-cache", "-j", args.jobs]
    say(f"compiler: {origin}")
    say("version: " + run("version", work, [*rattle, "--version"])[1].strip())
    say(f"system: {platform.platform()}, Python {platform.python_version()}")
    copy = fresh(); program = copy / "checks/demo"
    for f in sorted(copy.rglob("*")):
        if f.is_file(): say(f"source: {sha256(f)}  {f.relative_to(copy)}")

    if not args.only_bugs:
        check("check", copy, [*rattle, "check"], lambda c, o: c == 0)
        check("test", copy, [*rattle, "test"], lambda c, o: c == 0 and passed(o) == TESTS)
        for example in EXAMPLES:
            check("build-" + example.replace("/", "-"), copy / example, [*rattle, "build"], lambda c, o: c == 0)
        check("docs", copy, [sys.executable, "-B", "checks/docs.py"], lambda c, o: c == 0)
        readme(copy, rattle, check)
        device(copy, rattle, check)
        check("prove-library", copy, prove, lambda c, o: c == 0 and proved(o, "busframe") and proved(o, "busframe_client"))
        check("status-library", copy, [*rattle, "status"], lambda c, o: c == 0 and " 0 unproved" in o)
        check("prove-witness", copy / "checks/witness", prove, lambda c, o: c == 0 and proved(o, "witness"))
        check("prove-program", program, prove, lambda c, o: c == 0 and proved(o, "busframe") and "Made the proved program" in o)
        check("status-program", program, [*rattle, "status"],
              lambda c, o: c == 0 and bool(re.search(r"^\s+proved\s+example::name\s", o, re.M)) and "example::write_name" in o and " 0 unproved" in o)
        binary = program / "target/prove/bin/example"
        if binary.is_file():
            check("run-program", program, [str(binary)], lambda c, o: c == 0 and o.splitlines() == PRINTED)
        else:
            wrong += 1; say("NOT AS EXPECTED          run-program: there is no proved program")

        reading(copy, prove, check)

        # Another crate can't write the values that a reader gives.
        for number, value in enumerate(FORGED):
            program = fresh() / "checks/demo"; main = program / "src/main.rt"
            main.write_text(main.read_text() + f"\npub fn forged() -> {value.split('::')[0]} {{\n    {value}\n}}\n")
            check(f"forged-{number + 1}", program, [*rattle, "check"], lambda c, o: c != 0 and o.count("error: this") == 1 and REFUSED.search(o))

        # The lines that stop a caller that isn't proved: without one, its tests must fail.
        for number, (file, old, new, tests) in enumerate(MISUSE):
            library = planted(f"src/{file}.rt", old, new, f"misuse {number + 1}")
            check(f"misuse-{number + 1}", library, [*rattle, "test", "--no-fail-fast"],
                  lambda c, o: c != 0 and failed(o) == set(tests.split()))

    # The client is tested, and not proved: each bug must make its test fail.
    for name, what, file, old, new, test in mine(CLIENT_BUGS):
        library = planted(f"client/src/{file}.rt", old, new, name)
        check(f"client-bug-{name}", library, [*rattle, "test", test], lambda c, o: c != 0 and failed(o) == {test})

    for name, what, file, old, new, function, goals in mine(BUGS):
        library = planted(f"src/{file}.rt", old, new, name)
        code, out, seconds = run(f"bug-{name}", library, prove)
        seen = set(re.findall(r"^\s+goal ([A-Za-z0-9_-]+), line \d+", out, re.M))
        seen |= set(proof_names(out, (library / "proofs/Lib.antt").read_text()))
        where = set(re.findall(r"error: `([\w-]+)` has goals", out))
        where |= {function if x.startswith(f"proof of {function}-") else x for x in seen if x.startswith("proof of ")}
        ok = code == 101 and "Proved" not in out and where == {function} and seen == goals; wrong += not ok
        say(f"{'refused' if ok else 'NOT AS EXPECTED':15} {seconds:6.1f} s  bug `{name}` ({what}): `{function}`, {', '.join(sorted(seen)) or 'no goal'}")
    if args.no_bugs: say("the planted bugs were left out")
    if args.only_bugs: say(f"only part {args.only_bugs} of the planted bugs: {len(mine(BUGS))} of {len(BUGS)}, and {len(mine(CLIENT_BUGS))} of {len(CLIENT_BUGS)} of the client")
    say("everything as expected" if not wrong else f"{wrong} not as expected")
    sys.exit(bool(wrong))


if __name__ == "__main__":
    main()
