# The website on trailbrake.gg

Status, 2026-12-26: the owner has bought the domain and answered the questions of section 8. The site is built as a draft, and the owner hasn't approved how it looks. Nothing is on a server yet. Only this plan is in `main`: `website/` and `tools/website/`, which it describes, follow once the draft is approved.

## Overview

One page shows the game, explains its name, and leads to the download. Three small pages stand beside it: news, how to run a server, and privacy with contact.

1. **The page explains its own name.** Its centre is the hairpin of the Falkenbruchring, which one drags a car through, with the brake, speed and cornering force of a real lap in the simulator.
2. **It is as honest as the game's own texts.** One car, one track, an early test version. What is missing is on the page too.
3. **It is plain files.** No framework, no cookies, no counting of visitors, nothing loaded from others.
4. **It knows as little as possible.** It runs on a server that the owner rents, which keeps no list of visits. It names the owner and a forwarding address, and no street.
5. **It opens together with the page on itch.io.** Today that one asks for a password, so a public website would lead people to a locked door.

## 1. To see and to change it

| Command | Does |
|---|---|
| `tools/website/build` | Makes `target/website`. `index.html` there also opens from the disk. |
| `tools/website/check` | Looks at every page as a visitor would, in a browser without a window, in about 10 s |
| `tools/website/media` | Makes the pictures and the lap's data again with the Mac's build, in about a minute |
| `tools/website/font` | Makes the web font from the game's own typeface |
| `tools/website/first-time` | Prepares a server, once |
| `tools/website/deploy` | Puts one approved commit there, and takes it back if it isn't right |

The texts are in `website/pages`. News and the guide for servers come from the released commit, which `website/release` names, since `main` is ahead of what people can download. After each release, that file gets the new commit.

## 2. Whom it is for, and what it should do

| Visitor | Wants to know | Finds |
|---|---|---|
| Sim racer with a gamepad, or later a wheel | Does it look like fun, and does it run on my PC? | The pictures, the hairpin, what one needs, the download |
| Programmer | What is Rattle, and is the source open? | "How it is made", and the link to GitHub |
| Tester who has the game | What is new? | News, and where to report |
| Group of friends | Can we race together? | The page about servers |

**The one goal is a download that somebody starts and tells us about.** itch.io counts views and downloads and says where people came from, which is enough to see whether the site works.

### What the page may say

| Topic | Rule |
|---|---|
| Proofs | Never that the download is proved. Windows never was, and the released Linux version isn't either. |
| Steering wheels | Always "an experiment that nobody has tried with a real wheel", until somebody has, with the warning and a link to [WHEEL-TEST.md](WHEEL-TEST.md) |
| Driving with others | "An experiment", until people have raced |
| Mac | "There is no download for the Mac" |
| The physics | What it does, such as 1000 steps a second and tyres that heat up. No "most realistic", and no comparison with other games. |
| AI | Said openly, as on itch.io |
| The owner's servers | Nothing |

English only, as the game is.

## 3. How it looks

- **The colours are those of the game's world:** asphalt `#3f4245`, white paint `#f6f7f5`, the red of the kerbs `#e0322f`, the orange of the car `#f58a1f`, grass and gravel. The first plan took near-black and orange from the icon, as very many sites do.
- **One strong idea, and calm around it:** the red trail through the hairpin is as wide as the brake is hard, and tapers off as the driver lets go. That is trail braking, in one picture.
- **Letters:** the game's own typeface for headings and speeds, and Barlow, an open font, for text. Both come from our own server.
- **For everybody:** the hairpin works by keyboard and has a table behind it. It stands still for somebody who asked their system for less motion, and is a finished drawing without JavaScript.
- **Not:** a wall of equal boxes, invented quotes or numbers of players, stock photos, or real makes of cars.

A first visit loads 370 kB, and the whole site is 2 MB.

### Films, later

The top has a still picture. A film would show more, but `game --film` films in real time, and the Mac can't keep up: a race took 36 ms for each image, where 30 a second need 33.

- It needs a small change to the game: `--film` for a saved drive, at a fixed step instead of the clock's, without the display. Watching a drive already takes the time of a frame as a number (`Player::pass`).
- Races can't be watched again, so they can't be filmed that way.
- 8 s at 720p are about 0.8 MB. The best time for it is after the better track of `t3/increase-track-visual-fidelity`, when all pictures are made again anyway.

Pictures go into the repository only for a publication, since each time adds to it for good.

## 4. The server

nginx and certbot from Ubuntu's own packages, which get security updates by themselves. GitHub Pages was the first plan, but GitHub logs the visitors' internet addresses.

- **No list of visits.** `access_log` is off, and the error log takes only faults of the web server itself.
- **No answer to a wrong name.** Whoever tries all addresses of the internet doesn't learn that the website is there. But the domain leads to the server's address, which anybody can look up.
- **Only files.** The browser may load nothing from elsewhere, whatever a page says.
- **A user of its own.** `website` can log in with one key, and owns nothing but the site's folder.
- **Going back.** A link names the version that is served. `tools/website/deploy` checks the site from outside after switching, and switches back if anything is wrong.
- **Nothing about the server is in the repository.** Its address comes from the environment.

