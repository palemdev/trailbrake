# Pages and charts from the player's AI agent

Status: a plan of 2026-12-30, which the owner asked for that day. The owner took the decisions in section 8 the same day, and asked for step 1 as a prototype. That is built, and section 10 says how. Of step 2, only the page before an exercise is there. The rest of it and step 3 aren't begun. It goes on from [PRACTICE-AGENT.md](PRACTICE-AGENT.md), whose decisions hold here too.

## Overview

Today the agent can show the player 240 characters, and the game's review always has the same picture. With this plan the agent makes its own pages in the game, for this player and this mistake.

1. **The agent puts a page together from blocks:** text, large numbers, charts, bars, tables, a picture of the road from above, and a free drawing. It chooses which, in what order and what they show. The game draws them in its own look.
2. **Curves come from real drives.** The agent says "speed and brake of attempt 12 against the first drive, from 3,900 to 4,300 m", and its program takes the numbers from the recording. So the agent can't get a curve wrong.
3. **Pages show while the car stands:** on the review, in the pause and on the start screen. Only on a review and before an exercise does one open by itself, and never while one drives.
4. **Three steps,** each with a test version. After the first one, the agent shows charts of real laps.
5. **The rest stays as it is:** files in the player's folder, no open port, no code from outside, and never in a race or online.
6. **Marks on the road come later,** once the owner asks for them. Section 9 keeps the idea.

## 1. Where things stand

Read in the code at fb6abbef.

| | Now |
|---|---|
| What the agent can show | `say` with 240 characters, an exercise's title and note, a goal |
| The review | A table on the left. On the right, about half of a wide window, a picture of the piece with the time lost in each corner. The agent's words are one paragraph in it. |
| What the agent sees | Every kept lap, and the last 20 attempts of its own exercises, with speed, pedals, steering, gear, offset and 21 further channels |
| Attempts of the player's own exercises | Aren't written for the agent, so a page can show kept laps there, but no attempts |
| Drawing | `game/canvas` has rectangles, discs, text and short dashes in 32 directions, of which the map is made. There are no charts and no free lines. |
| Letters | ASCII and the German umlauts. Everything else becomes a question mark, also arrows and the degree sign. |
| Room in the program | `game/src` has 9,976 lines, and `tools/check_packages.py` allows 10,000. The branch `photo-tracks` brings that down to 9,613. |

## 2. How free the agent is

The owner's decision of 2026-12-28 is that the agent gets lots of freedom. Three ways were compared:

| Way | For | Against |
|---|---|---|
| A web page (HTML) that the game shows | The agent can do anything | The game would need a whole browser inside. It would run code from outside, and wouldn't work with the gamepad or look like the game. |
| A finished picture | Simple for the game | Most agents can't draw one with correct numbers. It is blurred at another window size, and nothing in it is known to be true. |
| **Blocks, and one of them is a free drawing** | Always readable at any window size and in VR, in the game's look, and with real curves | A new kind of block needs a new version of the game |

**The owner chose the third,** and no browser for now. The free drawing is there for whatever the other blocks don't have.

## 3. The blocks

| Block | What it shows | Where its numbers come from |
|---|---|---|
| `text` | A heading and a text of up to 600 characters in up to 12 lines | The agent |
| `numbers` | Up to four large values, each with a label and a small line, such as "28 m too early" | The agent |
| `chart` | Up to four curves over the place on the track, of any channel, or the gap in time. The corners are named below it, and places can be marked, such as "brake here". | Laps and attempts |
| `bars` | One bar for each thing, such as the time lost in each corner, or the lowest speed of each attempt | The agent, or the attempts |
| `table` | Up to six columns and twelve rows | The agent |
| `road` | A piece of the road from above with its true width, the lines of up to three drives, and marks and arrows on it | Track, laps and attempts; the marks are the agent's |
| `drawing` | Lines, arrows, circles, boxes and words, wherever the agent wants them | The agent |

- **A page has a title and up to 12 blocks.** The game lays them out itself, so nothing overlaps. What doesn't fit goes to a second sheet that one turns to. Nothing is cut without the agent hearing of it.
- **Colours have meanings, not values:** `you`, `other`, `good`, `bad`, `quiet`. So a page fits the game, and "you" looks the same everywhere.
- **A curve's name is the program's,** such as "Attempt 12, 9.84 s". Below what the agent typed itself stands "By your coach". So the player can tell a measurement from an opinion.
- **Signs that the letters lack** are replaced where that is easy, such as an arrow by `->`. Otherwise the agent gets the block back with the reason.
- **Units** are those of the player's settings, for curves. In its own texts the agent writes them itself, so `overview` has to tell it which they use, which it doesn't today.

**An example,** as the agent would ask for it:

