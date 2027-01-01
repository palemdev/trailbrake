Trailbrake, VERSION
A sim racing game, now in beta. Thank you for trying it.

START
  Unpack the whole zip into a folder, then start Trailbrake.exe there.
  Windows may show "Windows protected your PC", because the game isn't signed
  yet. Choose "More info" and then "Run anyway". The itch app may spare you that.

YOU NEED
  Windows 10 or 11 (64-bit), and a graphics card with Vulkan 1.3. If the game
  says that it can't start, install the newest driver for your graphics card.
  An Xbox controller is best. Keyboard and mouse work too.

CONTROLS
  The start screen shows the main ones until you have driven once, and the pause
  after that. "Settings" lists them all and lets you change them. Start or Escape
  opens the pause while you drive.

VR HEADSETS (BETA)
  Start the headset's software first, such as SteamVR, then switch the headset on in
  "Settings", "Display", and start the game again. There is a page for the seat
  and the display. Use a gamepad, a wheel or the keyboard: the mouse and the
  headset's controllers don't work in the menus yet. It was tested on
  Windows and Linux. Please tell us how it goes with your headset.

YOUR OWN AI AGENT
  An AI agent such as Claude can look at your laps and set you exercises. Switch
  on "AI agent" in "Settings", "Driving". Then add this program to the agent's
  app as an MCP server, with the whole path to where you unpacked the game:
    PATH\Trailbrake\program\TrailbrakeAgent.exe
  In Claude Code, that is
    claude mcp add --scope user trailbrake -- "PATH\Trailbrake\program\TrailbrakeAgent.exe"
  Then tell the agent what you want to get better at. It sees your laps, and
  sends what it reads to the company that runs it. The game itself doesn't.

IF IT IS SLOW
  Choose a lower quality or resolution in "Settings", "Display". The change
  shows at once, also in a pause.

IF SOMETHING IS WRONG
  Write to the person who gave you the game. Say what happened, and send:
    - the version, which is at the top of this file and in the window's title
    - log.txt, for a crash. If you have started the game again since, send
      log-before.txt
    - the newest file in the folder "recordings", for anything about driving.
      It holds the whole drive, so that we can see just what you saw.
  Both are in this folder. Paste it into the address bar of the Explorer:
    %LOCALAPPDATA%\Trailbrake

  The game sends nothing about you by itself. At its start it asks
  trailbrake.gg which versions are out, to tell you of a new one. "Look for
  new versions" in Settings, Driving, turns that off. While the page
  "Multiplayer" is open, it asks there for the list of servers. A recording
  holds the car, the track's name, your inputs and how the car moved. The log
  names your Windows version, your graphics card and folders on your PC.

SETTINGS
  They are in settings.txt in the same folder. Without that file, the game
  starts with its defaults.

MORE TRACKS
  Somebody has drawn one and sent you its files? Put them into the folder
  "tracks" there, and start the game again. The start screen offers it after
  the game's own ones.
  Trailbrake is still in beta: a new version can change how tracks work, so
  one made for an older version may drive differently or need to be made
  again.

REMOVE IT
  Delete this folder, and the one above.
