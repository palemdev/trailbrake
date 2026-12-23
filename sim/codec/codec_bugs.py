#!/usr/bin/env python3
"""Plants one bug at a time in the codec, builds it, and prints the goal that fails.

It edits this worktree and puts each file back, so commit first. Run it with no argument for all bugs, or with a
part of a bug's name. It exits with 1 if a bug gets through, or if a harmless change is refused."""

import pathlib
import re
import subprocess
import sys

CODEC = pathlib.Path(__file__).resolve().parent
ROOT = CODEC.parents[1]
READER, WRITER, SPECS = "src/reader.rt", "src/writer.rt", "specs/Lib.antt"

# The claim, the bug, the file, the text to replace (its first match), and what replaces it.
BUGS = [
    ("round trip", "read_u16 takes the high byte first", READER, "u16::from_le_bytes", "u16::from_be_bytes"),
    ("round trip", "write_u16 puts the high byte first", WRITER,
     "write_u16(&mut self, value: u16)\n        ensures { specs.Writes specs.u16 value self.old self.new }\n    {\n"
     "        self.bytes.extend_from_slice(&value.to_le_bytes());",
     "write_u16(&mut self, value: u16)\n        ensures { specs.Writes specs.u16 value self.old self.new }\n    {\n"
     "        self.bytes.extend_from_slice(&value.to_be_bytes());"),
    ("round trip", "read_f64 gives every NaN the same bits", READER, "        Some(f64::from_bits(bits))",
     "        let value = f64::from_bits(bits);\n        Some(if value.is_nan() { f64::from_bits(0x7ff8 << 48) } else { value })"),
    ("round trip", "read_i32 drops the sign bit", READER, "        Some(bits.cast_signed())",
     "        Some((bits & 0x7fff_ffff).cast_signed())"),
    ("round trip", "read_u8 always gives None", READER, "        Some(u8::from_le_bytes(bytes))",
     "        let _unused: [u8; 1] = bytes;\n        None"),
    ("round trip", "write_bytes refuses a value of exactly the limit", WRITER, "value.len() > limit as usize",
     "value.len() >= limit as usize"),
    ("sequences", "read_bytes doesn't step over the bytes it gives", READER,
     "        let (value, rest) = ahead.left.split_at_checked(len as usize)?;\n        self.left = rest;",
     "        let (value, _rest) = ahead.left.split_at_checked(len as usize)?;\n        self.left = ahead.left;"),
    ("sequences", "write_bool adds a byte of padding", WRITER, "        self.write_u8(if value { 1 } else { 0 });",
     "        self.write_u8(if value { 1 } else { 0 });\n        self.write_u8(0);"),
    ("sequences", "write_u64 forgets what was written before", WRITER,
     "u64 value self.old self.new }\n    {", "u64 value self.old self.new }\n    {\n        self.bytes.clear();"),
    ("sequences", "the contract of reading doesn't say what is left", SPECS,
     "→ (result ≡ Some value) × (new ≡ rest)", "→ (result ≡ Some value) × (rest ≡ rest)"),
    ("the spec itself", "the format gives both flags the same byte", SPECS, "[ cond flag 1 0 ]", "[ cond flag 1 1 ]"),
    ("the spec itself", "the format doesn't hold every u16", SPECS, "u16 = number 2",
     "u16 = record { Holds = λ n. n < 9; encode = little_endian 2 }"),
    ("round trip", "read_short_u64 stops after nine bytes", READER, "self.read_groups(9)", "self.read_groups(8)"),
    ("round trip", "write_short_u64 drops the last byte's bit", WRITER, "self.write_groups(value / 128, more - 1);",
     "self.write_groups(if more == 1 { 0 } else { value / 128 }, more - 1);"),
    ("sequences", "read_short_u64 doesn't step over the bytes it gives", READER,
     "        self.left = ahead.left;\n        Some((byte - 128) as u64", "        Some((byte - 128) as u64"),
    ("total", "read_groups lets a large number overflow", READER,
     "            if byte > 1 {\n                return None;\n            }\n            self.left", "            self.left"),
    ("canonical", "read_short_u64 accepts bytes that the number doesn't need", READER,
     "        if high == 0 {\n            return None;\n        }\n", ""),
    ("what the short format is for", "a short number always takes ten bytes", SPECS,
     "cond (ltb n 128) [ n ] ((128 + n % 128) ∷ groups more (n / 128))", "(128 + n % 128) ∷ groups more (n / 128)"),
    ("total", "read_bytes trusts the length", READER, "ahead.left.split_at_checked(len as usize)?",
     "ahead.left.split_at(len as usize)"),
    ("total", "read_bool indexes without a check", READER, "let byte = ahead.read_u8()?;",
     "let byte = ahead.left[0];\n        ahead.left = ahead.left.split_at(1).1;"),
    ("total", "read_u32 waits for more bytes", READER,
     "u32 self.old result self.new }\n    {", "u32 self.old result self.new }\n    {\n        while self.left.len() < 4 {}"),
    ("malformed", "read_bool takes any byte above 0 as true", READER,
     "        if byte > 1 {\n            return None;\n        }\n        self.left = ahead.left;\n        Some(byte == 1)",
     "        self.left = ahead.left;\n        Some(byte != 0)"),
    ("malformed", "read_bytes ignores the limit", READER, "        if len > limit {\n            return None;\n        }\n", ""),
    ("malformed", "finish accepts trailing bytes", READER, "if self.left.len() == 0 { Some(()) } else { None }", "Some(())"),
    ("malformed", "read_bytes has consumed the length when it fails", READER, "let len = ahead.read_u32()?;",
     "let len = self.read_u32()?;\n        ahead.left = self.left;"),
    ("canonical", "read_header accepts any magic number", READER,
     "        if ahead.read_u32()? != magic {\n            return None;\n        }\n", "        ahead.read_u32()?;\n"),
    ("canonical", "read_bytes clamps a length that is over the limit", READER,
     "        if len > limit {\n            return None;\n        }\n", "        let len = len.min(limit);\n"),
    ("no allocation", "read_bytes allocates what the length asks for", READER, "        self.left = rest;\n        Some(value)",
     "        let _room = Vec::<u8>::with_capacity(len as usize);\n        self.left = rest;\n        Some(value)"),
]

