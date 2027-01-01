#!/bin/bash
# others.sh COMPILER FOLDER [PARTS] [REQUESTS]: compares busframe with pymodbus 3.17.0 and libmodbus 3.2.0.
# COMPILER is the folder of the compiler package, and FOLDER a new one for what this makes. Needs Linux x86-64, Python 3.11.4
# or newer, a C compiler, make and the network. PARTS are 100,000 cases each (default 2), and REQUESTS are for each pair (2000).
set -euo pipefail
here=$(cd "$(dirname "$0")/.." && pwd); kit=$(cd "$1" && pwd); parts=${3:-2}; requests=${4:-2000}
mkdir "$2"; cd "$2"; out=$PWD
mkdir depot; (cd "$here" && cp -r Rattle.json src specs proofs client checks examples "$out/depot/"); export RATTLE_COMPILER=$kit
for program in checks/compare checks/interop/client examples/device; do (cd depot/$program && python3 "$kit/cargo-rattle" build --release); done

echo "pymodbus==3.17.0 --hash=sha256:92f26f6e7b3a1322b37e15c0a824e5a5d3eb193a146ca7314c354b3ac777e090" > requirements.txt
python3 -m venv venv; venv/bin/pip install --quiet --require-hashes --no-deps -r requirements.txt
python3 - <<'P'
import urllib.request
urllib.request.urlretrieve("https://github.com/stephane/libmodbus/releases/download/v3.2.0/libmodbus-3.2.0.tar.gz", "libmodbus.tar.gz")
P
echo "72239f319b9b8483e3d393c5a60865d734fcff18a8abbb2486e389834a2f6ef1  libmodbus.tar.gz" | sha256sum --check
tar xf libmodbus.tar.gz
(cd libmodbus-3.2.0 && ./configure --prefix="$out/lm" --disable-shared --enable-static --disable-tests && make && make install) > libmodbus.log 2>&1
cc -O2 -Wall -I lm/include/modbus depot/checks/interop/lm.c lm/lib/libmodbus.a -o lm/lm

release=target/release
venv/bin/python -B depot/checks/compare/compare.py parts "$PWD/depot/checks/compare/$release/compare" "$out" "$parts" 2
venv/bin/python -B depot/checks/interop/interop.py all "$PWD/depot/checks/interop/client/$release/interop" \
  "$PWD/depot/examples/device/$release/device" "$PWD/lm/lm" "$out" 1 "$requests"
