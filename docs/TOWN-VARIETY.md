# More variety in the street circuit's town

Status: a plan of 2026-12-29. The owner agreed to all six proposals of section 8 on that day. Steps 1 to 3 are built: after a drive of step 1 the owner still found the street monotonous and asked for areas that really differ, so steps 2 and 3 came at once and went further than planned ("Areas, as built" in section 4).

## Overview

The town of the Möwenkai has 1,149 houses, and no two next to each other are alike. It is monotonous all the same, because **every street is made in the same way**. So more kinds of houses alone won't mend it. The proposal, in the order of what it gains:

1. **Seven quarters, each with a face of its own:** harbour front, climb, old town, fishermen's lane, warehouses, shipyard and seaside promenade. One should know from any single picture where on the lap it was taken.
2. **Breaks in the rows:** squares, side streets, gardens and a view of the water, where today a wall of houses runs for up to 770 m.
3. **Four new kinds of row houses** beside today's three: a town block, a cottage, a seaside villa and a converted warehouse.
4. **Ten single buildings that exist only once,** such as a customs house, a gate over the road, a castle and a ship on the slip.
5. **Some life in the street:** trees in rows, market stalls, bunting, balconies and awnings.

Track, walls, lap times, recordings, lines and opponents stay as they are: all of this is in `moewenkai.scene` and `game/scenery`, which only make the picture. No images are needed, so the download hardly grows.

## 1. Why it looks monotonous

Seen in 23 pictures, one every 150 m of the lap, and counted in the version e5145323.

| | Today | What one sees |
|---|---|---|
| **Kinds** | 3. Of the 426 houses right beside the road, 332 are town houses, 83 warehouses and 11 halls. | The climb, the old town and the way down from Kornmarkt can't be told apart: pictures at 250, 1150 and 1600 m look like the same street. |
| **Dice** | Each house rolls its own colour, roof and height, by the same rules everywhere | Colourful, but equally colourful everywhere. Nothing stands out, since everything does. |
| **Rows** | On the right, houses stand from 112 to 880 m without a planned gap | A corridor. Only Domplatz and the harbour open up. |
| **Height** | 3 floors, one more or less. Warehouses mostly 4. | An even skyline towards each vanishing point |
| **Windows** | One size for each kind, evenly spaced | The same grid on every front |
| **Brick** | Warehouses from 1865 to 2340 m, again at 2540 to 2650 m, and from 2735 to 2960 m | Three parts of the lap in the same red, and the one by the sea is the dullest |
| **Landmarks** | Cathedral, the tower at Rosentor, cranes, lighthouse | Between 1150 and 2250 m there is none at all |
| **Hidden houses** | About 670 stand behind another row, with all windows, shutters and drainpipes | Hardly seen from the road, but they are more than half of the town |

**The room that is left:**

| | Now | Limit |
|---|---|---|
| Slowest view, RTX 3080, 1920x1080, Medium | 1.78 ms by day (from [DAY-NIGHT.md](DAY-NIGHT.md)) | 2.3 ms |
| Slowest view, RTX 2070 | 3.4 ms on 2026-12-28 | 5.5 ms |
| Parts of the track's picture | 1,433 | 3,600 |
| Triangles | 1.17 million, 0.47 of them houses | No fixed limit |

So there is room. The hidden houses also give some back: with only walls, roof and chimney from the third row on, and few windows in the second, I expect to save 100,000 triangles or more. That is an estimate.

## 2. The quarters

Distances are along the lap in m. Colours and shapes belong to a quarter, and dice only vary within it.

| | Where | Character | New there |
|---|---|---|---|
| **1. Harbour front** | 3110 to 90, behind the room for pits | Proud merchants' houses, tall and pale, 4 to 5 floors, one line of eaves | **Customs house** with a clock tower at Zollhaus, a grand hotel, a market hall |
| **2. The climb** | 110 to 860 | Changes on the way up: sailors' pubs in strong colours, then town blocks of 1900 with balconies and bays, then gardens and walls below the castle | **Castle** and a piece of **town wall** above Burgberg, two side streets, a small square with trees |
| **3. Old town** | 870 to 1510 | Narrow, crooked and mostly timbered, in white, ochre and dark brown. No bright blue or green. | **Gate over the road** after Rosentor, **town hall** with arcades and a market square outside the hairpin at Kornmarkt |
| **4. Fishermen's lane** | 1510 to 1865 | Cottages of 1 to 2 floors, going down in steps with the slope, in the bright colours that the old town gives up. Sky and sea above their roofs. | **Pharmacy** with a rounded corner at Apotheke, gardens, nets and boats on land |
| **5. Warehouses** | 1865 to 2262 | Dark brick on the left as today. On the right converted ones, with large windows, steel and glass, and yards between them. | **Grain silo** and a boiler house with a tall **chimney**, two covered bridges between warehouses behind the road |
| **6. Shipyard** | 2262 to 2735 | Open yards instead of more brick: halls with saw-tooth roofs and open gates, stacks of plates | **A ship's hull on the slip**, the largest thing on the lap, beside the corner that has its name |
| **7. Promenade** | 2735 to 3070 | White and pastel seaside villas with verandas and turrets, gardens and trees, in place of the brick | **Pavilion** by the water, bathing huts |

