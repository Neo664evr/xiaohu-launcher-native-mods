# What a Radeon's programs have that no other card's have

Everything here is on by itself for AMD's cards and does nothing for any other: `emit::radeon()` is asked first, everywhere. NVIDIA's and Intel's
programs are byte for byte what they are without this file. (To see it again: `crates/xiaohu-native-pack/tests/forms.rs`, once before and once after.)

## Groups, each with a switch
`0`, `off`, `false` or `no` turns one off, `1` and the like on. All but the last are on: they are what Radeons run with in our classic engine. What is
otherwise stands in the word for the kind of card (`amd-64-later-other4`), so the pack is made again with it.

| Switch `XIAOHU_NATIVE_RADEON_...` | What | Where |
|---|---|---|
| `CURES` | Against lost cards and wrong pictures, below | |
| `JOINS` | The pass that starts the probes' rays: values worked out in several branches once, joins inside one another. Without it 2 KB of memory a lane | `emit/bitcode/opt/{place,nests}.rs` |
| `TAILS` | Inside loops, a join entered from the side copied for each way in: fewer registers | `emit/bitcode/opt/tails.rs` |
| `MESH` | A mesh program writes each output in one place: 1 KB of the group's memory for 15 to 30 | `emit/bitcode/mesh_once.rs` |
| `WRAPS` | The check of an address that wraps as one maximum | `emit/bitcode/opt/lean/forms.rs` |
| `WAVES` | RX 9000: waves of 64 lanes for 23 compute programs | `emit/radeon.rs` |
| `OWN` | The probes' light and the mask of the reflections, by hand for a Radeon | `pack/build_radeon.rs` |
| `LONGER` | The converter's where the program by hand is longer in a Radeon's code | `pack/src/radeon.rs` |
| `TEST` (off) | What no Radeon has run: four more programs with rays by the converter, and the light of the frames before by hand | `pack/src/radeon.rs` |

## The cures
- No ray with an infinity or a NaN in it, without a direction, or that ends before it begins, reaches the card: `emit_ray_sound` in `emit/rayquery.rs` for the converter's,
  `shaders/replace/careful_rays.hlsli` for those by hand.
- `3592426e3e9142d8` is always the converter's: by hand its last loop goes on for as long as a ray has candidates.
- The glass and six more pixel programs leave at the kill (`LEAVING` in `emit/mod.rs`, always; three in `emit/radeon.rs`).
- The bounced light (RX 6000) and the rain say that their places in the heap differ between lanes (`emit/radeon.rs`).
- A lane at a loop's limit takes the loop's own way out (`emit/lower/radeon.rs`).
- RX 9000: a scalar read through a root view, which has no end for the card, is held to where a buffer can be (there too).
- An instance left out of a scene for rays has no mask, and none lies flat in the world (`shaders/rays.hlsl` with `RADEON`).
- A walk along a ray by hand ends after 65,536 hits where the title lets it go on for 4,294,967,295 (six programs).

## Around the programs
- `XIAOHU_NATIVE_ANY_CARD=1` lets a Radeon in. `XIAOHU_NATIVE_SMALL_CARD=1` lets one be named with `XIAOHU_NATIVE_ADAPTER` that has less than 2 GB of its own
  beside a real one: for our own tries on the one in a processor, in no player's file.
- NVIDIA's libraries are not looked for with a Radeon, and the places of samplers are not asked for (`render/sampler_places.rs`;
  `XIAOHU_NATIVE_SAMPLER_PLACES=1` asks all the same).
- One inside a processor counts as a card with half the PC's memory, 8 GB at the most.

## In the renderer
What the renderer does otherwise on a Radeon, whatever pack it has. Each has a switch, on by itself: `0` turns it off. All are after our classic engine;
none has been seen on a card with this renderer yet.

| Switch `XIAOHU_NATIVE_RADEON_...` | What | Where |
|---|---|---|
| `KEEPS_HEAPS` | Under Windows: heaps with nothing in them stay, and what showed them goes on showing them until their places are dealt out again. Only as many go back as bring 896 MiB of the card's memory free (short of memory is one below 768), or all but 48 MiB when Windows refused somebody memory lately | `render/space.rs`, `heaps_go` |
| `CABLES` | RX 7000 under Windows: the cables' mesh pipeline without conservative rasterization. Lines far away get a little thinner | `render/pipelines.rs`, `not_conservative` |
| `PLANTS` | RX 7000 under Windows: each draw of the plants a car throws up in the fields waits for those before it | `render/recorder.rs`, `in_turn` |
| `COMPILER_GUARD` | Under Windows: a crash in AMD's compiler in play costs the pipeline and a thread, not the game. The pipeline is left out from then on and tried once more, alone, before the next play. After five such crashes, or when another thread is at one pipeline for two minutes after one, the saves are written, a message says why, and the game ends; what was in hand then is tried alone, too. The driver gets pipelines from the threads for them alone in play, so it is not woken by a program of ours either | `render/parked.rs` |
| `BROKEN_POINTS` | With rays: corners that are no numbers yet, because their file is still loading, lie at one point and not nowhere | `shaders/rays.hlsl`, `corners` |
| `UNBUILT` | Under Windows, with rays: a pass that names a structure the engine has not had built yet is left out, and does not run over the one with nothing in it. A few while a world loads | `render/structures.rs`, `asks_too_early` |
| `GATHERS` | Under Windows, with rays: the two programs that gather light along rays wait for all that was written before them, and what follows waits for them | `render/recorder.rs`, `gathers` |
| `KEPT` | Under Windows, in the first setup: a process of its own has the driver make its files for finished code, and when all is compiled another one has it make all once more, which finds what the driver has not kept (`driver-kept.txt` beside the pipelines; the exit code 0x80000b5e is no crash) | `render/prepare.rs`, `Proof` |

Without a switch: the pass for glass (`cad3ecfdcdcf2a7d`) is left out on every Radeon under Windows (`left_out`), and a program that asks for a ray
structure in a table nobody set gets one with nothing in it, not address nought (`Rays::of_no_table`).

## What was not taken from Classic, and why
- Its program by hand for the light of the frames before (`34fb51b8a0312e82`): a third shorter, but only because it has neither the light leaves borrow
  at night nor the test for whose colour a history holds. With `TEST` there is the base's, in strict floats and with what is no number kept out of
  its pictures; without, the converter's.
- Its translator for fifteen programs that trace rays: up to four tenths shorter, but where that is most it makes up the corners of the triangle a ray
  hit, with a face that looks back along the ray. The programs by hand read the true ones.
- Its translation of the two filters of the lamps' shadows and of the water under lamps (`LONGER` in `pack/src/radeon.rs` says why).
- Fences between the atomics of the console's builder of structures, and limits for its reads by address: no such program runs here, the renderer
  builds structures itself.
- Classic's lists' words in the user data: views come through the root signature here.
