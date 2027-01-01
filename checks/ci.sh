#!/bin/bash
# ci.sh PART: what one job of .github/workflows/check.yml runs. It also works in any fresh Linux x86-64 with the network.
set -euo pipefail
cd "$(dirname "$0")/.."
case $1 in
  proofs)
    python3 checks/docs.py
    python3 checks/replay.py --no-bugs
    python3 checks/release.py replay-work/compiler/rattle-x86_64-linux dist ;;
  bugs-[123]) python3 checks/replay.py --only-bugs "${1#bugs-}/3" ;;
  others)
    python3 checks/replay.py --only-bugs 0/1
    bash checks/others.sh replay-work/compiler/rattle-x86_64-linux replay-work/others 10 5000 | tee replay-results/others.txt ;;
  *) echo "no such part: $1"; exit 2 ;;
esac