**Rules for all of them:**

- **At most about 150 m without a change:** a gap, a square, a single building or another kind of house.
- **Neighbours belong together.** Two to four houses in a row share a height or a colour, and then one breaks out. That looks built, where today's dice look scattered.
- **The end of each straight gets something to look at:** castle for the climb, cathedral for Rosentor, town hall for Lange Gasse, chimney for the way down, silo and hull for the harbour.
- **Gaps only where they don't help the driver to cheat.** The walls are 1 m high, so a gap on the inside of a corner would let one look across it. Those stay closed.
- **Nothing bright or busy behind the braking boards.**

## 3. What has to be built

| Part | How |
|---|---|
| Quarters | A new section `[quarters]` in the `.scene` file: from, to, side and kind. It sets colours, roofs, heights and how much neighbours have in common. Without it, everything is as today, so other tracks and those of players stay valid. |
| Gaps and squares | Mostly shorter rows in the file. The ground up to 63 m from the road is paved already. Side streets need a row of houses that runs away from the road, which rows can't do today: a small addition. |
| New kinds of houses | Styles 4 to 7 of `[houses]`. Walls, roofs, windows, shutters and signs exist. New are balconies, bays, verandas, large windows, a flat roof and a hipped one. |
| Single buildings | Kinds 8 and up of `[landmarks]`, each a function of its own of about 40 to 100 lines, as lighthouse and crane are |
| Gate over the road | Built like the footbridge, with its feet behind the walls. No car can touch it. |
| Hidden houses | Two simpler versions, by the row they stand in |
| Street | Rows of trees from the trees that exist. Stalls, bunting, huts and boats from boxes and bars, as the lamps are. |

`town.rs` has 715 lines and would double, so it becomes several files first, without changing a single picture.

**Together with [RICHER-LOOKS.md](RICHER-LOOKS.md):** its step 4 gives the houses plaster, tiles and brick, and its step 5 brings vans, props and people. This plan gives the shapes, and those two the surfaces and the life. Shapes should come first, or the materials are fitted twice. Both change `town.rs`, so they can't be built side by side.

**Left out:** vehicles, people with a body, houses that one can enter, new images, bought models, and any change to the road or the walls.

## 4. Steps

Each one ends in a test version. The owner can stop after any of them, and the town is whole each time.

| | Delivers | Gain | Size |
|---|---|---|---|
| **1. Quarters and breaks** | Colours, heights and roofs by quarter, neighbours that belong together, gaps and squares, simpler hidden houses. Only with today's three kinds. | **Highest** | Medium |
| **2. Single buildings** | First gate, castle, town hall and hull, since they stand at the ends of the longest views. Then customs house, silo, chimney, pharmacy, hotel and pavilion. | High | Large, in small parts |
| **3. New kinds of houses** | Seaside villas and cottages first, then town blocks and converted warehouses | High | Medium |
| **4. Street** | Trees in rows, stalls, bunting, huts, boats, balconies with flowers | Medium | Small |
| **5. Lit windows,** only on the owner's word | About one window in four shines warm at night. Step 5 of the plan for day and night has them too. | High at night, none by day | Small |

- **Step 1, as built** on 2026-12-29: `[quarters]` gives a stretch one of eight looks from `game/scenery/src/all/taste.rs`, and `[lanes]` keeps seven gaps open in all rows, with houses at the end and mostly on both sides. The two wide ones in the town are squares with beeches. Cottages, painted warehouses and houses by the sea have gardens and yards between them. The shipyard has a hall where a third brick row was, and the Promenade lost its brick already, with today's town houses in white and pastel. The town has 1,002 houses instead of 1,149, and 379,000 triangles instead of 471,000. The test wants more than 990 houses now.
- **Sight across corners:** a review found that gaps opened the inside of Speicher by 18 m. No small gap is on the inside of a corner now, and a test holds that at Speicher. Compared with the closed rows, one sees at most 12 m further, before Rosentor, Apotheke and Leuchtturm.
- **Cost of step 1** on the RTX 3080 with roadsters: 1.76 ms for the slowest view at 15:00, with 1.74 and 1.76 before, and 1.75 and 1.76 at 18:00, with 1.78 before. Two disturbed rounds are left out. Not measured: other cars, the RTX 2070 and VR.
- **Smaller than planned in step 1:** the climb has no gardens below the castle yet, and the old town begins there already. Dice, and not a rule, limit how long a row goes on without a change.
- **Areas, as built** on 2026-12-29, in place of steps 2 and 3. Nine new kinds of rows (`blocks.rs`, `yards.rs`) and eight new landmarks and a gate (`sights.rs`):
  - **Harbour front:** merchants' houses, and straight ahead a customs house with a dome.
  - **City, 105 to 668:** pubs on the left, then blocks of 1900 with shops, bays, balconies and corner towers, and a park with an iron fence.
  - **Burgberg, 672 to 905:** the old town's wall with towers in place of houses on the right, and a castle on a hill above it.
  - **Old town:** timbered houses as in step 1, a gate over the road at 975, and the town hall straight ahead at Kornmarkt.
  - **Cottages, 1512 to 1860:** behind gardens with white fences where the road is straight.
  - **Port, 1862 to 2262:** containers, cranes, tanks and silos on the left. On the right modern houses of glass and concrete, then painted warehouses. Decision 2 only spoke of converted warehouses, so the new houses need the owner's look.
  - **Shipyard, 2262 to 2650:** halls with roofs like a saw, and a ship in its dock below a crane.
  - **Promenade, 2738 to 3072:** villas with verandas behind hedges, a grand hotel, beach huts, and a pier with a Ferris wheel straight ahead.
  - The town has 914 houses and other things in rows. The test wants more than 900 now, and also that no landmark reaches into a road or the sea. Seen from 2192 to 2220 m, the inside of Speicher is about as closed as with the old rows.
  - **Left out:** pharmacy, market hall, covered bridges, a chimney and boats on land.
