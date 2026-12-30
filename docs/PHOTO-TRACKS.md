# The Rabenkamm and the Möwenkai like a photo

Status: a plan of 2026-12-30, which the owner asked for. The owner answered all four questions of section 9 on that day, and asked for more agents and more assets, all made by ourselves. This version has both. Steps 1 and 2 are built, and section 10 says how it turned out. It is not in `main` yet. It continues [PHOTO-TRACK.md](PHOTO-TRACK.md), which made the first track, and stands on the branch `photo-tracks`, made from `photo-track-plan` at 62e8e9a0, whose look the owner approved.

## Overview

The quality "Photo" comes to the two other tracks, with many agents side by side.

1. **Half of it is there already.** Light, sky, worn road, kerbs, rails and concrete work on both tracks today. What is missing is what stands there: the Rabenkamm has bare hills and the old trees, and the Möwenkai has houses in flat colours.
2. **First the groundwork, then up to 33 agents at once,** as many as this PC can carry by what was measured. Today one script makes all plants and things, so two agents would be in each other's way. After the groundwork each has files, an area and a budget of its own.
3. **The two tracks need different work.** The Rabenkamm needs land: meadows, vines, rock. The Möwenkai needs surfaces: plaster, brick, tiles, windows, cobbles.
4. **Five groups work for all tracks:** people, barriers, stands and two for vehicles. They also mend what the first track still lacks.
5. **Low, Medium, High, VR and the browser stay as they are,** and so do physics, lap times and recordings.

## 1. Where things stand

Seen in ten pictures of each track, drawn with the test version of fdf1b0f4. They are in `~/.cache/trailbrake/photo-tracks/today`.

| | Rabenkamm | Möwenkai |
|---|---|---|
| Works already | Light, sky, haze, road, kerbs, rails, gravel | Light, sky, road, concrete walls, rust on tanks and containers |
| Gives it away most | Smooth green hills to the horizon, without a tree, hedge or fence for long stretches | Red, blue and yellow walls without any structure, and roofs like coloured paper |
| Then | Dark, simple trees. Vines like green blocks. The cut at Hohlweg looks like clay. | Windows as dark rectangles. Bare pavements. Nobody and nothing in the streets. |
| Then | The old chapel, and no smithy, viaduct or waterfall at the corners named after them | Flat sea, and a green plane behind the town |

**What an image takes** on the RTX 3080 at 3440x1440, at 15 places at the wheel. Four of them were measured again on 62e8e9a0, with the same result to 0.02 ms:

| | High | Photo today | Limit | Left |
|---|---|---|---|---|
| Rabenkamm | 1.3 to 1.8 ms | 1.9 to 2.4 ms | 4.5 ms | 2.1 ms |
| Möwenkai | 1.2 to 1.7 ms | 1.8 to 2.3 ms | 4.5 ms | 2.2 ms |

The Falkenbruchring took 2.5 to 4.6 ms at such places, with everything in it.

**What ties Photo to the first track today:**

| | Needs |
|---|---|
| `content/photo` holds the plants of one track, and the game reads them once, at its start | A folder for each track, read when the track changes |
| `places.py` plants forest behind every wall, and has the first track's sites and its stadium in it | A plan of the land for each track |
| `plants.py` and `things.py` number all sheets in one go | Parts that are made separately and joined at the end |
| The road's wear fits a lap of 4,376 m, so there is a seam at the start line of the others | One number for each track |
| Houses know only "dull", "concrete" or "metal", and a colour | A number for the scan that belongs on them |

## 2. How houses get real walls

- **Each corner of a shape has 8 bits that say which second material lies over it.** Where none does, nobody reads them. They can carry the number of a scan, which only Photo looks at. `tools/looks` will show whether the other levels really stay the same.
- **Where on the wall a point is, the shader works out by itself** from its place and the wall's direction. So bricks don't stretch on a wall at an angle, and tiles follow the roof. Round towers need a look of their own.
- **The scan gives structure, dirt and relief, and the town's file still gives the colour,** so each quarter keeps its character. In Photo these colours become calmer: the same hues, but weathered, as the owner decided.
- **Windows get a sheet of their own:** frames, curtains, blinds, a dark room behind, and the sky mirrored in the glass.

