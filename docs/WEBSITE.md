# The website on trailbrake.gg

Status: **online since 2026-12-28**, at https://trailbrake.gg, with the demo that runs in the browser. Every further deployment needs the owner's go-ahead.

## Overview

One page shows the game and leads to the download, Discord and the channels. Four small pages stand beside it: news, how to run a server, how the game is made with AI, and privacy.

1. **The message: a high-quality racing sim, free and open source.** Large pictures and a short film carry the quality. How the game is made, with AI, isn't the focus. Practising with one's own AI agent is, since players get something from it.
2. **It is as honest as the game's own texts.** What is an experiment is called one.
3. **It is plain files.** No framework, no cookies, no counting of visitors, nothing loaded from others.
4. **It knows as little as possible.** It runs on a server that the owner rents, which keeps no list of visits. It names nobody, only `hello@trailbrake.gg`.
5. **The name gets a small note.** An earlier draft had a hairpin that explains trail braking as its centre. The owner decided against that.

## 1. To see and to change it

| Command | Does |
|---|---|
| `tools/website/build` | Makes `target/website` in about a second, and checks its links. `index.html` there also opens from the disk. |
| `tools/website/build --publication` | The same, but refuses as long as `website/site.json` still waits for something |
| `tools/website/first-time` | Prepares a server in steps: the web server, the ports, the certificate |
| `tools/website/deploy` | Puts one approved commit there, and takes it back if it isn't right. `--rehearse` puts it where only the server itself can reach it, and `--look` shows that. |

The page `drive.html`, on which one drives in the browser, is there once `tools/web/build` has run, with the links to it. [BROWSER.md](BROWSER.md) has all about it. Its rules for the browser are a little wider than those of the other pages, by a `map` in `nginx.conf`.

The page `start.html` is only for ads: no other page leads to it, and searches are asked to leave it out. Its invitation to Discord is its own, `discordads`, and Discord counts how often it was used. So we see whether an ad works, and the site still counts nobody.

The page `download.html` has the three downloads, and how to start each. With a system behind it, as in `download.html?windows`, it starts that download by itself, and so one click on the start page is enough. The files are on GitHub, see [ITCH.md](ITCH.md), and `tools/website/deploy` puts nothing online while one is missing. For questions the page leads to Discord first, and then to our address. Who comes there from `start.html` gets the invitation of the ads.

The texts are in `website/pages`, and all addresses in `website/site.json`. News and the guide for servers come from the newest release, which that file names too, since `main` is ahead of what people can download.

The game's page "Multiplayer" asks for `servers.txt`, which isn't part of the site: `trailbrake-list.service` writes it on the same machine, and nginx hands it out. [ONLINE.md](ONLINE.md) has the plan.

The game asks for `releases.txt` at its start, which the build makes from `releases` in `website/site.json`: each release's commit with the systems that have it, the newest first. An older game then says that a new version is out, and its button opens `download.html` with the game's own system behind it, so the download starts at once. So **that notice comes only once the website is online with the new release in that list.**

**With a release** that the website should show, prepare the texts on a branch of their own, and merge it only after the release, since the page tells only of what people can download. The last time was the release `7cc32624` of 2026-12-31. The order:

1. Film again what looks different, with `tools/photo/files content` in a checkout first, or "Photo" is quietly drawn as "High", and measure the RTX 3080's times again if the drawing has changed.
2. After the release, merge no change to the game until the website is online, since the demo is built from the website's commit.
3. Put the released commit on top of `releases` in `website/site.json`, as the version names it, with the systems that have it: `windows linux`, and `macos` only once the Mac has it too. Leave the older ones there. News, the guide for servers and the maps come from there.
4. Merge, then `tools/web/build`, `tools/website/build` and `tools/web/check`.
5. `tools/website/deploy --rehearse`, the owner looks at it, and then `--approved`.

### Must be true on opening day

| Sentence on the page | On 2026-12-28 |
|---|---|
| An AI agent reads one's laps, makes an exercise, and reads how it went, over MCP | True since the release 0b8aac8. Claude was tried with that download: asked about Köhlerkehre in a scripted lap, it found the early braking and the 32 km/h, set an exercise, compared three attempts and set the next one. The talk on the page is still made up, and says so. |
| Mark a corner and repeat it | True, and in the download |
| Triple screens | True, and in the download. The owner said on 2026-12-31 that they have been checked and are fine. |
| VR, in beta, tested on Windows and Linux | True, and in the download ([VR.md](VR.md)): with a Quest 3 on Linux, and on Windows as the owner said on 2026-12-29 |
| Steering wheels work, and were tested with direct drive | The owner said so on 2026-12-29. More feedback is wanted. |
| Broadcasting: every camera, graphics, and a place on the server | True, and in the download |
| An RTX 3080 needs 1 to 3 ms for a picture | Measured with `--measure --size 2560x1440 --quality medium`: 0.7 to 3.2 ms in the median, by place, on `ea2877f0`. The most is in the forest with thick smoke |
| "Join the Discord" | True. The bot made the invitation, so it names nobody, and it never expires. |
| One can drive in the browser | Online, see [BROWSER.md](BROWSER.md). Tried with NVIDIA cards and an Apple chip only, and the page says that it is an experiment. |
| It runs on Windows | True. It was tried on a real PC on 2026-12-27. |
| Driving with others is an experiment | True. The text changes once that does. |

