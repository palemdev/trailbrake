# Trailbrake on Steam

Status, 2026-12-28: a plan. Nobody has signed up at Steam yet, and nothing there exists. The owner decided that day that the game comes to Steam, is **completely free**, keeps its name, and begins in **Early Access**.

Valve's rules were read on that day. They change, so whoever does a step reads its page again first. "To check" marks what we couldn't confirm.

## Overview

1. **It takes at least 4 to 6 weeks** from the sign-up to the release, mostly waiting for Valve.
2. **It costs $100, once.** Valve pays that back only after $1,000 of sales, so a free game never gets it back.
3. **The game needs little new.** It runs without Steam's own library, the Steamworks SDK. New are an upload, a store page, a trailer and tests under Steam.
4. **Early Access fits.** Other games there are free and open source too.
5. **Real PCs come first.** Reviews on Steam are public from the first day and stay.

## 1. Steps

| Step | Work | Who | Done when |
|---|---|---|---|
| 1. Sign up and pay | [Steamworks](https://partner.steamgames.com/doc/gettingstarted/onboarding), in this order: exact legal name and contracts, the [$100](https://partner.steamgames.com/doc/gettingstarted/appfee), then bank, tax and identity. The bank account needs the same name. The release is possible 21 days after the payment at the earliest. | **Owner** | Valve has checked the tax details, which can take 30 days |
| 2. Ready for strangers | The tests in section 5 | Agent, testers | Each is passed, or the owner accepts what is missing |
| 3. Set up the app | "This is a free product", Windows and Linux, one depot for each | Agent, **with the owner's go-ahead** | Both start from a private branch |
| 4. Store page | Texts, pictures and trailer from sections 2 to 4, and the survey about the content | Agent makes them, **owner approves** | Valve has approved the page, typically in 3 to 5 working days. Hand it in at least 7 working days ahead. |
| 5. Coming Soon | The page is public for [at least two weeks](https://partner.steamgames.com/doc/store/coming_soon). Longer is better, since people can put the game on their wishlist. | Agent, **with the owner's go-ahead** | |
| 6. Build | It goes live on the default branch, by hand in the browser, since [Valve reviews that one](https://partner.steamgames.com/doc/store/review_process). Players don't get it before the release. Then it is handed in, after the store page. The review takes 1 to 5 days. | Agent, **with the owner's go-ahead** | Valve has approved it |
| 7. Release | The button in Steamworks. Nothing is released by itself. | **Owner** | A stranger has installed it and drives |

Steps 1 and 2 can begin now, side by side. The sign-up contains the payment, so it can't be done first and paid later. The 21 days and the two weeks can overlap.

**Who may do what:** accounts, contracts, payments and passwords are the owner's alone. Every change that strangers can see needs their go-ahead, as on [itch.io](ITCH.md).

## 2. Free, open source and Early Access

[Valve's page](https://partner.steamgames.com/doc/store/earlyaccess) doesn't say whether a free game may use Early Access. The shop does: on 2026-12-28 its search listed about 2,700 free games in it. These are open to read as well, and sell nothing in the game:

| Game | What it is | In Early Access since |
|---|---|---|
| [Fly Dangerous](https://store.steampowered.com/app/1781750/) | Racing, with spaceships | May 2022 |
| [Hypersomnia](https://store.steampowered.com/app/2660970/) | Shooter with an engine of its own | December 2023 |
| [Red Planet Rampage](https://store.steampowered.com/app/2717710/) | Shooter by students | June 2024 |
| [Warfork](https://store.steampowered.com/app/671610/) | Arena shooter | August 2019 |

What Early Access asks of us:

- **A game that can be played now,** and no promise of what comes when.
- **Steam isn't later than other shops.** From the release on, a version comes to Steam and itch.io on the same day. Players need that anyway, since a server only takes its own version.
- **A trailer that shows the game being played.**
- **No way back:** a game that was released can't become "Coming Soon" or Early Access again.

### Draft of the answers

Valve asks [six questions](https://partner.steamgames.com/doc/store/earlyaccess). The answers appear on the page.

> **Why Early Access?**
> Trailbrake can be raced today, but it is young. How a car feels, how the computer's drivers race and which PCs the game runs on can only be found out with many drivers. Early Access lets you drive now and tell us what is wrong.
>
> **Approximately how long will this game be in Early Access?**
> We don't know yet. It stays until the cars, the opponents, steering wheels and driving with others work as well as we want. We'd rather name no date than a wrong one.
>
> **How is the full version planned to differ from the Early Access version?**
> We want better opponents, support for more steering wheels, and races with others that are no longer an experiment. Plans can change, so please judge the game by what is in it today.
>
> **What is the current state of the Early Access version?**
> Three cars, from an open roadster to a GT3, and three tracks. You can drive against your own ghost, race up to 11 computer opponents, and change the car's setup. Steering wheels work and were tested with direct drive, and we want to hear how other wheels feel. Driving with others is an experiment. Known: the opponents brake too much around others, and make more mistakes on the street circuit.
>
> **Will this game be priced differently during and after Early Access?**
> No. Trailbrake is free and open source, and there is nothing to buy in it.
>
> **How are you planning on involving the Community in your development process?**
> Tell us in Steam's discussions, on Discord or on GitHub what you like and what is broken. A recording holds your whole drive, so if you send one, we can see just what you saw. The source and the plans are public.

Go through the third and fourth answer again before the page is handed in.

## 3. The store page

What [WEBSITE.md](WEBSITE.md) says a page may claim holds here too: no "most realistic", no proofs for the download, and driving with others only as an experiment.

**Name:** Trailbrake. **Short description:**

> A free, open-source racing simulator. Three cars, three tracks and honest physics: race up to 11 computer opponents, or hunt your own ghost.

**About this game:**

> **Trailbrake is a racing simulator with its own engine and its own physics.** Each car is calculated a thousand times a second: its tyres heat up, its weight shifts, and the brake helps you to turn. That last one is called trail braking, and gave the game its name.
>
> - **Three cars:** an open roadster, a touring car with front-wheel drive, and a GT3 on slicks.
> - **Three tracks:** the fast Falkenbruchring in its forest, the hilly Rabenkamm, and the Möwenkai, a street circuit between walls.
> - **Race** up to 11 computer opponents, with flags and penalties.
> - **Beat yourself:** the ghost of your best lap drives with you.
> - **Set up your car,** and choose its paint.
> - **Drive with others,** as an experiment, on a server that anybody can run.
>
> **Free.** No ads and nothing to buy. The source is open, under the MIT License.
>
> An Xbox controller is best. Keyboard and mouse work too. Steering wheels work too, and were tested with direct drive.
>
> **A strong wheel can hurt your hands.** Set its strength low in its own software, keep its switch within reach, and take your hands off for the test of the motor. If the game freezes, the wheel may go on pushing until you switch it off.

The page says "free" and doesn't promise it for good: the owner decided that. Valve [wants no prices and no links to other places](https://partner.steamgames.com/doc/store/review_process) in a description. If the review objects to "Free", the rest of that paragraph stays. The page's field for a website leads to the server and to [WHEEL-TEST.md](WHEEL-TEST.md), by way of `trailbrake.gg` or GitHub.

| Field | Value |
|---|---|
| Genre, tags | Racing, Simulation. Tags: Racing, Automobile Sim, Driving, Realistic, Physics, Singleplayer, Multiplayer, Controller, Free to Play, Early Access |
| Systems | Windows and Linux. No Mac on Steam for now, though itch.io has it. |
| Windows needs | 64-bit Windows 10 or 11, and a graphics card with Vulkan 1.3 |
| Linux needs | glibc 2.34, a processor with AVX2, and a graphics card with Vulkan 1.3 |
| Slowest card for the page | To measure. We know the RTX 2070 and the RTX 3080. The GTX 1650 is an aim that nobody has tried ([M2-LOOKS.md](M2-LOOKS.md)). |
| Controller | "Full" only if one gets from the start to the end without a keyboard. To check. |
| Language | English |
| Support | `hello@trailbrake.gg`, once mail arrives there, and GitHub's issues |

**The survey about the content** has a part on AI. It asks about [what ships with the game and players see or hear](https://partner.steamgames.com/doc/gettingstarted/contentsurvey), and less about tools for development. We tell more than it asks:

> The code was written with the help of AI. The models of the cars were made with AI, by scripts that build them. The game makes no AI content while it runs.

Before it is handed in, somebody goes through everything that ships, such as liveries, signs, sounds and texts, and adds what else AI has made.

## 4. Pictures and the trailer

Sizes from Valve's pages for the [store](https://partner.steamgames.com/doc/store/assets/standard) and the [library](https://partner.steamgames.com/doc/store/assets/libraryassets). Those in `assets/itch` don't fit, except for the screenshots.

| Picture | Size in pixels | What is on it |
|---|---|---|
| Header capsule | 920 x 430 | Car and name |
| Small capsule | 462 x 174 | Mostly the name, since it is shown as small as 120 x 45 |
| Main capsule | 1232 x 706 | Car and name |
| Vertical capsule | 748 x 896 | Car and name |
| Screenshots, at least 5 | 1920 x 1080 or more, 16:9 | Only the game as it is played |
| Library capsule | 600 x 900 | Car and name |
| Library header | 920 x 430 | Car and name |
| Library hero | 3840 x 1240, with what matters in the middle 860 x 380 | A picture **without any words** |
| Library logo | 1280 wide or 720 high, PNG | Only the name, on a transparent ground |
| Shortcut icon | 256 x 256 or 512 x 512, PNG or ICO | The icon of the game |
| App icon | 184 x 184, JPG | The same |

**On the capsules** there is [only art, the name and an official subtitle](https://partner.steamgames.com/doc/store/assets/rules): no quotes and no other words, so also no "free" and no "out now". Five screenshots are there already. Those whose cars were put in place, 3 and 4, should be replaced by moments from real races.

**The trailer** is [required](https://partner.steamgames.com/doc/store/trailer): up to 1920 x 1080 at 30 or 60 frames a second, H.264 with AAC sound in an MP4, with at least 5,000 kbit/s. Proposal: 45 to 60 seconds, with driving from the first second, all three tracks and cars, and a race. `game --film` writes the images, but no sound, so the sound has to be recorded apart. No music without a licence for it.

## 5. The game under Steam

**Before strangers get it.** Wheels were tested with direct drive only, and most of Windows is open in [WINDOWS.md](WINDOWS.md):

| Test | Why |
|---|---|
| Windows on a real screen: gamepad, rumble, sound, fullscreen, Alt+Tab, display scaling | Never tried there |
| An AMD and an Intel graphics card | Only NVIDIA has been tried on Windows |
| Other steering wheels, after [WHEEL-TEST.md](WHEEL-TEST.md) | People on Steam will connect all kinds |
| A race of several people on a server | So far only scripted players |

**Once the app exists,** on its private branch:

| Test | What could go wrong |
|---|---|
| Start by Steam, on Windows and Linux | Steam starts our launcher, which starts the game. Steam has to see when it ends. |
| Steam's overlay | It draws into our Vulkan picture |
| Steam Input | It can show a gamepad twice, or a wheel as a gamepad |
| Linux in Steam's own [runtime](https://github.com/ValveSoftware/steam-runtime) | Other libraries than the system's. Our SDL already is Valve's build. |
| Steam Deck | Nobody has tried it: size of the text, speed, and all of it without a keyboard |
| Beside the version from itch.io | Both use the same folder for settings, laps and recordings, so best times are kept. They must not run in different versions on the same files without a test. |

**Later, and not needed for the release:** achievements, leaderboards, invitations to friends, and settings in Steam's cloud. Most of it needs the SDK. **The SDK never goes into this repository,** which is public, and neither does anything else that Valve shows only to partners. Read its terms before the first line of code.

**The server** stays a download on itch.io for now, and the page's website field leads there. Steam could carry it as a tool of its own.

## 6. Uploading

Steam's `steamcmd` uploads a folder for each system, by [scripts that say what goes where](https://partner.steamgames.com/doc/sdk/uploading). `tools/publish` makes both folders already, `target/windows/Trailbrake` and `target/release/linux/Trailbrake`.

Proposed, once the app exists:

1. `tools/publish` also uploads to Steam, on a branch for testing, from the same build as for itch.io.
2. An agent installs that branch on Windows and Linux and starts it.
3. The owner makes it the version for everybody, in the browser. By Valve's documents a script can't do that for the public branch, and Steam may ask for a confirmation on the phone.
4. Then come itch.io, the servers and Discord. Until all have the new version, players can't meet.

So a release has a step by hand that `tools/publish` doesn't have today, and it has to wait for it.

**The login:** an account of its own that may only change and publish this app. Its password and the login that `steamcmd` keeps stay outside the repository. The app's number and those of its depots are public, and may be in it.

## 7. Risks

| Risk | Response |
|---|---|
| Bad reviews in the first days | The tests of section 5 come first, and the page says what is missing |
| The game doesn't start on somebody's PC | The launcher says why. The page names Vulkan 1.3 and AVX2. |
| A strong wheel hurts somebody | A wheel gets no force without its setup in the game. The page has the warning. |
| Someone has rights to the name | On 2026-12-28 we searched the US register, Swissreg and TMview, which covers the EU and many other countries. None has "Trailbrake" or a word that begins with "trailbrak". That is no legal advice, and a register doesn't show rights that come from use alone. |
| People don't find the game, since "trail braking" is an everyday word of racing | The short description beside the name says what it is, everywhere |
| More players than the servers hold | Anybody can run one. The page promises none of ours. |
| More reports than we can answer | One place for each kind, named on the page |

## 8. Decisions

By the owner on 2026-12-28:

- **Early Access first.**
- **The page says "free",** without "for good".
- **They sign up as a person,** not as a company. The contracts need the legal name. The page also shows a developer and a publisher. Whether that can be another name, such as StrikeSide on itch.io, is to check while signing up, since the [social media accounts](SOCIAL.md) don't name the owner.

**Open: when the game is ready for strangers.** The owner decides that later. Proposed: after the first table of section 5, and with the next drivers of the computer, since today's are the weakness that everybody meets.
