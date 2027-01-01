#!/usr/bin/env python3
"""speed.py CLIENT LM FOLDER: 125 registers read 20,000 times from the device of libmodbus, one request at a time, by the client of
busframe, the one of libmodbus and the one of pymodbus. The time has the start of each program in it. Five runs of each, in turn."""
import subprocess, sys, time
from pathlib import Path
ours, lm, folder = sys.argv[1:]; file = Path(folder) / "speed.txt"; N = 20000; file.write_text("rh 1 0 125\n" * N)
device = subprocess.Popen([lm, "server", "15050"], stdout=subprocess.PIPE, text=True); device.stdout.readline(); time.sleep(0.5)
clients = {"busframe": [ours, "127.0.0.1:15050", str(file)], "libmodbus": [lm, "client", "15050", str(file)],
           "pymodbus": [sys.executable, "-B", str(Path(__file__).resolve().parent / "interop.py"), "client", "15050", str(file)]}
times = {k: [] for k in clients}
for _ in range(5):
    for name, command in clients.items():
        start = time.time(); r = subprocess.run(command, capture_output=True, text=True, check=True); times[name].append(time.time() - start)
        assert r.stdout.count("\n") == N
for name, t in times.items(): print(f"{name:9} {N} requests: " + " ".join(f"{x:.2f}" for x in sorted(t)) + f" s; best {1e6 * min(t) / N:.1f} us each")
device.kill()