## 2. Whom it is for, and what it should do

| Visitor | Wants to know | Finds |
|---|---|---|
| Sim racer with a gamepad, or later a wheel | Does it look like fun, and does it run on my PC? | The film, the pictures, what one needs, the download |
| Programmer | What is Rattle, and is the source open? | "How it is made", and the link to GitHub |
| Tester who has the game | What is new? | News, and where to report |
| Group of friends | Can we race together? | The page about servers |

**The one goal is a download that somebody starts and tells us about.** GitHub counts the downloads, which is enough to see whether the site works. itch.io counts those on its own page.

### What the page may say

| Topic | Rule |
|---|---|
| Proofs | Never that the download is proved. Windows never was, and the released Linux version isn't either. |
| Steering wheels | That they work and were tested with direct drive, and that we want to hear how other wheels feel. Always with the warning that a strong one can hurt one's hands, and a link to [WHEEL-TEST.md](WHEEL-TEST.md) |
| Driving with others | "An experiment", until people have raced |
| Mac | Offered since 2026-12-31, for Apple's own processors. Without VR, and without a download of the server. |
| The physics | What it does, such as 1000 steps a second and tyres that heat up. No "most realistic", and no comparison with other games. |
| AI | Said openly, as on itch.io |
| Servers | That three official ones are always open. Nothing about the machine that they run on, and no other server of the owner's. |

English only, as the game is.

## 3. How it looks

- **The download names the visitor's own system,** and the others beside it. The browser says which one that is, and the page sends it nowhere. On a phone it says just "Download", with all three beside it.
- **Large pictures of the game, few words, much room.** A film of 14 s at the top shows all three tracks in the quality "Photo", and the Möwenkai in the rain, as the owner wished on 2026-12-30. It has no sound, has a button to pause it, and stands still for somebody who asked their system for less motion.
- **The order is the owner's, of 2026-12-28:** what is built from scratch, practising with an AI agent, broadcasting, more features, and only then tracks and cars. The judges come back once they are what the owner wants.
- **Only a feature that one can use has a film,** of 7 to 17 s, which loads when somebody chooses it. The one of the AI coach takes a minute and explains it in four steps, with subtitles and the display's numbers enlarged. Its numbers are those of the drive that it shows, by a script that brakes later each time, and the talk on the page has the same ones. What isn't a feature, such as the engine, gets a short description. A list of features stands beside one screen, and two pictures turn into their films. Without JavaScript, the links open the films.
- **The colours are those of the game:** the dark ink (`#161622`) and orange (`#ff8a1a`) of the icon, white paint, and one red and white kerb below the film.
- **Letters:** Noto Sans, from our own server. The build keeps only the letters of European languages, 20 kB for each weight, and `licences.txt` has the licence of the fonts.
- **Not:** a wall of equal boxes, invented quotes or numbers of players, stock photos, real makes of cars, or "triple A".

The start page is about 4.9 MB, and 3.4 MB of that are the film at the top. From 1,400 px of width on, or 900 px on a sharp screen, that film comes in 2560x1440 and has 6.3 MB. The features' films are in 1920x1080 where the game was filmed so large. They add 85 MB, which only those get who choose them.

The films are made of races and scripted drives that the game filmed by itself with `--film`. The one at the top has the graphics switched off by `F1` to `F8`. The one of VR shows the pictures of both eyes, from a headset that is made up and turns by a plan, as in `backend/tests/vr_runtime.c`. The game's display is a layer of its own there, so the film doesn't have it.

Pictures and the film go into the repository only for a publication, since each time adds to it for good. Until then they are in `~/.local/share/trailbrake-website/media`, and then in `website/media`, which the build prefers.

The maps of the tracks are drawn by the build, from the released track files.

## 4. The server

nginx and certbot from Ubuntu's own packages, which get security updates by themselves. GitHub Pages was the first plan, but GitHub logs the visitors' internet addresses.

- **No list of visits.** `access_log` is off, and the error log takes only what stops the web server.
- **No answer to a wrong name.** Whoever tries all addresses of the internet doesn't learn that the website is there. But the domain leads to the server's address, which anybody can look up.
- **Only files.** The browser may load nothing from elsewhere, whatever a page says.
- **A user of its own.** `website` owns nothing but the site's folder, and can log in with one key, or not at all.
- **A flood of visitors stays harmless.** nginx gets at most half a processor core and 256 MB, and a limit on how fast it sends each file.
- **Going back.** A link names the version that is served. `tools/website/deploy` checks the site from outside after switching, and switches back if anything is wrong.
- **What was looked at is what goes online.** A rehearsal has a name with a sum of all its files, and only a build with that very name is put online. Opening the ports publishes nothing by itself.
- **Nothing about the server is in the repository.** Its address comes from the environment.

