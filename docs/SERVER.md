# Your own Trailbrake server

Up to twelve people drive together on a server. Anybody can run one: on the PC they play on, at home, or on a rented machine. It has no window, and needs no graphics card.

**It is in beta.** Nothing about it is secret or protected: whoever knows the address can join under any name, and names and inputs aren't encrypted on the way.

## Start it

1. Unpack the whole folder.
2. If you like, change `server.txt`. It says what each line means.
3. Start the server:
   - **Windows:** double-click `Start server.cmd`. If Windows shows "Windows protected your PC", choose "More info" and "Run anyway", since the program isn't signed yet. When the firewall asks, allow it.
   - **Linux:** run `./trailbrake-server`.
   - **macOS:** run `./trailbrake-server` in the Terminal. If macOS blocks it, run `xattr -dr com.apple.quarantine .` in this folder first.
4. In the game, choose "Multiplayer" and "Other servers", and type the address. On the same PC that is `localhost`.

Ctrl+C ends it. Everybody who plays there is then told that the connection is lost.

**All players need the same version as the server.** It is in the file `version`, and in the title of the game's window. After an update of the game, everybody updates, the server too.

## Let others in

The server uses **UDP port 47800**, or another one from `server.txt`. An address with another port is written like `my-server.example:47900`.

- **In the same network at home,** players type the address of your PC, such as `192.168.1.20`. Its firewall has to let the port in.
- **From outside,** your router also has to pass the UDP port on to your PC. Look for "port forwarding" in its settings. Players type your public address.
- **If that doesn't work,** your connection may share its IPv4 address with others, as many do with mobile internet and some with cable. Then no port can be passed on. Over IPv6 it may still work: open the port for your PC in the router, and give out its IPv6 address, written like `[2001:db8::20]:47800`. Your players need IPv6 too. Otherwise a small rented machine helps.
- **On a rented machine,** open the UDP port in its firewall, and in the provider's if there is one.

**To be found by everybody,** write `listed = yes` in `server.txt`. Then the server is in the list under "Multiplayer" and "Other servers" in the game, with its name, address, track, car, time of day and number of players, which anybody can read. Usually it is `no`, and then only those find it who know the address. It is there a moment after the start and for about a minute after the end. A server that nobody can reach from outside doesn't show up, and neither do more than 8 from one address, or one /48 with IPv6. Who keeps another list, say for a league, gives its address with `list = my-list.example`. That doesn't make a server private: `listed = yes` means that any list may have it.

To see whether it can be reached, run this from another network:

    trailbrake-server --probe ADDRESS

## What it needs

- A 64-bit processor. `trailbrake-server --check` says whether yours drives right and is quick enough: a full server may take half of one core.
- Under 100 MB of memory.
- Up to 50 kB/s up for each player if twelve race close together, so 5 Mbit/s in all, and 1 Mbit/s down. Connections at home are often slower up than down.
- About 34 kB/s up more for each broadcaster, see below.
- Players notice a long way more than anything else. Up to 100 ms there and back is good.

## How a race comes about

Everybody drives freely at first. The race begins after `practice_minutes`, or as soon as all have pressed "I'm ready to race", with at least two players unless the computer fills the grid. After the countdown they start from the grid. Who comes later watches until the race is over. With `practice_minutes = 0` there are no races, and practice never ends.

**Qualifying before the race:** write `qualifying_minutes = 5` in `server.txt`, or as many as you like. Usually it is 0, so there is none, and the best laps of practice set the grid.

- After practice everybody goes to the start, and the times begin again. The best valid lap of qualifying decides where one starts, and who has none stands behind those with one.
- All drive as many laps as they like. Nobody can hit another car or get a tow, and the setup can't be changed.
- Laps that have begun when the time is up still count. The server waits for them for up to three minutes, but not for those who have pressed "I'm ready to race". If all press "I'm ready to race", it ends at once.
- Who loses the connection and comes back before the race keeps their best lap. If there are too few for a race without them, qualifying or the countdown waits for up to a minute, and then practice begins again.
- The computer's drivers have no part in it and start behind the players.
- **An older server stops at this line.** Take it out before you go back to one.

**With too few players, the computer can fill the grid.** Write `opponents = yes` in `server.txt`, and its drivers take the places that nobody has, up to `most_players`. Then one player is enough for a race. `strength`, from 0 to 100, says how quick they are, as in a race alone. They start behind the players, have no part in practice, and leave the road as soon as the results are shown. The race waits only for people. Who joins while it is on still gets in, and one of the computer's drivers gives up its place.

**Everybody drives the same car,** the computer's drivers too: the roadster, or the car that `car` in `server.txt` names, `gt3` or `touring`. Nobody has to know before: the game changes to the server's car when it joins.

**And on the same track,** which `track` in `server.txt` names: `falkenbruch.track`, `rabenkamm.track` or `moewenkai.track`. The game changes to that by itself too, if it offers it. For a track of your own, its files go into the server's `content/tracks`, and everybody needs the same ones in the folder `tracks` among their own data.

**And at the same time of day:** `hour` in `server.txt`, from 0 to 24, such as `18.5` for half past six in the evening. It is 15 without that line, and stays the same.

