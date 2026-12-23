# S3: what the codec's proof cost

> **A record of M0.** The code is now in `sim/codec`, with one more format, and `codec_user` and `codec_lines.py` are gone: `sim/replay` is the real user.

Done on 2026-12-23 by one agent. **It passes: every claim is proved, at 0.43 proof lines for each code line,** where the limit is 10. No contract was weakened, no public function has a `requires`, and there is no axiom, `unproved` or `proved = False`.

It took 10 and a half minutes of agent time up to the last planted bug, and 12 with this page and `ci.sh`. Don't budget other proofs from that. A codec suits Rattle's `grind` tactic unusually well: there are no loops, the arithmetic is on numbers of fixed size, and Rattle's library already had the contracts for `from_le_bytes` and the lemmas on float bits.

## The claims

All are in [specs/Lib.antt](../../sim/codec/specs/Lib.antt) and in the contracts of [reader.rt](../../sim/codec/src/reader.rt) and [writer.rt](../../sim/codec/src/writer.rt).

- **Format.** Numbers are little endian and signed ones are in two's complement. A flag is the byte 0 or 1. A float is its own bits. A byte string is its length in four bytes and then its bytes. A header is a `u32` magic number and a `u16` version.
- **Writing** appends exactly the value's bytes and changes nothing before them. A byte string over the caller's limit gives `None` and writes nothing. That is the only thing that is refused.
- **Round trip.** If the input starts with the bytes of a value, reading gives that value and leaves exactly what followed. A NaN keeps its sign and payload.
- **Sequences.** For any list of fields of any types, reading them in order gives each value and leaves the bytes that followed the last. It is proved twice: from the contracts alone (`SequencesRoundTrip`), and of real code that loops over any mix of fields (`round_trips` in [tests.rt](../../sim/codec/src/tests.rt)).
- **Total.** Every function ends and never panics, on any bytes.
- **Malformed input gives `None`, and only that does.** Input is malformed for a field if it doesn't start with the bytes of any value that the field can hold. That covers a short buffer, a flag above 1, a length over the limit or past the end of the input, and another magic number. [Malformed.antt](../../sim/codec/lemmas/Malformed.antt) proves each case from the contract. The reader then hasn't moved. `finish` gives `None` if any bytes are left.
- **Canonical.** What the reader accepts is what the writer would have produced.
- **No allocation.** The reader maps no memory and can't run out of it ([Allows.antt](../../sim/codec/specs/Allows.antt)). `read_bytes` lends a part of the input.

What isn't claimed:

- Writing can abort if memory runs out, as any `Vec` can.
- Nothing is said about speed.
- `finish` only helps if the caller calls it.
- A list's count is an ordinary `u32`, so the caller has to check it before allocating. `codec_user` shows how.
- A library's proof is weaker than a program's verdict (plan, section 2). The test programs of both crates build with a verdict.

## Gaps that were closed

I asked what a lazy or hostile implementation could still do.

| It could | What stops it |
|---|---|
| Always give `None` | The round trip says that written input is accepted |
| Have a format that holds hardly any value, which makes the round trip empty | `Writes` says that the format holds every value that is written |
| Have a format that gives two values the same bytes | The round trip can't be proved then |
| Give the right value and leave the wrong bytes | `Reads` says what is left, and `SequencesRoundTrip` needs it |
| Change what was written before | `Writes` says that the output is the old bytes and then the new ones |
| Refuse to write | `write_bytes` may only refuse a value over the limit, and the others can't refuse |
| Allocate what a length asks for, and still give the right answer | `Allows.antt` |
| Move on after a failure | `Reads` says that nothing was read |

## Cost

`spikes/s3/codec_lines.py` counts lines that aren't blank or a comment. A contract line is a clause, a `#[total]` mark or a model.

| | Lines |
|---|---|
| Code, in `src/` | 173 |
| Contracts, in `src/` | 67 |
| Spec, in `specs/` | 108 |
| Proof: 18 in `proofs/` and 56 in `lemmas/` | 74 |
| Tests: code | 297 |
| Tests: contracts, spec and proof | 54 |

Proof, contracts and spec together are 1.44 lines for each code line. The two scripts, `codec_lines.py` and `codec_bugs.py`, aren't counted.

| Stage | Ended at | Time |
|---|---|---|
| Reading the docs, skills and examples, and writing the first code and spec | 10:14:53 | 3 min 8 s |
| Proving the reader and the writer | 10:15:30 | 37 s |
| Sequences, malformed cases and tests of the codec | 10:18:16 | 2 min 46 s |
| `codec_user` | 10:19:03 | 47 s |
| Planted bugs, with 48 builds | 10:22:14 | 3 min 11 s |
| This page and `ci.sh` | 10:23:46 | 1 min 32 s |

There were 12 runs of `.dev`, of 1 to 3 s each, 48 builds for the planted bugs (which ran twice, since two of them first failed for another reason than the claim, and were replaced), and 8 other builds and tests. The proofs of the reader and the writer took 4 runs of `.dev`: one with a mistake in the spec, one that left 9 goals in 7 functions, one that left 1, and one that passed. The largest build took 2.6 GB.

