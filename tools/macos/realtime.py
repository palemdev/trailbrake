#!/usr/bin/python3 -I
"""Makes the thread of the car a real-time one, in the copy of game/session that stock Rust compiles for macOS.

    realtime.py FILE     changes all.rs, as game/session/stock.py wrote it

macOS lets the sleeps of other threads run over by milliseconds. The source for Rattle stays as it is, with its proof. The
script stops if it doesn't find the thread's function.
"""
import sys
from pathlib import Path

START = """fn run<E: Engine, L: Line>(shared: &Mutex<Shared>, mut engine: E, line: L, mut net: Option<Net>, start: &Instant) -> Timing {
"""
CALL = """    // SAFETY: it takes nothing, and changes only how the calling thread is scheduled.
    unsafe { tb_macos_realtime() };
"""
DECLARED = """
// In tools/macos/realtime.c.
unsafe extern "C" {
    fn tb_macos_realtime();
}
"""

if len(sys.argv) != 2:
    sys.exit(__doc__)
file = Path(sys.argv[1])
text = file.read_text()
if text.count(START) != 1:
    sys.exit("realtime.py: the thread's function in game/session/src/all.rt isn't as this script knows it")
file.write_text(text.replace(START, START + CALL) + DECLARED)
