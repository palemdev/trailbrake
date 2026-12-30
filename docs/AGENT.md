# Your own AI agent as a driving coach

An AI agent such as Claude can look at your laps in Trailbrake, tell you where you lose time, and set you exercises there. You drive the same corner again and again from a moving start, it sees how that went, and sets the next one. It is part of the game for Windows and Linux. [PRACTICE-AGENT.md](PRACTICE-AGENT.md) has the plan behind it.

## Before you begin

- **What it sees goes to its maker.** The agent reads your kept laps, your setups and your attempts at its exercises, and sends them to the company that runs it. The game sends nothing by itself.
- **It can't do more than that.** Its only way into the game is a small program, `TrailbrakeAgent`, which reads those files and writes exercises, pages and short texts for you. It opens no connection, starts nothing, and can't change your settings or laps. Your agent may have other tools of its own, which have nothing to do with the game.
- **You need** an agent whose app takes MCP servers that run on your own computer, such as Claude Code, Claude Desktop or Codex.

## Set it up

1. In the game, switch on "AI agent" under "Settings", "Driving".
2. Add the program to your agent's app. It is `program/TrailbrakeAgent` in the game's folder on Linux, and `program\TrailbrakeAgent.exe` on Windows. The app needs its whole path.

| App | How |
|---|---|
| Claude Code | `claude mcp add --scope user trailbrake -- /PATH/Trailbrake/program/TrailbrakeAgent` |
| Codex | `codex mcp add trailbrake -- /PATH/Trailbrake/program/TrailbrakeAgent` |
| Claude Desktop, and most others | In its file for MCP servers: `{"mcpServers": {"trailbrake": {"command": "/PATH/Trailbrake/program/TrailbrakeAgent"}}}`. On Windows, write each `\` in the path twice. |

If your game keeps its files in another folder than usual, add `--data FOLDER`, as for the game.

## Use it

1. Drive a few laps, and leave the game running.
2. Tell the agent what you want, such as "Where do I lose the most time?" or "I keep running wide in Köhlerkehre. Give me something to practise."
3. The game says when an exercise has come. Begin it with the button in the pause or on the start screen. While an exercise runs, the next one begins by itself after your present attempt.
4. Drive. After each attempt, the game says in a line how it went. After five attempts, or once you reach a goal, the car waits and you get a review: where the time went, and what your agent has to say. The control that begins an exercise (X, or A on the gamepad) asks for one at any time.
5. The agent follows along by itself for as long as you drive. If it has stopped, write to it.

You can ask for more than one corner, too:

- **A goal,** such as "three clean attempts in a row under 9.8 s". The display shows how far you are. After that the exercise goes on, gets faster, or makes way for the next one.
- **A set** of several exercises.
- **A start that differs** from attempt to attempt, such as between 180 and 195 km/h.

**It can show you what it means.** Ask for it, such as "Show me where I brake too early", or let it decide. It makes a page in the game from large numbers, texts, tables, bars, and curves of your own drives: speed, pedals, steering, or the time that you lose to another drive.

- During a review, the page stands beside it as soon as it is there. A button goes back to the picture of where the time went.
- Otherwise a short notice tells you, and "From your coach" is in the pause and on the start screen. If you haven't opened the page by the next review, it stands beside that one.
- The curves are measured, and the game writes whose they are. The advice, the large numbers and the bars are your agent's, and may be wrong like any advice.
- The last 20 pages stay until you close the game.

During any exercise, the controls for the aids do something else: ABS (1, or left on the D-pad) is "Slower", traction control (2, or right) is "Faster", and automatic shifting (3, or up) is "Next exercise". The pause has them too.

An exercise is always for the track and the car that you have at the moment. The agent can't set one in a race or online, and in a race weekend only in its practice.

## For the test version on the owner's PC

`tools/install-test WORDS` installs the program too, on the files that all test versions share. After `tools/install-test Rain`, it is `claude mcp add --scope user trailbrake-test -- ~/.local/share/trailbrake-test-rain/TrailbrakeAgent`. That entry stops working when this test version is removed, and then needs the path of another one.