```json
{"title": "Kanzel: brake later, leave faster",
 "blocks": [
  {"kind": "numbers", "items": [{"value": "28 m", "label": "too early on the brake"}, {"value": "0.31 s", "label": "lost by the exit"}]},
  {"kind": "chart", "title": "Speed", "channels": ["speed"], "drives": [{"attempt": 12}, {"attempt": 0}],
   "from": 3900, "to": 4300, "marks": [{"place": 4012, "text": "Brake here"}]},
  {"kind": "road", "from": 3980, "to": 4200, "drives": [{"attempt": 12}, {"attempt": 0}],
   "marks": [{"place": 4090, "offset": -3.5, "text": "Touch this kerb"}]},
  {"kind": "text", "text": "Stay off the brake until the second board. One hard push, then let go slowly as you turn in."}]}
```

## 4. When the player sees a page

| The player is | What happens |
|---|---|
| Looking at a review | The page takes the place of the picture on the right as soon as it is there. A button goes back and forth between "Where the time went" and "From your coach". |
| Driving, alone or in an exercise | A short notice says that there is a page. It waits for the next review, and is in the pause. |
| On the start screen or in the pause | An entry "From your coach" |
| About to begin an exercise that brings a page along | It opens once, while the car still waits, and "Continue" begins the first attempt. So the agent can explain first and let one drive then. |
| In a race, online, or in a race weekend outside practice | It is refused with a reason, as exercises are |

- **The last 20 pages stay,** and one can leaf through them until the game closes.
- **The agent hears** whether the player has opened its page, and how many sheets it has.
- **The switch "AI agent"** holds for pages too.
- **An agent takes a while to answer.** The review with the game's own picture is there at once, as today, and nobody has to wait for the page.

## 5. How it is built

| Part | What |
|---|---|
| `game/coach` | The form of a page, with all limits. A plan gets `[page]` and `[block 1]` and so on beside its exercises, so finding files, answering, "replaced" and tidying up stay as they are. |
| `agent` | The tool `show_page` and a field `page` in `set_exercise`. It takes the curves out of the laps and attempts, up to 300 values each, and writes them into the file. |
| `game/chart`, new | Curves, bars, the road from above and free drawings as plain data, on `game/canvas`. It knows no agent, files or track. |
| `game/pages` | Makes what `game/chart` draws out of a page, and has the page "From your coach" |
| `game/training` | Which page is due and which ones there were |
| `game/src` | One new page, and the button on the review, the pause and the start screen |

- **The game never looks for a lap itself.** All numbers are in the file already. So it has nothing to wait for, and a page still shows once the lap is gone.
- **It fits, by calculation.** Two dozen curves with 300 values take some 50 KB of the 128 KB that a file may have. They would take about 15,000 of the 65,536 rectangles that a picture may have.
- **Curves are made of the map's short dashes,** so the graphics code needs no change. Nobody has tried how a thin, steep curve looks that way, so step 1 begins with it (it looks clean, as section 10 says). The other way is a new kind of line in the backend, on every platform.
- **A file may come from a stranger.** It holds only words and numbers, never a path, a link or code. The reader refuses what is out of range and is tested with damaged files, as for exercises.
- **Room in `game/src`:** 24 lines are left. So either `photo-tracks` is in `main` first, or making the review's page moves out of `game/src/screens/review.rs` into a package below.
- **Others can use `game/chart` too:** the page that compares two laps, from [IDEAS.md](IDEAS.md), and the lessons that another thread is planning at the moment.

## 6. Steps

| Step | What | Shown by |
|---|---|---|
| 1. Pages | `game/chart` with curves, bars, numbers, tables and text. The form of a page, `show_page`, the review, the pause and the start screen. **Test version, with a real agent.** | Pictures of ten pages at five window sizes. Unit tests with damaged pages, and one that no block leaves its place. |
| 2. The road and free drawings | `road` and `drawing`, and a page before an exercise. **Test version.** | The same |
| 3. Pages that follow along | The agent makes a page once, with "the last attempt" in place of a number. While it waits for the next review, its program fills in the newest attempt by itself. So the chart is there about a second after the review, before the agent has written a word. **Test version.** | A script that drives two attempts and reads both pages |

- **Each step is reviewed and merged by itself,** and is of use without the next one.
- **Step 1 is announced in the next release,** with the page before an exercise. The owner said so on 2026-12-30.
- **Checks:** the real program already sets an exercise in the part `agent` of `game/check.sh`. It sends a page as well there, so no part is added. The aim is less than 3 s more in total.
- **Before the owner tries step 1,** a real agent gets three recorded drives with a known mistake, and we look at the pages that it makes. That shows whether the tool's description is good enough.

**Perhaps later:** marks on the road (section 9), a small picture of the finished page for the agent, so that it sees what it made, and attempts of the player's own exercises on a page.

## 7. Risks