All of this was tried in a container with Ubuntu 26.04: setting up twice, deploying, a failed deployment, going back, wrong names, and what is logged. Only the certificate couldn't be, since that needs the domain.

`TRAILBRAKE_WEBSITE_THROUGH` shows the site through SSH, before a port or the domain is open.

**Each of these needs the owner's go-ahead:** setting up the server, opening a port, and every deployment. This should go into `AGENTS.md` once the site is approved. The go-ahead for a release also covers the site's version and news, and nothing else on it.

## 5. Privacy and law

What follows was read in the laws themselves and in a commentary, on 2026-12-26. It is no legal advice.

**Who has to be named?** Swiss law (UWG, article 3, paragraph 1, letter s) wants identity, contact address and e-mail from whoever offers goods, works or services in electronic commerce.

- A free game can count as such an offer. But Bühler's commentary says that private providers without commercial aims have no such duty (notes 15 to 18). Another commentary sees it more strictly.
- The duty would begin with money: sales, advertising, perhaps donations.
- Where it applies, a pseudonym isn't enough, and neither is a form in place of an e-mail address. A company's address needn't be its registered seat.
- The data protection law (DSG, article 19) wants the identity and "contact details" of whoever collects personal data. It doesn't mention a street.
- German rules are stricter. Whether they reach a Swiss hobby in English is unclear.

**So the page names "Patrick Lemke" and `hello@trailbrake.gg`.** The name is public already, in the licence. The address forwards, so the private one stays private, and it can be replaced if it gets spam.

**A company's address isn't better, for now.** It isn't needed for a private hobby, and it would make the game look like the company's business, which is just what brings the duty. It also ties the two together in public for good. It stays the way out if money ever comes in: "c/o" the company, where post arrives, with its agreement.

The domain's public entry shows the owner as "Redacted for privacy".

**What the site stores:** nothing. So it needs no banner for cookies.

## 6. Steps

| Step | Work | Who | Done when |
|---|---|---|---|
| 1. Domain | Bought on 2026-12-26 | Owner | **Done** |
| 2. Draft | All pages, the build, the checks, and the scripts for the server | Agent | Built. **The owner likes it**, or says what to change |
| 3. Server | `first-time` and the first deployment, looked at through SSH, with all ports still closed | Agent, **with the owner's go-ahead** | `tools/website/check --there` passes |
| 4. Domain and mail | A and AAAA records for `trailbrake.gg` and `www`, and forwarding for `hello@trailbrake.gg` | **Owner**, at the registrar; the agent says what to enter | A mail to it arrives |
| 5. Download | Start the released version on a real Windows PC. Teach `tools/publish` that the page may be open. New text and pictures for itch.io. | Agent; a tester for Windows | It starts and drives there |
| 6. Opening | Open ports 80 and 443, get the certificate, open the page on itch.io, put the link into the README, GitHub and itch.io | Agent, **each with the owner's go-ahead** | Somebody who has never seen it gets from `trailbrake.gg` into the game |
| 7. Telling people | Drafts for Discord, a forum for sim racers and one for programmers | Agent writes, **owner** posts | |
| 8. Films | As in section 3 | Agent | They run smoothly, checked image by image |

The A and AAAA records come last in step 4, since they make the server's address public.

### Later, and not planned

- **Drive in the browser.** The simulation also compiles with stock Rust, so it might run there. Nobody has tried it, and the graphics would have to be written again.
- Best times of all players, a list of servers, a newsletter, other languages, a page for the press.

## 7. Risks

| Risk | Response |
|---|---|
| Someone has rights to the name | A search on the web found no such trademark. The Swiss, EU and US registers themselves haven't been searched. |
| The game crashes for the first strangers | Step 5 comes before the opening. The page says "early test version" beside the button. |
| Players can't join a server after a release, since all need the same version | The page about servers says so |
| The site falls behind the game | News and version come from the release, and pictures from a script |
| Many people come at once | A small page, the download on itch.io, and a limit on what the web server may take from the machine |
| The certificate isn't renewed | certbot looks twice a day whether it has to. Without an e-mail address, Let's Encrypt can't warn. |

## 8. Decisions

| Question | Answer of 2026-12-26 |
|---|---|
| Is "Trailbrake" the final name? | Yes |
| May everybody download the game from itch.io once the site opens? | Yes, suggested with: once it has started on a real Windows PC |
| Where does the site run? | On a server that the owner rents |
| Who is named as the person behind it? | Suggested: the name and a forwarding address, as in section 5. **Open** |
| Is Discord open to everybody? | Probably. The page needs an invitation that doesn't expire. **Open** |

## Sources

[UWG](https://www.fedlex.admin.ch/eli/cc/1988/223_223_223/de) and [DSG](https://www.fedlex.admin.ch/eli/cc/2022/491/de) on Fedlex. [Gregor Bühler on UWG 3 I s](https://karmarun-res.cloudinary.com/image/upload/v1513275583/homburger/UWG3s-u.pdf). [IT-Recht Kanzlei](https://www.it-recht-kanzlei.de/impressum-schweiz.html) on the Swiss duty. GitHub on [what Pages logs](https://docs.github.com/en/pages/getting-started-with-github-pages/what-is-github-pages). itch.io on [who sees a page](https://itch.io/docs/creators/access-control).
