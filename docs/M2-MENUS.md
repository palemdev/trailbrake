# M2: menus and settings

Status: approved by the owner on 2026-12-23. All steps are done, and the owner accepted M2 on 2026-12-24.

## Overview

The game opens on a start screen with the car standing on the track behind it. From there one drives, changes settings or quits, with a gamepad, the keyboard or the mouse. Start or Escape opens the pause, from which one goes on, starts again, changes settings, or returns to the start screen. What the player sets is saved.

1. **A page is plain data,** as the display is: switches, sliders and buttons go in, rectangles come out. So pages are tested without a window, and a new one needs no drawing code.
2. **A page is open, or the car drives, never both.** The pause follows from that in each frame, instead of from single commands that could get lost.
3. **One session lasts from the start to the end of the program, as now.** The start screen begins a new drive in it. So a reload, the sound and the camera need no rules for a session that ends.
4. **One table holds all settings, and one package saves files,** on a thread of its own, so that a crash can't leave half a file. Laps and car setups use it too.

Nothing in the simulation, the recording format or the car and track files changes.

## 1. Where things stand

Read in the code at 6a24a97, or measured on this machine.

| | Now |
|---|---|
| Start and pause | After loading, the session is paused under a list of controls. The car stood ready after 0.43 s (the owner's log of today). Pausing is a flag that `play.rs` sets on Start, Escape, P, lost focus, a minimised window or a lost gamepad. The car's thread may do one more tick after it. |
| Devices | `input::Devices` knows which device drives. It ignores A, B, D-pad down and the stick's vertical axis. Which key does what is fixed in two functions, and written down again as text in `hud/messages.rs`. |
| Mouse, fullscreen | The backend reports movement and clicks, but not where the pointer is. It can only switch fullscreen to the other state, and doesn't tell which one holds. |
| Typeface, data files | The typeface has ASCII only and is private to `hud`, as is the canvas. `tb_text::read` refuses a file for one unknown, missing or wrong field. There is no writer. |
| Folders | Recordings go to `trailbrake/recordings` in `$XDG_DATA_HOME`, or `%LOCALAPPDATA%\Trailbrake\recordings`. The test version and `tools/play` share them with the released game. |
| A safe save (write, sync, rename) | 3.0 ms in the median and up to 9.4 ms, on an SSD with btrfs. The owner's frames last 6.9 ms, so it can't happen on the main thread. |

## 2. In and out

**In:** start screen, pause, settings, controls, the screen after three faults, the question before quitting; places for the other plans' pages; all three devices with fitting hints; keys and buttons that can be reassigned; saved settings; the player's folder.

**Out:** a choice of car or track (there is one of each), typing text, other languages than English, accented letters, sounds and animations of the menu, window sizes and vertical sync, field of view, assigning axes (M3, with wheels), settings per car or player, syncing between PCs.

## 3. Design

### Screens

| Screen | Shows | Back (B, Escape) |
|---|---|---|
| Start | Drive, *Laps and saved drives, Car setup*, Settings, Quit | Asks whether to quit |
| Pause | Continue, Start again, Back on the track, *Ghost, Watch this drive, Car setup*, Settings, Start screen, Quit | Continues |
| Settings | Tabs: Driving, Display, Sound, Controls | To the screen before |
| Stopped, after three faults | What happened; Start again, Start screen, Quit | Does nothing |
| Quit? | Stay (selected), Quit. For Quit in the pause, and Back on the start screen. | Stays |

Entries in italics belong to the other plans, and show once those exist. Start and pause also show the main controls of the device in use, so that a new player can drive off without looking them up. F10 on any page, the window's close button and a signal quit without asking. F5 and F11 work everywhere. A page that asks something or opens by itself takes no choice in its first 0.3 s, so that nobody answers what they haven't read.

### States of the program

| State | Session | Sound, rumble | Pointer | Leaves when |
|---|---|---|---|---|
| Loading | none | off | hidden | Loaded: the start screen. Closed: Ending. |
| Driving | runs | on | captured if the mouse steers, else hidden | Start, Escape, P, lost focus, minimised, lost gamepad: the pause. Third fault: Stopped. |
| Menu, a stack of pages | paused | fade out as now | shown once the mouse moves, hidden once another device is used | "Drive" or "Continue", or Back on the pause: Driving |
| Menu, with a page that shows a drive of its own | paused | sound follows it | as in the menu | That page closes: the menu below it |
| Ending | stopped | off | free | Settings are saved and the recording is complete |

- **Events are handled one by one,** each by what is open at its time. Releases, axes, focus and gamepads always reach `Devices` too. At the end of the frame the session gets the input and the pause in one step.
- **The stopped screen takes the place of all pages,** once for each epoch that the session reports as faulted. So a last tick that fails while a pause opens is shown, and "Start again" isn't answered by the same fault a second time.
- **A drive** goes from the start screen to the next return there. `Session::begin` puts the car at the start with new laps, ends the recording and begins the next. A car that F5 has under way arrives in whichever drive is on then. "Start again" is a reset within the drive, as R.
- **Recordings:** a file still begins with its first second of driving, so a drive that nobody drove leaves none. If its name is taken, the next free second counts, and only then does the oldest of the 100 go. After a failed one, the next drive tries again.
- **Scripts** open no pages, and their commands go to the session as now. `--go` skips the start screen.

### What is held while a page opens or closes

| | Held since before the page | Pressed on the page |
|---|---|---|
| A key or button that the menu acted on, such as an arrow or a click | Doesn't count in the menu; drives on afterwards | Doesn't drive until it is pressed anew |
| One that the menu has no use for, such as W | Drives on afterwards | Drives once the page closes, as now |
| Triggers and stick | Drive as they stand. In the menu, the stick counts only after it was below 40% once. | The same |
| Shifts, reset, camera, aids | | Nothing, also not later |

If the focus or the gamepad in use is lost on a page, repeats, a dragged slider and a waiting assignment stop, and the page stays. Without the gamepad, the hints change to the keyboard. F5 works as now, and the car stays paused.

### Navigation

| | Gamepad | Keyboard | Mouse |
|---|---|---|---|
| Select | D-pad or left stick | Arrows | Point; the wheel scrolls |
| Choose, switch | A | Enter | Click |
| Change a value | Left, right | Left, right | Click or drag the bar |
| Back | B | Escape | "Back" at the bottom |
| Tabs | Shoulders | Page up, page down | Click |
| Second action, such as "default" | X | Delete | Right click. A hint for it can't be clicked, since the pointer passes other items on the way there |
| Continue, or drive from the start screen | Start | P, or what else pauses | |

- Held directions repeat after 0.4 s, ten times a second. The stick counts from 60% of its way and lets go below 40%.
- **Hints** at the bottom name the device that was used last, apart from which one drives. The mouse has to move 8 pixels from where it first shows up.
- **Names:** A, B, X, Y on an Xbox pad; Cross, Circle, Square, Triangle, in words, on a PlayStation pad. Letters have the name on the player's own layout, since on a French keyboard W is Z. The row of digits goes by its digits, and a key whose sign the typeface lacks by its name on a US keyboard. The two messages that name keys while driving use the same names.

### Packages, and how others add a page

| Package | Holds | May use |
|---|---|---|
| `game/canvas` | Typeface, its image, `Canvas`, wrapped text, moved out of `hud` | `types`, `math` |
| `game/menu` | The parts of a page, focus, repeat, pointer, drawing | the same, `canvas` |
| `game/settings` | Values, table, file, the settings pages | `types`, `math`, `text`, `input`, `menu`, `store` |
| `game/store` | Files in the player's folder | nothing of ours |

A `Page` has a title, tabs, items, whether it is a panel or a bar at the bottom, and how dark the picture behind it is. An item has an id, a label, a line of help, perhaps a second action, and is a button, switch, choice, slider (least, most, step, unit; it tells changes and the letting go), row of a table with columns, assigned key, heading or text. One that can't be used now says why. Lists scroll by whole rows. Focus goes by the id, so a page may change between frames.

```rust
pub enum Screen { Start, Pause(..), Settings, /* another plan adds one here */ }

fn pass(&mut self, game: &mut Game, frame_time: f64) -> Step;   // every frame: files that arrived, time limits
fn page(&self, game: &Game) -> Page;
fn answer(&mut self, answer: &Answer, game: &mut Game) -> Step; // Stay, Back, Open(Screen), Drive, Do(Command), StartScreen, Quit
fn shown(&mut self) -> Option<Shown>;                           // another drive: its reading, aids and car
```

- **Screens** are in `game/src/screens/`, one file each. Another plan writes such a file and adds its screen to the `enum` and its entry to a page. `menu`, `settings` and `store` stay as they are.
- **Answers** include Back, so that a screen can ask first, and the player's own driving controls that the page has no use for: watching a drive seeks with the steering and changes the camera with its button.
- **`Shown`:** the loop gives picture and sound the other car, which has a camera and a display of its own, and the session's car again once the page closes. `screens/sample.rs` is an example, which `--sample-page` puts on the start screen. Laps, notices, statistics and rumble go only by the session.

### Settings

| Page | Setting | Default |
|---|---|---|
| Driving | ABS, traction control, automatic shifting, also by their keys as now | on |
| Display | Fullscreen (also F11); km/h or mph; camera (the last one used); frame rate shown | on; km/h; behind; on |
| Sound | Overall, engine, tyres, 0 to 100% in steps of 5 | 100% |
| Controls | Rumble 0 to 100%; mouse speed 25 to 400%; keys and buttons | 100% |

- **All take effect at once.** A slider for sound plays a fixed sample, with the engine at steady revs and tyres that slide, since a car at rest has no tyre sound. A change of the rumble gives a short pulse on the pad in the hand.
- **Each setting has a saved and a present value.** Options on the command line set only the present one. A change by the player sets both, of that setting alone.
- **Fullscreen** can be changed by the window system too. The switch then follows, without saving. F11 turns round what holds now, or what was just asked for. If a setting fails, such as a picture quality that the card can't do, the game puts the last good value back and says so.
- **Assigning**: each control has two keys and one button. Choose a place, then press the new key within 5 s; Escape, Start or a click stops. If the key has another job, the two swap, and into an empty place it moves. A control never loses its last key: that is refused with a line that says so. Fixed are Escape, Start, F5, F10, F11, the stick and the triggers. The menu's keys keep their meaning on pages, whatever they do while driving. "Defaults" sets all back.

### The file

`settings.txt` in the player's folder, in the format of our data files, such as `rumble = 100` under `[controls]`.

| Found | Then |
|---|---|
| No file, or a field is missing, as in an older one | Defaults, without a word |
| Fields that this version doesn't know | They are written back as they were, so going back to an older version loses nothing. Only a control whose key got another job here loses it, or two jobs would cost the player all keys in the newer version. A field never changes its meaning: a new meaning gets a new name. |
| A wrong line, or one out of range | Its default, and the start screen names the line. The file stays until the player changes something. Then the game looks at it again: if somebody has corrected it, that counts for all that the player hasn't changed. Otherwise a copy goes to `settings.txt.damaged`, and only then the new one takes its place, so that a full disk or a crash costs nothing that was right. |
| A control that the file says nothing about, such as a new one, whose own key has another job by now | It gets a free key, and nothing else changes |
| Keys that clash, a control without one; a file that isn't text, or is over 64 KiB and is then renamed | All keys get their defaults, and in the last two cases everything does. The rest is as for a wrong line. |
| It can't be read in three tries or within 1 s, or is too large and can't be renamed | Defaults or what was read, a message, and nothing is saved in this run |
| Saving fails, or there is no folder | Settings hold until the game ends. One message, and another try with the next change and at the end. |

It is saved one second after the last change, and at the end. The table counts its changes, and a save that ends confirms only those it was given, so a change during a save is saved after it. The end waits for up to 2 s, and the log says if something wasn't saved.

### The player's folder

It stays where it is, and `--data DIR` sets another. The starters for Windows and Linux pass it beside `--recordings`, which counts for recordings if both are given. The test version and `tools/play` get `trailbrake-test-data`, so that they can't harm the released game's files. A script reads and saves nothing without `--data`. Nothing is created before the first save. From then on, each start makes the folder `tracks` for the player's own ones, if it isn't there.

```rust
pub struct Kind { pub ending: &'static str, pub most_bytes: usize } // a constant of the package that owns it

store.write(&LAP, "laps/falkenbruch/roadster/83456-20261223", bytes) -> Ticket // also read, read_start, list, rename, delete
ticket.take() -> Option<Result<Answer, Problem>> // each frame; Missing, TooLarge, BadName, Busy or Other(text)
```

- **One thread does everything in order,** so a read sees the write before it. At most 64 requests wait, and one more is Busy at once. A dropped ticket's answer is thrown away. `list` gives names, sizes and times.
- **Write, sync, rename,** with the file closed before the rename. The new file's name has the process id until then, so two games at once can't mix their files: the last one saved counts. On Windows a virus scanner may hold a file, so a rename is tried three times, 25 ms apart. What a crash leaves over is removed at a later start, once it is a minute old, since another game may be writing it. That happens after the first answer, and stops after 10,000 files, since `--data` may name any folder.
- **Names** have up to four parts of letters, digits and hyphens, each at most 64 long, in small letters on the disk so that case makes no difference, and none that Windows reserves. The package that owns a kind checks the contents. Recordings go on through their own writer, since they grow while one drives, and no page lists them.

## 4. Steps

| | Package | Delivers | Check |
|---|---|---|---|
| 1 | `session`, `canvas`, `menu`, `input`, `game/src` | A thin slice, proved: `play.rs` split into the loop, the drive and the screens; start, pause and stopped with buttons only, by pad and keys; `Session::begin`; one slider and one shown drive as stand-ins. **It fixes the types that the other plans use.** | Rectangles of the display as before. `game/check.sh`: two drives in a second leave two recordings that play back; a fault as a pause opens; F5 around the start screen; each row of the table of held keys |
| 2a | `types`, `backend`, `text` | The shared changes of section 5 | `simlab hashes` equal `main`'s. What the writer writes reads back the same, and mutated files never panic. The backend's tests and `layout`. |
| 2b | `store` | The package. First comes a proof of write, sync, rename and list. | In a temporary folder: order, a folder that can't be written, a full queue, forbidden names, leftovers, two writers, a file too large. 200 kills during saves leave whole files. No test here shows a missing sync, so the review reads for it. |
| 2c | `input` | Controls as a value, names for hints, mouse speed | Today's tests with the default controls; the tables of section 3 as scripted events |
| 3 | `menu` | All parts, mouse, scrolling, hints, and a `lab` that draws pictures | Pages as data: in all sizes that `hud` tests, nothing overlaps or leaves the window, each item can be reached by each device and is hit where it is drawn. **The owner sees the pictures.** |
| 4 | `settings` | Table, file, pages | Every row of the file's table, a change during a save, an older version in between |
| 5 | `game/src`, starters | Settings in the game, `--data`, and a log that can't be written no longer stops the Linux starter | `game/check.sh`: each page by pad, keys and mouse, focus and pad lost on each, settings that survive a restart, a folder that can't be written |
| 6 | `settings`, `input` | Assigning keys and buttons | Swaps, empty places, refusals, time limits, lost pads and focus as data; one round in `check.sh` |
| 7 | all | A review by an agent that hasn't worked on it, which plants bugs; PLAN.md's table of states, README, ITCH, NEWS; `tools/install-test` | Every planted bug is noticed. `ci.sh`, `game/check.sh`, `tools/windows/check --window`. A list of 100 rows costs the main thread at most 0.3 ms in 99 of 100 frames. |

Step 1 comes first and waits for nobody. 2a, 2b and 2c run in parallel. 3 needs 2a, 4 needs 2 and 3, and 6 can run beside 5. The other plans can write pages after 1 and store files after 2b.

### What the review found

Ten faults and 16 of 30 planted bugs that no test noticed, on 2026-12-24. All ten are fixed, and 15 of the 16 are noticed now. No test can notice a missing sync without a power cut. What stays as it is:

- F5 and F11 do nothing while the game loads, which takes half a second.
- A `settings.txt` that is a symbolic link becomes a plain file with the first save, since a rename replaces the link.
- Each movement of the mouse costs up to 8 us on today's pages, but 63 us on a list of 100 rows. With a mouse of 1000 Hz that is 1 ms in a frame of 60 Hz. Whoever makes the first long list, such as the laps, should let only the last movement in a frame count.

## 5. Shared changes

| Where | What |
|---|---|
| `types` | `MouseMove` and `MouseButton` tell the pointer's place, `PadAdded` the kind of pad, and `Fullscreen(bool)` is new |
| `text` | `read_leniently` gives a value, the complaints and the unknown lines; fields with a default and a range; a `Writer`. Car and track files are read as strictly as now. |
| `backend` | The same events, in free fields of `TbEvent`. `tb_mouse_capture` becomes `tb_mouse_mode` (shown, hidden, captured), `tb_window_toggle_fullscreen` becomes `tb_window_set_fullscreen`, and `tb_key_name` is new. The verdict assumes 21 functions instead of 20, or 22 with that of the looks. |
| `session` | `begin`; a session that starts paused; input and pause in one call. Its tape can hear of a second `Jump::Start`. |
| `hud` | Loses the pause's list and the darkening, and gets the unit of speed, a switch for the frame rate and the names of keys |
| Tests and starters | `check_packages.py`, `tools/windows/build`, `launcher.c`, `start-linux`, `install-test`, `tools/play`. In `check.sh`, the runs `mouse` and `full` start the car with Escape and need another key. `hands.c` gets clicks and a gamepad that goes. |
| `sim::State`, recording format, car and track files | Nothing |

The other plans, as their drafts stood during this review:

- **Time trial:** every drive is one, so there is no mode to pass on. It adds its lists, the entries for the ghost and for watching, and two settings: the ghost's switch and the picked lap, a text without a row on a page. A session is always there, also when watching from the start screen.
- **Setup:** its page and its `Kind`. A changed car goes to the session as F5's does, with its text, or the recording would end. Names can't be typed, so setups need numbers.
- **Looks:** quality and resolution scale, a line each in the table. Its images keep the menu's colours. **Tyres and kerbs:** nothing.

## 6. How the owner accepts it

With "Trailbrake Test", once with only the gamepad and once with only keyboard and mouse: drive, pause, change the volume and the aids, go on, return to the start screen, drive again, quit. Start it again, and everything is as they left it. Then pull out the gamepad while driving, switch to another window and back, and change devices in a menu while watching the hints. Last, give the throttle another key and drive with it.

## 7. Risks

- **Other plans wait for the page types, and also change `play.rs`.** Step 1 is small and first, and splits `play.rs` before they need it.
- **Rattle proves less of the store by itself than expected.** Step 2b begins with that proof. All calls exist without conditions in its library, but only a trial without proofs has run.
- **The pointer's place is wrong on scaled monitors.** The backend converts it as it does movement. Tests at two scales, and a look on Office One.

## 8. Decisions

1. **Keys and buttons can be reassigned in M2:** all keys and the gamepad's buttons, while the stick and triggers wait for the wheels in M3. Decided by the owner on 2026-12-23.