- **If only one step gets done,** take the first. It answers the complaint most directly.
- **Step 1 begins with one quarter,** the fishermen's lane, because it is short and lies between two others. If it doesn't stand out clearly from its neighbours in the pictures, the idea is wrong, and little is lost.

## 5. Limits and checks

| Check | What it finds | New? |
|---|---|---|
| The test of `game/scenery` that houses stand clear | New buildings on the road, in the sea or in each other, and rows or landmarks without room | Extended to new kinds. **It also wants more than 1,140 houses, which gaps make impossible:** see decision 5. |
| The tests of `game/scenery` and `game/spectator` for cameras | A camera beside the track that loses the car. They know walls and ground, but not buildings that reach over the road, so gate and bridges also need a look at the pictures. | No |
| A scene with mistakes in it | A wrong row in `[quarters]` that is taken silently | A few more lines |
| `tools/looks` | Anything that looks different by accident. Six pictures of the town change, once for each merge. | The gate and the promenade take the place of two old ones, so the repository doesn't grow faster |
| `--measure` with each car, by hand before a merge | A view over its limit. My aim is at most 2.0 ms on the RTX 3080, so that materials and props still have room. | No |
| Time to load the track | It took 0.54 s on 2026-12-28, of 1.5 allowed | No |

Nothing of this adds noticeable time to `ci.sh` or `game/check.sh`.

I would also draw the 23 pictures round the lap again after each step and lay them beside today's, which are in `~/.cache/trailbrake/town-variety/lap-today.jpg`. That is a look, not a check.

## 6. Risks

| Risk | Response |
|---|---|
| Quarters look like a theme park, each in its costume | Quarters blend over 30 to 50 m, and brick and red roofs appear in all of them |
| Gaps let more sun onto the road, and stripes of light hide a braking point | No new lane or square in the last 100 m before a corner. Small gaps between two houses can be there, but not on the inside. The owner drives it at 15:00 and at 18:00. |
| Gaps show that the town ends behind the third row | Each gap ends at something: a house across, trees, or the water |
| The gate hides the cathedral, or the road behind it | Its opening is wider than the road, and frames the cathedral. If the first pictures say no, it stands beside the road as the tower does today. |
| Large single buildings throw long shadows in the evening, which already is the dearest hour here | Measured at 18:00 too. The castle stands where its shadow falls on roofs. |
| Shapes without material still look like paper from close by | Known. That is step 4 of the plan for a richer picture. |

**Not measured:** what any of this costs. All numbers of section 1 are of today's town, and those of the graphics cards come from the plans before. VR, a Mac and the RTX 2070 have to be looked at as before.

## 7. What it doesn't solve

- **The road itself looks the same everywhere:** the same concrete wall with a blue band, the same grey asphalt. Cobbles are in the plan for a richer picture. Different walls in the old town, such as stone, would be a small addition if the owner wants it.
- **The quay stays open on the right,** since pits may come there one day.

## 8. Decisions

The owner took all six on 2026-12-29, as proposed.

| | Question | Proposal | Instead |
|---|---|---|---|
| 1 | **What comes first, shapes or materials?** | **Shapes, this plan.** Plaster on 332 similar houses would still be monotonous. | Step 4 of the plan for a richer picture first |
| 2 | **May there be anything modern?** On 2026-12-27 the owner chose an old harbour town. | **Only converted warehouses on one side of the straight before Speicher.** Glass and steel make the strongest contrast to brick, and real old harbours have them. | Strictly old. Painted and plastered warehouses there instead. |
| 3 | **Does the Promenade lose its brick?** | **Yes, white seaside villas.** It becomes the brightest part of the lap, after the darkest. | Brick stays, with gaps and other colours |
| 4 | **A gate over the road at Rosentor?** | **Yes.** One drives through a landmark, and the corner gets what its name promises. | The tower beside the road stays |
| 5 | **May the town have fewer houses?** A test wants more than 1,140, so that none disappears unnoticed. | **Yes.** After step 1 the test gets the new number, counted then, and is just as strict. | Houses that make room for gaps are added elsewhere |
| 6 | **Lit windows?** | **Yes, at the end,** as they cost little while the windows are being worked on anyway | They wait for the plan for day and night |