**Races have rules,** as a race alone does. `rules = warnings` in `server.txt` is the usual setting, also if the line is missing. `rules = penalties` is stricter, and `rules = off` leaves them out. The table shows it to everybody.

- Players see blue and yellow flags, "Wrong way", and a message if they gained time off the road. The server decides that, so everybody gets the same.
- Nobody can hit a car that drives the wrong way, stands in the way, or whose connection stalls. Others see it half transparent.
- **Contact, spins, hitting a wall and leaving the road give incident points.** Players see their own in the panel, and whom a contact was with. Both cars of a contact get them, since a program can't tell whose fault it was. The table has everybody's points after the race.
- **With `warnings`, nobody gets a penalty.** The points are only counted, and the times and the order stay as they were driven.
- **With `penalties`, too many points bring the black flag:** 10, and 3 more for each lap, so 25 in a race of 5 laps. Then nobody can hit this car any more, and after 10 s it is off the road. Its driver watches until the next practice, also if they leave and come back. Time gained off the road costs about twice as much, added at the finish.
- **A `server.txt` with `rules = penalties` doesn't work with an older server,** which stops at that line. Even older ones stop at any line `rules`. Take it out before you go back to one.

Who loses the connection keeps their place for a while, and gets it back when the game reaches the server again.

## Show the race to others

Somebody can broadcast the race, for a stream or for friends. They join under "Multiplayer", "Other servers" and "Broadcast a race", with the same version of the game, and see all cars from any camera, with graphics for viewers. They never have a car and take no player's place, and OBS or another program films their window.

- **`most_casters`** in `server.txt` says how many may do so at once: 0 to 4, and usually 2. Everybody's table shows how many there are.
- **Set a `caster_code` for a league.** Without one, anybody who knows the address can take these places. It has 8 to 32 letters, digits and signs, but no `#`. Don't take an ordinary word, since programs try those first. Give it only to those who broadcast.
- **The code isn't encrypted on the way,** like everything else here. It keeps strangers out, but not somebody who listens in on the line. So don't use a password that you use elsewhere.
- After five wrong codes from one network, the server listens to no further ones from there for ten seconds. Until then, nobody else from there can join as a broadcaster either. Whoever is there already stays.
- Broadcasters see what every player's game gets anyway, and nothing more. While nobody drives, the server rests, even if they are there.

## Options

    --port NUMBER      another UDP port than server.txt says
    --settings FILE    another file than server.txt beside the program
    --content FOLDER   another folder than content beside the program
    --check            reads everything, tests this computer, and ends
    --probe ADDRESS    asks a running server for its version and its number of players, and ends
    --keep-list FILE   keeps a list of servers in place of being one: others announce themselves at UDP port 47799, and the
                       list goes into this file. `--help` has more

## The log

It goes to the screen: who joined and left, laps, results, and once a minute how busy the server was. **It holds the names and the internet addresses of your players.** Keep it only as long as you need it.

With rules, there is also a line for each longer stretch that a player drove off the road in a race. It says how far into the race that was, on which lap and from where to where in metres from the line, how long it took, what time it was compared with, and whether the player was told. So you can look afterwards at what the judge said. Another line says when a player's inputs stayed out or came too late for a quarter of a second, and how often that was so in this race.

With rules, there is also a line whenever a player gets points, or more for a contact that got worse, but at most 40 in a minute for all of them: how many, for what, with whom and how hard, where, and how many they have now. So does each black flag, and the results have the points and seconds of all.

If the server says at the start that the judge has no reference lap, the file with the practised line is missing for this car on this track. Then it compares a player only once they have driven that piece of the track cleanly themselves in this race, from 1,000 m after the start on, and says nothing before.

If many inputs came "too late", the server or a connection is overloaded. A few are normal.

## On Linux, all the time

`trailbrake-server.service` is a unit for systemd, for a server in `/opt/trailbrake-server/current`. It runs without any rights, and starts again after a fault:

    sudo mkdir -p /opt/trailbrake-server
    sudo cp -r . /opt/trailbrake-server/current
    sudo cp trailbrake-server.service /etc/systemd/system/
    sudo systemctl daemon-reload
    sudo systemctl enable --now trailbrake-server
    journalctl -u trailbrake-server -f

## If something is wrong

| You see | That helps |
|---|---|
| "The server doesn't answer" in the game | Is the server running? Do the address and the port match? Is the port open, for UDP and not for TCP? |
| "The server has another version of the game" | Everybody needs the same download, the server too. |
| "Everybody drives the ... on the track ... there, and your game has no ..." | The server has a car or a track that this version of the game doesn't offer. Take another one in `server.txt`. |
| "The server has another car or track than your game" | Somebody has changed a file in `content`. The same download on both sides helps. |
| "The server wants another code from whoever broadcasts" | The code has to be written just like `caster_code` in `server.txt`, small and capital letters too. The server reads that file only when it starts. |
| The port is in use | Another server runs already. End it, or choose another port. |
| "this computer drives in another way than the game" | Please report that, with the name of your processor. Nobody can play on such a server. |