All of this was tried on 2026-12-28 in a container with Ubuntu 26.04: setting up twice, a machine that has other sites, rehearsing, deploying, a failed deployment, going back, wrong names, old encryption, links that lead root elsewhere, and that the logs stay empty. Only getting a real certificate couldn't be, since that needs the domain: a self-made one stood in for it.

**Each of these needs the owner's go-ahead:** setting up the server, opening a port, and every deployment. `AGENTS.md` says so too.

## 5. Privacy and law

What follows was read in the laws themselves and in a commentary, on 2026-12-26. It is no legal advice.

**Who has to be named?** Swiss law (UWG, article 3, paragraph 1, letter s) wants identity, contact address and e-mail from whoever offers goods, works or services in electronic commerce.

- A free game can count as such an offer. But Bühler's commentary says that private providers without commercial aims have no such duty (notes 15 to 18). Another commentary sees it more strictly.
- The duty would begin with money: sales, advertising, perhaps donations.
- Where it applies, a pseudonym isn't enough, and neither is a form in place of an e-mail address. A company's address needn't be its registered seat.
- The data protection law (DSG, article 19) wants the identity and "contact details" of whoever collects personal data. It doesn't mention a street.
- German rules are stricter. Whether they reach a Swiss hobby in English is unclear.

**So the page names nobody,** which the owner decided on 2026-12-28, and collects nothing: no list of visits, no forms, no counter. If money ever comes in, somebody has to be named. The name stays visible in the licence and in the history of the code.

The domain's public entry shows the owner as "Redacted for privacy".

**What the site stores:** nothing. So it needs no banner for cookies.

## 6. Steps

| Step | Work | Who |
|---|---|---|
| 1. Domain, mail, accounts | **Done** | Owner and agent |
| 2. Pages, pictures, film | **Done** | Agent |
| 3. Discord | **Done.** The channels stay as they are, open to everybody who joins. | Owner and agent |
| 4. The game | **Done** with the release 0b8aac8 | Agents |
| 5. Server | **Done** on 2026-12-28: `first-time install`, and a rehearsal that was looked at through SSH. | Agent |
| 6. Opening | **Done** on 2026-12-28: ports 80 and 443, the A, AAAA and CAA records, the certificate, and `deploy --approved`. The README, GitHub, itch.io and the channels' profiles link to the site. | Owner and agent |

The A and AAAA records make the server's address public. The records for mail and Bluesky have to stay.

### To be found in Google and Bing

The build writes `robots.txt`, `sitemap.xml` with every page but the one for ads, and on the start page a description of the game for search engines (schema.org). Nothing of it follows visitors.

Once that is online, the owner's accounts tell the search engines of the site:

1. In [Google Search Console](https://search.google.com/search-console), add `trailbrake.gg` as a **domain**. Google shows a TXT record, which goes into the DNS **beside** the others: those for mail and Bluesky stay. It has to stay for good. No file and no tag in the page is needed.
2. There, submit `https://trailbrake.gg/sitemap.xml`, and ask for the start page to be indexed.
3. In [Bing Webmaster Tools](https://www.bing.com/webmasters), import the site from Search Console, and look whether the sitemap came along.

### Later, and not planned

- Best times of all players, a list of servers as a page, a newsletter, other languages, a page for the press.

## 7. Risks

| Risk | Response |
|---|---|
| Someone has rights to the name | No such trademark was in the US register, Swissreg or TMview, which covers the EU, on 2026-12-28. [STEAM.md](STEAM.md) has more. |
| The game crashes for the first strangers | Step 4 comes before the opening. The page says that it is in beta. |
| Players can't join a server after a release, since all need the same version | The page about servers says so |
| The site falls behind the game | News and version come from the release, and pictures from a script |
| Many people come at once | A small page, the downloads on GitHub, and a limit on what the web server may use |
| The certificate isn't renewed | certbot looks twice a day whether it has to. Without an e-mail address, Let's Encrypt can't warn. |

## 8. Decisions

| Question | Answer, of 2026-12-26 if nothing else is said |
|---|---|
| Is "Trailbrake" the final name? | Yes |
| May everybody download the game from itch.io once the site opens? | Yes, suggested with: once it has started on a real Windows PC. The owner had the page opened the same day, before the site. |
| Where does the site run? | On a server that the owner rents |
| Who is named as the person behind it? | Nobody, only `hello@trailbrake.gg` (2026-12-28) |
| Is Discord open to everybody? | Yes, with an invitation that never expires (2026-12-28) |

## Sources

[UWG](https://www.fedlex.admin.ch/eli/cc/1988/223_223_223/de) and [DSG](https://www.fedlex.admin.ch/eli/cc/2022/491/de) on Fedlex. [Gregor Bühler on UWG 3 I s](https://karmarun-res.cloudinary.com/image/upload/v1513275583/homburger/UWG3s-u.pdf). [IT-Recht Kanzlei](https://www.it-recht-kanzlei.de/impressum-schweiz.html) on the Swiss duty. GitHub on [what Pages logs](https://docs.github.com/en/pages/getting-started-with-github-pages/what-is-github-pages). itch.io on [who sees a page](https://itch.io/docs/creators/access-control).
