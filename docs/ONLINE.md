# Online: a list of servers, and accounts

Status: a plan of 2027-01-01. It replaces a much larger one with a calendar, race passes and ratings, which the owner cut down that day. Step 1 is in `main` since that day, and comes with the next release.

## What it is

- **"Multiplayer" shows the official servers:** name, track, car, time of day, and how many are there. One click joins.
- **A couple of official servers run all the time,** each with a track, a car and an hour of its own. Practice and race take turns, as today.
- **Servers that others run** are one page further, under "Other servers", if they want to be.
- **An account** gives a protected name on the official servers and a profile picture, and lets us ban somebody.

**Later, each with a plan of its own:** rating, race history, statistics. **Not planned:** a calendar, entering races, chat.

## Decided by the owner

| | |
|---|---|
| The account asks for an e-mail address and a name. One signs in with a code by e-mail, without a password. | 2026-12-28 |
| The service is written in Rattle | 2026-12-28 |
| Official servers that run all the time, in a list with those of others | 2027-01-01 |
| The account is for a protected name, bans and a picture, and later for rating and history | 2027-01-01 |
| All of it runs on the machine that has the website. A couple of servers are enough. | 2027-01-01 |
| Who has no account can drive on official servers too, as a guest. The game encourages them to make one. | 2027-01-01 |
| The owner is named as responsible for the data, before the first account of a stranger | 2027-01-01 |
| Step 1 is built now, as an exception to the freeze of new features during the beta | 2027-01-01 |

## The list

1. A server with `listed = yes` in `server.txt` tells trailbrake.gg every minute that it is there.
2. There, `trailbrake-server --keep-list` asks it back as a game does, from another port, and every 15 s from then on. Only who answers, and says in the answer that it wants to be there, is in the list. So one behind a closed router isn't, and neither is one that somebody else has announced. Who stops drops out within a minute.
3. It writes the list as `servers.txt`, and the website's nginx hands that out. The game fetches it while the page is open, through the system's `curl`, as it does with `releases.txt`.

So this step needs no web service of our own, no encryption and no new name in the DNS. The code is in `server/src/list.rs`, `server/src/announce.rs`, `net/wire/src/all/list.rs` and `game/telling/src/all/listing.rs`.

- **The game asks no server of the list itself.** Otherwise opening the page would show the player's internet address to everybody who runs one.
- **Nobody can list somebody else's address,** or use the list to flood one: the question holds a number that only who hears it can send back, and it is no longer than the announcement. Strangers get at most 500 questions a second, and 8 from one address. And since every server answers such a question, the answer says whether it has `listed = yes`.
- **A server of another version** is in the list, but can't be joined, and the list says why.
- **Official ones come first,** and no other server can say that it is one. It can only choose its name, so the official ones have the page "Multiplayer" to themselves. All others are one step further, under "Other servers", where one also joins by address. The owner decided so, to keep the page simple.
- **At most 300 others, and 8 from one address,** or from one /48 with IPv6. `--refuse IP` leaves all of that out.
- **When the keeper begins anew,** the official servers are there at once, and the others within a minute.
- **Typing an address** works as before, also if the list can't be reached.

**To begin with, three official servers,** one for each track, such as Falkenbruchring with the roadster by day, Rabenkamm with the GT3 in the evening, and Möwenkai with the touring car at night. The computer's drivers fill the grid, so that one person is enough for a race. An empty server costs next to nothing, since no tick runs without players.

**The hour is new for servers.** They don't know one today. It is a setting, the same for everybody there, and doesn't pass.

## The account

**Signing in happens in the browser,** at an address beside the website. "Sign in" in the game opens that page with a short code that both show. Once one has signed in there and agreed, the game gets a key of its own and keeps it. So there is one set of forms, and the game needs no page for any of it.

**The name is proved without sending a secret to the server,** as nothing is encrypted there. The game asks our service, which is encrypted, for a ticket that holds only for this one join. Somebody who copies it from the line can do nothing with it.

- **On servers of others the name isn't protected** at first, and nothing there looks as if it were.
- **A ban** holds for all official servers, for a time or for good, and takes effect at once. It is a command on the machine. **Somebody with another e-mail address, or as a guest, can come back.** So guests are a setting of each server, and can be switched off where there is trouble. No system that asks for so little can prevent that.

**The picture:** the browser cuts it to 128 x 128 and sends plain pixels. The service checks only how many they are, so neither it nor the game ever opens a stranger's image file. Others see it in the list of players on official servers. Each new one is reported to the owner on Discord, and a command removes it.

### What is kept

| | How long |
|---|---|
| E-mail address, name, picture, where one is signed in | Until the account is deleted, which one can do oneself, and 30 days more in encrypted copies |
| A ban and its reason | Until it ends |
| Attempts to sign in, by internet address | In memory only |

So it is a little more than the e-mail address, and the page on privacy has to list it. `trailbrake.gg` itself goes on storing nothing.

## Where it runs

- **The same machine as the website,** as a user of its own, with limits for memory and processor, and behind the nginx that is there.
- **The price of sharing:** whoever breaks into anything else on that machine as root could read the e-mail addresses, and a flood against one service can hit all of them. Nothing is kept there but what the table above says, and the servers' log, see below.
- **The repository still names no server.** The game knows only the web address of the service. The rule in `AGENTS.md` and [M5-MULTIPLAYER.md](M5-MULTIPLAYER.md) that the owner's server is in no list has to change for the official ones.
- **The servers' log** has players' names and internet addresses. `tools/server/first-time` keeps it apart from the machine's other logs, and has it deleted after 14 days, as the page on privacy says. `journalctl --namespace=trailbrake` shows it.
- **Mail** goes out through a mail service, since mail that a new server sends by itself often ends in spam.

## Steps

| Step | Work | Size |
|---|---|---|
| 1. **The list** | The hour on servers, `listed`, the service with the list, the page in the game, three official servers | Medium |
| 2. **Accounts** | Signing in, the name on official servers, bans, the page on privacy, mail, encrypted copies, an attack by an agent that hasn't worked on it | Large |
| 3. **The picture** | Sending it in, showing it, removing it | Small |
| Later | Results kept for each account, then history and rating | |

- **Steps 1 and 2 change the packets,** so game and servers have to be released together.
- **With the release of step 1,** these public texts have to change, and not before:
  - `website/pages/index.html` says that on a server it is always afternoon. Then: "A server has its own."
  - `website/pages/privacy.md` names only the question at the start. To add: while "Multiplayer" is open, the game asks this website for the list of servers every 15 s. And whoever lists their server makes its address public.
  - The text on itch.io in [ITCH.md](ITCH.md) says "At its start it only asks trailbrake.gg which versions are out". The list comes to that. `README.txt` of the three downloads says so already, since it goes out with the game.
- **Opening ports, DNS records and each deployment** need the owner's go-ahead for that very step.
- **Race history begins on the day that it is built.** Nothing before that is kept.