## Planted bugs

`sim/codec/codec_bugs.py` plants each one, builds the crate and prints what fails. All 22 are caught. It also makes three harmless changes, which build, so the proofs don't just refuse any edit. Goals are in `Reader` or `Writer`, in the function that the bug names.

| Claim | Bug | What fails |
|---|---|---|
| Round trip | `read_u16` takes the high byte first | `returns` |
| | `write_u16` puts the high byte first | `returns` |
| | `read_f64` gives every NaN the same bits | `returns` |
| | `read_i32` drops the sign bit | `returns` |
| | `read_u8` always gives `None` | `returns` |
| | `write_bytes` refuses a value of exactly the limit | `returns-then-len-limit-clause-refused` |
| Sequences | `read_bytes` doesn't step over the bytes it gives | `returns` |
| | `write_bool` adds a byte of padding | `returns` |
| | `write_u64` forgets what was written before | `returns` |
| | The contract of reading doesn't say what is left | `sequences_round_trip`, in `lemmas/Sequences.antt` |
| The spec itself | Both flags have the same byte | `read_bool`'s and `write_bool`'s `returns` |
| | The format doesn't hold every `u16` | `returns` of `read_u16` and `write_u16`, and `read_header`'s `returns-in_err-version` |
| Total | `read_bytes` trusts the length | `split_at-value-requires` |
| | `read_bool` indexes without a check | `in_bounds-ahead-left` |
| | `read_u32` waits for more bytes in a loop | `loop-self-smaller`, and the loop's other goals, since it has no invariant or measure |
| Malformed | `read_bool` takes any byte above 0 as true | `returns` |
| | `read_bytes` ignores the limit | `returns` |
| | `finish` accepts trailing bytes | `returns` |
| | `read_bytes` has consumed the length when it fails | `returns-then-len-limit`, `returns-in_err-value` |
| Canonical | `read_header` accepts any magic number | `returns` |
| | `read_bytes` clamps a length that is over the limit | `returns` |
| No allocation | `read_bytes` allocates what the length asks for | `with_capacity-_room-effects` |

## Tests

- **`codec`:** 5,000 random sequences come back. On 20,000 random buffers with 8 reads each, the codec agrees with a second decoder that shares no code with it, on the value, the bytes used and what is refused. Known bytes, NaN payloads and hostile lengths are tested by hand.
- **`codec_user`:** a car with ten fields, one of them a list, in ordinary `.rs` code with no contract and no `proofs/`. It comes back. Each shorter or longer file is refused. Changing any one byte gives `None` or another car, never the same one.

## What was hard

Little. These took a second try:

- **A spec record that holds a predicate is in `Type 1`.** `record Format (A : Type 0) : Type 0` is refused with a message about "the logic's level".
- **One goal needed a hint:** when `read_bool` has no byte to read, `grind` has to be told to try the byte of the flag.
- **A `match` of eleven arms that join was too much for `grind`.** With `return` in each arm, every arm is its own goal. Then only the byte string's was left in each of the two functions, and each took one line.
- **A crate with `#![total]` can't have ordinary tests in `.rs` files,** since they can't say `#[partial]`. So each function is marked `#[total]` instead.
- **A constant can't call `u32::from_le_bytes`** without `const_eval = True`, so `codec_user` writes its magic number as a literal.

## Lemmas worth reusing

| Lemma | Says | From |
|---|---|---|
| `append_assoc`, `take_left`, `drop_left`, `take-append-drop` | How a buffer splits and joins. With these in `default_tactic`, code over byte slices mostly proves itself. | `std.List`, `native.List` |
| `of_bits-to_bits`, `to_bits-of_bits`, `of_bits-fits`, `to_bits-lt` | A float and its bits undo each other, for NaNs too | `RattleSep.Proofs.Ieee.Bits` |
| `sequences_round_trip` | Fields that each come back do so in any sequence. It holds for any `Format`, so a new one needs only `Writes` and `Reads`. | `Rattle.codec.specs.Lemmas.Sequences` |
| `length-little_endian` | A number of `n` bytes has `n` bytes. It is private now. | `lemmas/Malformed.antt` |

## Advice for the next crate

1. **Write the contract as a relation between the state before, the result and the state after,** and use one for every function. All eleven `read_` functions share `Reads`.
2. **Specify one direction only.** The spec has just the encoder. The reader's contract speaks of the encoder's bytes, so there is no second decoder in the spec that could be wrong in the same way.
3. **Add library lemmas to `default_tactic` before you answer a goal by hand.** Eight lemmas closed 8 of the 9 goals that were open.
4. **Work on a copy and commit it at the end.** `let mut ahead = Reader { left: self.left }` makes "nothing changes on failure" follow at once.
5. **Limit effects with `specs/Allows.antt`.** One line proves that a module can't allocate.
6. **Put a proved function in the tests that uses the contracts as a caller would.** It shows whether they are strong enough, and it also runs.
7. **Plant bugs even if everything passes at once,** and above all then. Try a harmless change too.
