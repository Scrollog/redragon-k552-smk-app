"""Bridge between the Rust tests and the firmware emulator of the smk folder.

Usage: python bridge.py <smk folder> <build folder>
One command per line, one answer per line:
  send <hex>           the reply packet in hex, "none", or "halt" when the keyboard restarts
  key <ms> <row> <col> [<row> <col>...]
                       reports sent to the PC while the keys are pressed, one after the other,
                       and released together
  power                unplugs and plugs: only the saved memory stays
  fails                wrong flash writes since the start
"""
import os
import sys

sys.dont_write_bytecode = True  # nothing is written in the smk folder
smk, build = (os.path.abspath(p) for p in sys.argv[1:3])
sys.argv[1:] = [build]
sys.path.insert(0, os.path.join(smk, "tools", "emulador_k552"))
answers, sys.stdout = sys.stdout, sys.stderr  # the helpers print too

import lib  # noqa: E402

REPLY_MS = 2000  # as the app does


def send(e, packet):
    e.rep.clear()
    e.outq.append(packet)
    for _ in range(REPLY_MS):
        lib.run(e, 1)
        if e.halt:
            return "halt"
        for _, _, data in e.rep:
            # the emulator may show an old reply again: only the one to this request counts
            if len(data) == 32 and data[:3] == packet[:3]:
                return data.hex()
    return "none"


def key(e, ms, *cells):
    lib.reps(e)
    for cell in zip(cells[::2], cells[1::2]):
        e.keys = e.keys | {cell}
        lib.run(e, 30)
    e.keys = set()
    lib.run(e, ms)
    return " ".join(data for _, data in lib.reps(e)) or "none"


def main():
    e = lib.boot()
    bad = 0
    print("ready", file=answers, flush=True)
    for line in sys.stdin:
        command, *args = line.split()
        if command == "send":
            answer = send(e, bytes.fromhex(args[0]))
        elif command == "key":
            answer = key(e, *(int(a) for a in args))
        elif command == "power":
            bad += e.bad
            e = lib.boot(bytes(e.rom[lib.FL0:lib.FL1]))
            answer = "ready"
        elif command == "fails":
            answer = str(bad + e.bad)
        else:
            answer = "unknown"
        print(answer, file=answers, flush=True)


main()