| Risk | Response |
|---|---|
| A good-looking page with wrong advice convinces more than a sentence does | Curves only from real drives, with names from the program, and "By your coach" below the rest |
| Agents fill pages with too much | The description asks for one thought a page, and the trial in step 1 shows whether they keep to it. A strict limit only if they don't. |
| The free drawing looks bad, since agents place things poorly without seeing them | It comes in step 2, after the blocks that lay themselves out. If the trial is bad, the picture for the agent comes earlier. |
| The tool's description gets long, and every agent pays for it in each talk | It is measured in step 1. The kinds of blocks could move to a tool that explains them only when asked. |

## 8. Decisions

By the owner on 2026-12-30:

1. **Blocks with a free drawing,** and no real browser for now.
2. **A page may open by itself** only on a review and before an exercise, while the car waits.
3. **Marks on the road come later.** They are no part of these steps.

## 9. Later: marks on the road

Not to be built before the owner asks. This is what was thought of so far, so that it isn't lost.

- **What:** a line across the road where to brake, lift, turn in or go on the throttle, a gate to drive through, and the line of a better lap as dashes on the asphalt.
- **When:** with an exercise, or alone for whole laps, until the agent or the player takes them away. At most 20, and only those of the next 200 m are seen.
- **Words,** three at most, stand as letters beside the road and not on the display. So they work in VR, and the eyes stay on the road.
- **They are guides,** as the racing line is: physics, best laps, ghosts and recordings don't know them. Their colours have to differ from the racing line's and from the slipstream's.
- **Where:** `game/view` would draw them, beside the dashes of the racing line, and `tools/looks` would get a picture.
- **The risk:** one looks at the marks in place of the road, or can't drive without them.

## 10. Step 1 as built

On the branch `coach-pages`, from 2026-12-30. It has the blocks `text`, `numbers`, `chart`, `bars` and `table`. `road` and `drawing` are for step 2.

| Where | What |
|---|---|
| `game/coach/src/all/page.rs` | The form of a page with every limit, and `shown`, which replaces signs that the letters lack or names the one that it can't |
| `game/coach/src/all/shelf.rs` | The last 20 pages, and which ones were opened |
| `game/chart` | Draws a `Board`. It knows no agent, files or track. |
| `game/pages/src/all/coach.rs` | Which page is open (`Reader`), the page "From your coach", and a page as a `Board` |
| `game/pages/src/all/review.rs` | The review's page, which was in `game/src` before |
| `agent/src/pages.rs` | The tool `show_page` |

- **A page is a plan of its own:** a file with `[page]` has no exercise and no message. So a page never replaces an exercise that waits, also if the game finds both at once.
- **Sheets are the same in every window.** They are laid out once, for the place beside the review in a window of 1920 x 1080. A smaller place gets smaller letters. So the agent hears at once how many sheets a page has.
- **Below a scale of 45% nothing is drawn.** The review then keeps its own picture, and the page counts as not opened.
- **A chart** has up to three channels below each other, each with the curves of up to four drives. Distances count from the left edge, since a player doesn't know the metres of a track. `from` and `to` are places on the track, as everywhere in the agent's tools.
- **The time lost** is counted from where the piece begins, or from where both drives have it, and always against the last one of `drives`. A lap goes on over the start line, from its end to its beginning.
- **Weather:** each attempt's file says it now, since a gap between a dry drive and a wet one says nothing. If nobody knows it of one of them, as with an attempt from an older version, the gap is refused.
- **Attempts without `exercise`** are those of the exercise that the player has driven last, also while the next one waits. The answer says which exercise it was, and which part of the track each curve covers if that isn't all of the chart. A `from` or `to` where no drive is gets refused, as most of the chart would be empty.
- **White is the player.** Attempt 0 is mostly the computer's, so it is blue unless the agent says something else.
- **The agent hears "the player sees it now"** only once the page was really drawn. A page that 20 newer ones push off the shelf unread counts as missed.
- **The unit** of speeds is the player's. `overview` tells the agent which one that is.
- **A page opens by itself only beside a review, or beside what to do in an exercise before it begins.** One that the player hasn't opened before stands beside the next review. On the page "From your coach" a newer one waits in the list, so that it doesn't take away what the player reads.
- **Curves of short dashes look clean,** also steep ones, at 1080p and at 4K. The graphics code is as before.
- **The tool's description** takes 4.4 KB, about 1,100 tokens, beside 12 KB for all others.
- **To look at it:** `tools/rbuild build //game/hud/lab //backend:shaders`, and then `tools/offscreen --beside bazel-bin/game/hud/lab/lab bazel-bin/backend/shaders content/cars/roadster.car FOLDER boards` draws the sample pages at five window sizes.
- **After the owner's test drive,** also on 2026-12-30, each attempt has a review, so a page can stand beside each one. [PRACTICE-AGENT.md](PRACTICE-AGENT.md) says more at its end.