# The same behaviour in other words, which has to build. So a bug isn't caught just because the text changed.
HARMLESS = [
    ("read_bool compares with 0", READER, "Some(byte == 1)", "Some(byte != 0)"),
    ("read_bytes compares the other way round", READER, "if len > limit {", "if limit < len {"),
    ("read_short_u64 checks for a byte too many the other way round", READER, "if high == 0 {", "if high < 1 {"),
    ("write_u16 pushes each byte", WRITER,
     "u16 value self.old self.new }\n    {\n        self.bytes.extend_from_slice(&value.to_le_bytes());",
     "u16 value self.old self.new }\n    {\n        self.bytes.push((value % 256) as u8);\n"
     "        self.bytes.push((value / 256) as u8);"),
]


def build():
    done = subprocess.run(["tools/rbuild", "build", "//sim/codec"], cwd=ROOT, capture_output=True, text=True)
    return done.returncode, done.stdout + done.stderr


def planted(name, old, new):
    path = CODEC / name
    text = path.read_text()
    assert old in text, f"nothing to replace: {old}"
    try:
        path.write_text(text.replace(old, new, 1))
        return build()
    finally:
        path.write_text(text)


def main():
    if subprocess.run(["git", "status", "--porcelain", CODEC], cwd=ROOT, capture_output=True, text=True).stdout:
        sys.exit("commit sim/codec first")
    missed = 0
    for claim, bug, name, old, new in BUGS:
        if len(sys.argv) > 1 and sys.argv[1] not in bug:
            continue
        code, output = planted(name, old, new)
        print(f"{'caught' if code else 'MISSED'}  {claim}: {bug}")
        missed += code == 0
        for line in dict.fromkeys(re.findall(r"^error: .*|^ *--> .*/lemmas/.*|^    goal [^:]*", output, re.M)):
            print("        " + line.strip()[:200])
    for change, name, old, new in HARMLESS:
        if len(sys.argv) > 1 and sys.argv[1] not in change:
            continue
        code, _ = planted(name, old, new)
        print(f"{'REFUSED' if code else 'builds'}  harmless: {change}")
        missed += code != 0
    clean, _ = build()
    print("the clean crate", "FAILS" if clean else "builds")
    sys.exit(missed > 0 or clean != 0)


main()