## 3. The assets

**220 of them, all made here.** Section 4 lists them by name. The owner has none to add and wants them made here:

- **Everything that people have built is a shape from our own scripts:** houses, boats, carts, vehicles, furniture. No finished models from others, no recognisable make, and only made-up brands.
- **Free scans give only what a script can't:** the surface of plaster, brick or rust, leaves, grass and rock. Without them nothing looks like a photo.
- **People** are made with [MakeHuman](https://static.makehumancommunity.org/about/license.html), which says that its core assets are CC0. Clothes from its users can be CC-BY, so we make our own.
- **AI generators for models stay out,** as decided in [RICHER-LOOKS.md](RICHER-LOOKS.md), since the rights to their results are less clear.

**There are enough scans.** I looked through [Poly Haven](https://polyhaven.com/license)'s catalogue again on 2026-12-30, 522 models and 879 surfaces, which it says are CC0. I saw names and numbers and tried none of them. The counts are of names and tags that match, so some won't fit.

| For | Found |
|---|---|
| Walls and roofs | About 60 of plaster, 100 of brick, 29 of roofs, 64 of old stone walls |
| Pavements and quay | 99 of cobbles and paving, 18 of concrete walls |
| Port and shipyard | `container_side`, 28 of rust and painted metal |
| Rock | 38 models and 136 surfaces, such as `cliff_side` and `coastal_cliff_01` |
| Meadow | The grasses of the first track, and several flowers |
| **Vines** | **None.** Leaves from other scans, on stems and wires of our own. |

- **Each agent notes where a scan is from,** with address and SHA-256, in one list.
- **All of it stays outside the repository,** as decided for the first track. A track takes up to about 180 MB on the disk, where the first one takes about 100, and all share the sky. The owner decided on 2026-12-30 that the first track's files go into the one download, whose limit may grow for them. How large it gets with all three tracks is measured in step 3 and shown to the owner before the merge.

## 4. Who does what

**Rules, so that nobody waits for anybody:**

- **Everyone has files of their own.** A group writes `tools/photo/kits/NAME.py` for its shapes and sheets, and `tools/photo/places/TRACK/NAME.py` for where they stand. Nobody edits another group's files.
- **One agent keeps the shaders and `game/photo`.** Everybody else asks it.
- **Asset agents never build the game.** They use a finished one with `--content` and a folder of their own, as I did for the pictures of this plan.
- **Everyone gets a budget** in ms and in sheets. A track can have 128 sheets. About 30 surfaces, such as planks, rust and painted steel, are shared by all, and each group gets at most 3 of its own. Only ground, walls, trees and grass get more.
- **Each group delivers the same:** its files, pictures before and after from fixed places, what it costs, and its sources.

**Step 1, five agents:**

| | Does |
|---|---|
| **Engine** | A folder for each track, read when the track changes. Numbers for scans on walls. The road's wear for each lap. Fixed places for pictures on both tracks. The only change to `types`. |
| **Tools** | Kits, joining them, and only making anew what changed. A plan of the land for each track. The build refuses a thing on the road, inside a wall or before a camera. The first track has to come out as it is today. |
| **Surfaces** | The 30 shared surfaces, and one table of measured colours that all others keep to |
| **Look of the Rabenkamm** | Three target pictures in Blender |
| **Look of the Möwenkai** | The same: a street, the port, the seafront |

**Step 2, up to 33 agents:** the 30 groups below, the one for the engine, and one for each track who joins what is ready, from the first group on.

| | Group | Makes | ms |
|---|---|---|---|
| **Rabenkamm** | 1. Meadow | Tall grass, dry grass, mown grass, poppies, daisies, thistles, molehills | 0.5 |
| | 2. Fields | Hedges, pasture fence, gate, hay bales, wrapped bales, water trough, ploughed field, stubble field, farm track | 0.2 |
| | 3. Vines | Young vine, old vine, end post, wires, grapes, vines for far away | 0.4 |
| | 4. Vineyard | Dry stone wall, stone steps, vineyard hut, picking crates, hand cart, small tractor, name stones | 0.05 |
| | 5. Slopes | Oak, birch, young oak, brambles, fallen trunk, ferns, wood pile | 0.3 |
| | 6. Rock | Cut face, ledge, scree, boulders, roots that hang over, rock net | 0.1 |
| | 7. Chapel | Chapel, old oaks, churchyard wall, iron gate, gravestones, wayside cross, bench | 0.05 |
| | 8. Wine grower | House, barn, wine press, barrels, trailer, well, stacked bottles, courtyard wall | 0.05 |
| | 9. Smithy | Smithy, water wheel, mill race, coal heap, anvil, iron bars, cart wheels, lean-to | 0.05 |
| | 10. Viaduct | Viaduct, track bed, railcar, signal, signal box, embankment | 0.05 |
| | 11. Valley | Waterfall, pool, stream, footbridge, village with church, river | 0.05 |
| **Möwenkai** | 12. House walls | Rough plaster, smooth plaster, timber frame, old brick, painted brick, clay tiles, slate, copper, gutters with dirt below | 0.5 |
| | 13. Large walls | Dressed stone, town wall, warehouse brick, sheet steel, glass front, ship's hull, dome | 0.15 |
| | 14. Windows | Sash window, casement, attic window, warehouse window, curtains, blinds, shutters, house door, warehouse gate | in 12 |
| | 15. Shops | Bakery, bookshop, pub, chandlery, hanging signs, awnings, displays, menu board | 0.1 |
| | 16. Ground | Large cobbles, small cobbles, pavement slabs, kerbstone, gutter, drain, manhole cover, patched asphalt | 0.2 |
| | 17. Sea | Waves, quay wall, weed line, foam, stone steps, ladder | 0.2 |
| | 18. Boats | Fishing cutter, yacht, tug, rowing boat, pilot boat, inflatable | 0.05 |
| | 19. Quay | Bollard, ropes, nets, lobster pots, fish crates, buoys, lifebuoy, gulls | 0.05 |
| | 20. Port | Containers, reach stacker, fork lift, pallets, drums, pipes, tank stairs, floodlight | 0.05 |
| | 21. Shipyard | Scaffold, steel plates, propeller, anchor, chain, welding set, keel blocks, workshop trolley | 0.05 |
| | 22. Street | Lamp, bench, bin, bicycle, bicycle rack, letter box, signpost, hydrant, planter | 0.1 |
| | 23. Squares | Market stalls, parasols, café tables, fountain, statue, bunting, advertising column | 0.1 |
| | 24. Green | Lime tree, plane tree, clipped hedge, front garden, climbing roses, window boxes, park railings | 0.2 |
| | 25. Beach | Sand, dune grass, beach chairs, beach huts, boardwalk, groynes, pier railings | 0.1 |
| **All three** | 26. People | Seated spectators, standing spectators, marshals, mechanics, photographers, passers-by | 0.1 |
| | 27. Barriers | Rail, rail end, tyre wall, belt, concrete block, wire fence, fence post | 0.05 |
| | 28. Stands | Grandstand, seats, start gantry, bridge, marshals' post, advertising boards, camera tower, loudspeakers | 0.05 |
| | 29. Service | Race truck, trailer, ambulance, recovery truck, fire engine, course car | 0.05 |
| | 30. Paddock | Van, estate car, small car, scooter, tent, tyre rack, tool chest, generator, cones | 0.05 |

That is 2.1 ms on the Rabenkamm, where 2.1 are left at its worst place, and 2.15 on the Möwenkai, where it is 2.2. Not everything is in sight at any one place, which leaves some room. If it doesn't fit all the same, meadow and street get thinner first. These are budgets and not measurements.

**Step 3, three agents:** the two who join even out colours and bring their track below the limit. One more, who hasn't seen any of it before, reviews the whole change while the owner drives.

**What the PC can carry.** The owner sets no limit to the agents, only the PC does. Measured on 2026-12-30:

| | Needs | There is | So |
|---|---|---|---|
| **An agent by itself** | About 0.2 GB of memory, and 0.3 GB of disk for its working copy and its files | 37 to 41 GB of memory and 83 GB of disk | No limit |
| **Making trees** | 48 of the 55 s that all plants of the first track take, up to 3.9 GB and 3.5 cores on average | 16 threads for all background work, by `tools/simrun` | Only groups 3, 5 and 24 do it, at most two at a time. The others take the finished ones. |
| **Making all else** | The other 7 s together, so a few seconds for a group | The same | With 2 threads each, eight at a time, or four while another thread's races take 8 |
| **Pictures** | 2 s for nine pictures, and 11 s where eight agents take nine each at once | Eight at a time | No limit |
| **Measuring** | The graphics card alone, for 8 s with eight places | One at a time | Each group once or twice, and not after every change |
| **Building the game** | 7.3 GB of disk for each build tree | 83 GB | **The tightest limit:** only the engine and groups 12 and 13 build |

- **By calculation,** 30 groups with 30 builds of 10 s each keep the queue busy for about 20 minutes, or 40 beside another thread's races. So 33 agents fit. Many more would need smaller groups, and then the two who join become the limit.
- **They start in steps, not all at once:** first 12, then the others, as long as builds wait less than a minute, 12 GB of memory and 25 GB of disk are free, and the load stays below 24. Otherwise the rest waits until a group is done.
- **Other threads keep their turn:** all of this runs with the lowest priority, and each build is short.

## 5. Steps

| | Delivers | The owner decides | My estimate |
|---|---|---|---|
| **1. Groundwork and target pictures** | Everything in place for many agents, and six pictures of how it is to look | **Is this the look?** Here a change is cheap. | 1 to 1.5 h |
| **2. All groups side by side** | The 220 assets on both tracks. Groups 26 to 30 begin as soon as the tools are there, without waiting for the owner's answer to the pictures. | | 1 to 1.5 h |
| **3. Tune and review** | Two test versions, "Photo Rabenkamm" and "Photo Möwenkai", each opening on its track at 15:00 | **Drive both** | 1 h |
| **4. Merge** | After the first track, whose review is still to come | **Yes to the merge** | |

- **Where the times come from:** on the first track, one agent took 4 h 47 min from the approved pictures to the finished lap, and 48 min of that for the things at nine places beside it. One after the other, 30 groups of that size would take about 24 h. Waiting for the owner isn't in the estimate.
- **If only half gets done:** groups 1, 2, 3, 5 and 12, 14, 16, 24. They cover most of what one sees from the wheel.

## 6. In and out

**In:** both tracks all the way round, at 15:00 in the dry, at the wheel and from the cameras beside the track.

**Out:** other hours and rain, which nobody has tuned: the new things and surfaces show then too, in the light of High. VR. Walls, road, bumps and houses' places, which stay as they are. People who walk. Houses that one can enter.

## 7. Checks

| Check | The mistake that it finds |
|---|---|
| `tools/looks`, as it is | A number for a scan that changes Low, Medium or High |
| Pictures of the first track before and after step 1 | A new way of building that loses or moves something |
| The build's own refusal, new, a few seconds | A thing on the road, in a wall or before a camera. Tried once with a planted mistake. |
| A unit test in `game/content`, new, under a second | The plants of one track on another after a change of track |
| `--measure` on both tracks, by each group for itself and then for all together | A group over its budget |
| Proofs and `tools/full-checks` | As always, once, within the merge |

## 8. Risks

| Risk | Response |
|---|---|
| **Thirty groups, thirty styles** | The six target pictures, the shared surfaces and one table of measured colours come before step 2. One agent for each track joins everything and sends back what doesn't fit. |
| The town looks like a model with photos glued on | The target pictures show it first. Relief, dirt below sills and gutters, and calmer colours are the answer to that. |
| Vines are the hardest plant, and there is no scan of one | Group 3 shows one row from close by before it plants a hillside |
| Meadows cost more than forest, since one sees far | Blades only near the car, as on the first track, and beyond that the ground in the same colour |
| The processor has to list many plants: up to 2.2 ms on the first track, 0.5 at most on these two today | Larger squares of meadow, and a limit of 2 ms for each track |
| The first track's look still changes, for example in its review | Its colours are in one place, and this branch takes in `photo-track-plan` often |
| So many agents use up the tokens of the owner's plan before they are done | Each group commits what it has, so another can go on from there. The groups under "If only half gets done" start first. |
| Too many small things, and the road is hard to read | Nothing bright or busy behind the braking boards, as in [TOWN-VARIETY.md](TOWN-VARIETY.md) |

**Not measured:** whether 33 agents can really run at the same time, which I only calculated; what any of the new assets costs, other cards, three monitors, twelve cars around one, how long a change of track takes with 100 MB more to read, and flicker, which only the owner can judge.

## 9. Decisions

The owner took all four on 2026-12-30.

| | Question | Decided |
|---|---|---|
| 1 | Is the first track's look right now? | **Yes,** as in 62e8e9a0. Both tracks take over its colours. |
| 2 | May the town's colours become calmer in Photo? | **Yes** |
| 3 | How many agents at once? | **16 or more.** What counts is what the PC can carry. |
| 4 | Are there assets of the owner's own? | **No.** There have to be more assets, all made by ourselves. |

**The six target pictures** of step 1 were approved by the owner on 2026-12-30 ("Sure go ahead", to these four questions): the look of the Möwenkai, the look of the Rabenkamm, fewer trees on the Rabenkamm's ridge in Photo so that one sees the valley, and new things behind the walls of both tracks. With these changes to the pictures: brighter shade in the town, no plain flags that look like race flags, people on the squares, and more varied trees than the pictures have. The road stays as on the first track.

## 10. As built

All 30 groups are done, on the afternoon of 2026-12-30. [FORMATS.md](../tools/photo/FORMATS.md) has the files, and [README.md](../tools/photo/README.md) says how to add a thing.

| | Rabenkamm | Möwenkai | Limit |
|---|---|---|---|
| Places | 78,700 | 23,220 | 200,000 |
| Kinds of shapes | 451 | 478 | 512, raised by the owner that day |
| Sheets | 114 | 109 | 128 |
| Shapes on the disk | 52.8 MB | 38.2 MB | 60 MB, raised by the owner that day |
| Images on the disk | 92.3 MB | 85.3 MB | |

- **The download grows.** Compressed, the Rabenkamm takes about 70 MB, the Möwenkai 50 and the surfaces that both share 57. With the first track's files, the zip for Windows has about 280 MB instead of 106. The owner agreed to that on 2026-12-30, in the one download that everybody gets. More than that needs a new answer.
- **Braking boards** must be as easy to see as at High. `lib/boards.py` finds them in the track, and people, tall grass and meadows keep out of the lines to them. Two on the Rabenkamm are still a little worse, by 6 points at 1175 m because of the lawn on a crest, and by 4 at 4020 m because of the rock. Six on the Möwenkai are worse by about 1.
- **Not done:** the first track gets none of the new barriers, stands, people or vehicles until the owner says so. A small spot at the edge of a stand's roof on the Rabenkamm flickers.
- **At the release,** `website/pages/index.html` still says that Photo is for the first track. The text in [ITCH.md](ITCH.md) is ready, and goes onto the page after the release, with the owner's yes.
