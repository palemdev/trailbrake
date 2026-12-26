# Your own Trailbrake server

Up to twelve people drive together on a server. Anybody can run one: on the PC they play on, at home, or on a rented machine. It has no window, and needs no graphics card.

**It is an early test version.** Nothing about it is secret or protected: whoever knows the address can join under any name, and names and inputs aren't encrypted on the way.

## Start it

1. Unpack the whole folder.
2. If you like, change `server.txt`. It says what each line means.
3. Start the server:
   - **Windows:** double-click `Start server.cmd`. If Windows shows "Windows protected your PC", choose "More info" and "Run anyway", since the program isn't signed yet. When the firewall asks, allow it.
   - **Linux:** run `./trailbrake-server`.
   - **macOS:** run `./trailbrake-server` in the Terminal. If macOS blocks it, run `xattr -dr com.apple.quarantine .` in this folder first.
4. In the game, choose "Multiplayer" and type the address. On the same PC that is `localhost`.

Ctrl+C ends it. Everybody who plays there is then told that the connection is lost.

**All players need the same version as the server.** It is in the file `version`, and in the title of the game's window. After an update of the game, everybody updates, the server too.

## Let others in

The server uses **UDP port 47800**, or another one from `server.txt`. An address with another port is written like `my-server.example:47900`.

- **In the same network at home,** players type the address of your PC, such as `192.168.1.20`. Its firewall has to let the port in.
- **From outside,** your router also has to pass the UDP port on to your PC. Look for "port forwarding" in its settings. Players type your public address.
- **If that doesn't work,** your connection may share its IPv4 address with others, as many do with mobile internet and some with cable. Then no port can be passed on. Over IPv6 it may still work: open the port for your PC in the router, and give out its IPv6 address, written like `[2001:db8::20]:47800`. Your players need IPv6 too. Otherwise a small rented machine helps.
- **On a rented machine,** open the UDP port in its firewall, and in the provider's if there is one.

To see whether it can be reached, run this from another network:

    trailbrake-server --probe ADDRESS

## What it needs

- A 64-bit processor. `trailbrake-server --check` says whether yours drives right and is quick enough: a full server may take half of one core.
- Under 100 MB of memory.
- Up to 50 kB/s up for each player if twelve race close together, so 5 Mbit/s in all, and 1 Mbit/s down. Connections at home are often slower up than down.
- Players notice a long way more than anything else. Up to 100 ms there and back is good.

## How a race comes about

Everybody drives freely at first. The race begins after `practice_minutes`, or as soon as all have pressed "I'm ready to race", with at least two players unless the computer fills the grid. After the countdown they start from the grid. Who comes later watches until the race is over. With `practice_minutes = 0` there are no races, and practice never ends.

**With too few players, the computer can fill the grid.** Write `opponents = yes` in `server.txt`, and its drivers take the places that nobody has, up to `most_players`. Then one player is enough for a race. `strength`, from 0 to 100, says how quick they are, as in a race alone. They start behind the players, have no part in practice, and leave the road as soon as the results are shown. The race waits only for people. Who joins while it is on still gets in, and one of the computer's drivers gives up its place.

Who loses the connection keeps their place for a while, and gets it back when the game reaches the server again.

## Options

    --port NUMBER      another UDP port than server.txt says
    --settings FILE    another file than server.txt beside the program
    --content FOLDER   another folder than content beside the program
    --check            reads everything, tests this computer, and ends
    --probe ADDRESS    asks a running server for its version and its number of players, and ends

## The log

It goes to the screen: who joined and left, laps, results, and once a minute how busy the server was. **It holds the names and the internet addresses of your players.** Keep it only as long as you need it.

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
| The port is in use | Another server runs already. End it, or choose another port. |
| "this computer drives in another way than the game" | Please report that, with the name of your processor. Nobody can play on such a server. |
