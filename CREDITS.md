# Credits

Xiaohu builds on other people's work. Thank you to:

- **VIctory** (trustno1-coder/VIctory-NVIDIA): the original project everything started from.
- **larp** (larpcity/larp): the v3 base, its shader fixes, many later fixes and speed-ups, and the Intel Arc fixes.
- **vicebridge**: finding that a waiting queue pass should stop and release its locks at the in-flight list limit.
- **Heatwave** (GPL-3.0-or-later): the idea of leaving the render-target flag off 3D alias-pool volumes where it costs extra memory. The code here is our own.
- **Bionov** (via larp): the idea of fading reflections by the whole frame number instead of its low three bits.
- **PandaChanMan** (via larp): finding why distant street lamps sampled cube-array light profiles as 2D arrays.
- **r3d** (via larp): why lights past the sixteenth of a tile made dark boxes on night roads, and where the game keeps that limit.
- **zeldapkmn** and **MarkPorohnja** (via larp, GPL-3.0-or-later): room for the texels of full-size reflections in two of the
  reflection programs; the other three are from Coroq (below).
- **SousaTrashBin's fork** and **VGLALALA** (via larp, GPL-3.0-or-later): why some Radeon cards hang while the world loads with
  ray tracing, and leaving those dispatches out. The code is written anew.
- **PANDIK's fork** (via larp): reading the game's files past Windows' file cache on PCs with little memory.
- **Clancy** (GPL-3.0-or-later), after the Kelvaroq contributors, and **Darner** (GPL-3.0-or-later): what stops Radeon cards with ray
  tracing: updates of top-level structures, too many builds side by side on the RX 6000, the traced light's first gather without a
  wait round it, and memory given back while a list not yet submitted may name it.
- **mandy** (Leonida, GPL-3.0): ray tracing's memory left mapped on a Radeon (seen on an RX 9060 XT).
- **Darner** (TrustNo1/Darner, tyr0nsur/Darner) and **VI-Patch** by ZiZc3: the weather fix; the find that the game
  frees a program a frame still draws with; Darner also that the light
  grid's edges go by the count of tiles and not by the picture's size.
- **vodka** (skuza-oss/vodka): ideas for performance; the find that the screen pass of the ray-traced local shadows
  judges a tile as a whole (the rule for it in `crates/xiaohu-shader/src/emit/by_hash/whole.rs`); and (with frizzynero,
  via larp) the sun-shadow tile material-flag 4-bit mask fix.
- **VIctory-Intel-Arc** (MRSEEO/VIctory-Intel-Arc): ideas for Intel Arc support.
- **larp-amd** (iceboerg00/larp-amd): ideas for AMD support.
- **conewaffler** and **vanya890** (larp pull request 6596), **soothad**, **Neutralepflaume** and **JonasGMorsch** (via vodka and
  VGLALALA's vodka-rdna, all GPL-3.0-or-later): what the light probes' ray program costs a Radeon, and making the values its
  branches share once (`crates/xiaohu-shader/src/emit/bitcode/opt/place.rs`: after their pass, changed for our optimiser).
- **ButterCream** (GPL-3.0-or-later), with an RX 6700 XT at hand: that a Radeon stops at 3840x2160 with the interface in the
  picture's own plane; a run there of compiles left to guarded threads; and why falling rain has
  green and blue streaks on Radeon cards.
- **Clancy** (GPL-3.0-or-later) and **ButterCream**: that car lamps sparkle on Radeon cards with the depth pass of their glass.
- **PengVIn** and **ButterCream** (GPL-3.0-or-later): that a small volume need not be cleared, and that clearing it blackens the
  smoke of explosions on an RX 6700 XT.
- **KittenSX** (engine GPL-3.0-or-later, driver patch MIT): rays that start or go nowhere real are not given to the card.
- **Clancy** (GPL-3.0-or-later), after the Kelvaroq contributors, and **Darner** (GPL-3.0-or-later): what stops Radeon cards with ray
  tracing: updates of top-level structures, too many builds side by side on the RX 6000, the traced light's first gather without a
  wait round it or an end to its last loop, and memory given back while a list not yet submitted may name it.
- **mandy** (Leonida, GPL-3.0): ray tracing's memory left mapped on a Radeon (seen on an RX 9060 XT), the times of 24 programs on
  an RX 9070 in waves of 64 and 32 lanes, a sixth program that leaves at the kill, and joins put inside one another for AMD's compiler, with its test of tangled programs
  (`crates/xiaohu-shader/src/emit/bitcode/opt/nests.rs`).
- **advantyx** (VIctyx, GPL-3.0-or-later): copying shared tails in loops for Radeon cards, with its tests and what it gained on an
  RX 7900 XTX (`crates/xiaohu-shader/src/emit/bitcode/opt/tails.rs`); the idea is **Edynu**'s (larp-amd-rdna, GPL-3.0).
- **cokko22** (Heatwave, GPL-3.0-or-later): that a mesh program which writes each output once needs far less group memory on a
  Radeon; and **gamingwithhomie** (larp pull request 1447, GPL-3.0-or-later): the pass that does it, with its tests
  (`crates/xiaohu-shader/src/emit/bitcode/mesh_once.rs`).
- **vodka-rdna** once more (VGLALALA, Zalthor; GPL-3.0): for the light probes' programs `2dc364df`, `940c2635` and `34fb51b8` and
  the material masks `f0c91b4d` in their `radeon/` builds, which work can be left out: a probe that faces away or lies too far
  off, the light through leaves where none gets through, the last frame's light and the occlusion where no history counts, the
  colour of the mirror image where a ray is sent anyway, tangents nobody asks for. The programs are our own.
- **vodka-rdna** (VGLALALA, GPL-3.0): the finds that Radeon cards gain by their own float operations with the NaN rules kept, and
  that cards before the RX 9000 are better served by FSR 3.1. The code for both is our own.
- **VCRR** (GPL-3.0-or-later): the finds that an NVIDIA card reads a raw view of the heap slower than one of a table, and runs a read of
  sixteen bytes as four where it does not name their alignment. The code for both (`apps/xiaohu/build_support/wide_loads.rs`) is our own.
- **JustCity** (JustNowaa/JustCity): ideas from comparing builds.
- **foxhound**: ideas from comparing builds.
- **Coroq** (InternalEXE/coroq, GPL-3.0-or-later): ideas for timers, memory, controllers, start and window handling, and places
  it found in the game. Its finds in the game's shaders came to us by way of larp: waits that half a wave can jump over, the
  lamps' shadows, the place of a ray's record, the history of bounced light at Low, and three of the reflection programs. The code for them here is our own, but for the march through fog, air and clouds
  (`shaders/replace-candidates/fog_march.hlsli`): taken over from it and changed, copyright (C) 2026 the Coroq
  contributors. Also the find why glass is black from under water, the eight bytes that mend it, and
  the finds that the game prepares its scene for rays with ray tracing off too and has a form without, that two of
  its threads can free the same asset, and that the thread which brings the world in falls behind with few cores.
- **larp-more-better** (GPL-3.0): the finds that the game counts a save's wait for memory in frames, and that its memory
  for materials can run out. The code for both here is our own.
- **vi-ultrawide** (outcome/vi-ultrawide): the ultrawide HUD idea.
- **Larp More Better** (larp-more-better, GPL-3.0-or-later): four faults of the game it mends and the places it found
  for them (a pool without room, the brightness while the phone is opened, loading screens without a limit, prompts
  on the handbrake key). The code for them here is our own. Also the find that a part of a thing that is gone is still
  asked for.
- **geanpn** (larp-more-better's pull request 120, GPL-3.0-or-later), by way of **Golden Hour** and **RYUKI**: the find that
  the game widens what it loads and draws at each pull of the trigger, and where. The code for it here is our own.
- **PengVIn** (GPL-3.0-or-later): the finds that a vehicle's list of places outgrows the room the game reads it into during
  a pause, that a search for a thing that is gone never ends, and that a page of the menus keeps an animation of
  another screen. The code for them here is our own. The arithmetic that keeps distant lights from flashing before an
  upscaler (`main_steady` in `crates/xiaohu-gpu/src/upscale_sanitize.rs`) is taken over from it. Also the finds that the
  area for near things swings with the camera still, that a phone photo is copied before its flash is gone and that the
  light cache is not cleared after a change of the settings (`apps/xiaohu/src/title_looks`, our own code), and that the game ends when more jobs wait than it has room for.
- **larp-club-sandwich** (ZakME/larp-club-sandwich, GPL-3.0-or-later): what the game leaves out of ray-traced reflections. The
  places and bytes in `apps/xiaohu/src/reflected.rs` (lamps, wheels, people, houses, cranes) are taken over from it.
- **Darner** (GPL-3.0-or-later), by way of **Tequila** (GPL-3.0-or-later): the finds that the game loads textures for the smaller
  picture an upscaler starts from and has a factor for it that nothing uses, and that it holds finer ones back above a speed, with
  the two places (`apps/xiaohu/src/screen_textures.rs`, from `engine/finer.rs`). What gives the memory back is our own.
- **lmb-sun-shadow-fix** by **Peacerabbit** (GPL-3.0-or-later), by way of **Tequila**: where the game keeps the sizes of its shadow
  maps, halves the sun's, splits their reach and ranks the lamps, and the values for the last two. `apps/xiaohu/src/sharp_shadows.rs`
  is adapted from it and changed: other sizes, by the card and for every quality, and a way back where memory is short.
- **Beer** (0.15.5, GPL-3.0-or-later): how the light of the probes stays calm on smooth metal and under a moving camera without
  leaving trails or old light. The rule, its numbers and several of its functions are taken over from its program for
  `34fb51b8a0312e82` and changed (`shaders/replace/gi_hold.hlsli`). Also the find that the game's hair colours can be
  written over before they are read is one we share; the code for that here is our own.
  And the idea of a slider for the game's color tint, with the place where the game takes it; the code here is our own.
- **Clancy** (ka1qux/clancy-larp, GPL-3.0-or-later): the find that a thread waiting for its turn in a queue of the game's keeps its
  processor from the thread it waits for, and that recording jobs without a place in their ring are left out. The code
  for both here is our own. Also that on a full card the driver takes long over the small heaps that copies are packed into,
  and that a few can stand ready (`crates/xiaohu-gpu/src/copyheaps.rs`, written for our own allocator).
- **Kelvaroq-Resurrectum** (GPL-3.0-or-later): the find that the game asks whether no model is loaded.
- **mythical-larp** and **VIne-xmem**, by way of PengVIn and **Suspect** (DKSus17/Suspect), GPL-3.0-or-later: the find that
  the game reads the bounds of interiors that are not made yet.
- **Redemption Editor** (rossignolli/redemption-editor, GPL-3.0): the replay editor that the camera suite (`camera-suite`) is
  made from. Its own notices and its source are in that folder.
- **GTA6 Director** (MIT, Copyright (c) 2026 Marayco): how the look of a person is built once more as a whole: the order of
  the calls and the game's four routines that go with it. The code for it here is our own.
- **Darner** and **Coroq** once more: which small functions the game asks how full its streets are. The code in
  `apps/xiaohu/src/streets.rs` is our own and goes another way. Darner also: that the pool of the things of the world
  that are there in full can run empty, and which one it is (`apps/xiaohu/src/object_room.rs`); and that AMD's frame
  generation wants each place's depth as the camera before saw it, and the shadow under a car the car's motion, or it draws
  both once more on the road: the way to tell and the limits in `crates/xiaohu-gpu/src/fsrfg/earlier.hlsl` are Darner's
  (GPL-3.0-or-later), written anew here. And from Darner that a request can be emptied while the game works on it, and that
  a list of loading work goes on behind its end, and that a pad can hold a button for good (`Stuck` in
  `crates/xiaohu-hle/src/modules/gameinput/generic.rs`, our own code); from **Larp More Better** that a save's patience is counted in frames
  (`apps/xiaohu/src/title_ends/late_lists.rs`, the code is our own).
- **Mandy** (GPL-3.0-or-later): the find, made with AMD's own library, that its frame generation makes a worse frame from a
  picture in a texture that shaders may write (`crates/xiaohu-gpu/src/fsrfg.rs`, `plain_picture`; the code is our own).
- **Tequila** (recompdev/tequila), **Beer** (readmet3xt-lab/Beer-by-Foxhound) and **Larp More Better** once more, all
  GPL-3.0-or-later: the idea of giving DLSS Ray Reconstruction the rays of the reflections as they are, and how far they went.
  **NEAT** (clemthohere/NEAT-Xbox-compatibility-layer, GPL-3.0-or-later): that the reflecting colour of skin and hair is read
  in another way for it. **Beer** 0.15.5 again, whose players found it: that single rays which meet a lamp on wet asphalt stay
  as jumping points unless they are held to those around them, that a reflection on a rough surface is best told to lie on it,
  and that the G-buffer it reads needs memory no other target shares. The code for all of it here is our own and goes another
  way.
- Mark Jarzynski and Marc Olano, "Hash Functions for GPU Rendering" (Journal of Computer Graphics Techniques, 2020): the hash
  `pcg3d` in `crates/xiaohu-gpu/src/refl_calm/raw.hlsl`.
- **Beer** (Beer-XOF/Beer, v0.15.5, GPL-3.0-or-later): crash log caller bytes and 12-row raw stack dump on jumps to unreadable addresses (`crates/xiaohu-loader/src/crash.rs`, rewritten here without heap allocation).
- **Beer** (Beer-XOF/Beer, v0.15.5, GPL-3.0-or-later): first-person recovery after putting binoculars away (`Views`/`Shown` optical-view check in `crates/xiaohu-hle/src/firstperson.rs` and `apps/xiaohu/src/hooks.rs`).
- **Beer** (Beer-XOF/Beer, v0.15.5-0.15.6, GPL-3.0-or-later): gameplay-only watcher for Direct3D 12 background shader threads (`NtGetNextThread`, `BELOW_NORMAL`, EcoQoS, soft 2-LP CPU sets in `crates/xiaohu-gpu/src/d3dbg.rs`).
- **larp** once more, and **vodka**, from which larp has part of it (GPL-3.0): the ray-traced lamp shadows above low. The
  light above the class in the byte of their atlas, the places for it in two translated programs, the mean of nine values
  and the tenth for a pixel at rest (`shaders/replace/linear_shadow_atlas.hlsli`, `emit/by_hash/shadow_atlas.rs`). That
  they are builds beside the title's own, and the choice between them, is ours.
- **larp** (GPL-3.0-or-later) again: that on an NVIDIA card a copy or an indirect fetch does not wait behind a barrier that
  names no access, the rule for it and the test on a card (`crates/xiaohu-gpu/src/barriers.rs`, `full_ahead_of_copies_for`).
- **Tequila** (recompdev/tequila, v0.7.2, GPL-3.0-or-later): the two mesh programs of the ground cover, which work out both
  frames' wind in one go and share what the lanes of a wave load (`shaders/replace/ground_plants.hlsli`), and the two for
  things on bones, which ask for all they can at a time (`shaders/replace/boned_things.hlsli`), adapted to our bindings
  and to the title's own rounding of halves. It and **mandy** (GPL-3.0) also showed on several cards that
  sending all of a mesh program's halves two in a number pays, not only where another group fits (`XIAOHU_PAIR_PACK=all`,
  our own code).
- **KittenSX** (GPL-3.0-or-later): the find that a Toolhelp list of the PC's threads costs thousands of page faults a look
  (`crates/xiaohu-core/src/own_threads.rs`, our own code), and that Windows tells how much of a game's
  memory it has moved off the card, which may cost a stop when it comes back (`crates/xiaohu-gpu/src/moved_out.rs`, our own code).
- **vodka** and **vodka-continued**, by way of **Beddie** (GPL-3.0-or-later): that a thread waiting for a new upload heap can go on
  with room that comes back meanwhile (`XIAOHU_HEAP_ROOM_WAKES` in `crates/xiaohu-gpu/src/heaps.rs`, our own code).
- **Darner**, by way of **Beddie** (GPL-3.0-or-later): that the memory is looked at before a driver is asked to compile, and that
  no thread of the game waits longer than 200 ms for it (`crates/xiaohu-gpu/src/pipeline/compile_room.rs`, our own code).
- **Darner** and **Tequila** once more: that a wait for a pipeline ends when its compile does not (`XIAOHU_PIPELINE_WAIT_MOST_S` in
  `crates/xiaohu-gpu/src/pipeline/make.rs`, our own code).
- **Darner** (TrustNo1/Darner) and **Tequila** (recompdev/tequila, 0.8.1), GPL-3.0-or-later: the trophies. From Darner, by way of
  Tequila: the list of their names and what they are won for, in eleven languages, which are worth most and which stay hidden
  (`locales/*.json`, `trophy.*`), the one function of the game that takes a new count, where the number and the percentage
  lie, and that what comes in the first minute is what a save had already (`crates/xiaohu-hle/src/trophies.rs`). From Tequila the
  idea of a page in the launcher with a notice one can place. The code, the cup and the sound here are our own.
- **VCRR** (sh4rron/vcrr, GPL-3.0-or-later): the longest free run of a full streamed buffer is remembered (`FreeUnits` in
  `crates/xiaohu-gpu/src/pieces.rs`, after its code), and that a menu needs no more than 125 pictures a second
  (`crates/xiaohu-gpu/src/loading_rest.rs`, our own code); that the old render targets have to go before the new ones are made
  (`XIAOHU_POOL_GO_FIRST` in `crates/xiaohu-gpu/src/host.rs`, our own code); that Windows' energy saver can hold a processor back
  with the PC plugged in, and which question tells it (`Get-EffectivePowerMode` in `scripts/launch-checks.ps1`, our own code).
- NVIDIA DLSS, frame generation, Reflex and Streamline; AMD FSR; Intel XeSS: upscaling and frame generation.
- Tracy and PresentMon: measuring frame times.

## Xiaohu Native (`native/`)

The second engine is taken over from **Darner** (TrustNo1/Darner, commit 7eff009, GPL-3.0-or-later), renamed and changed here. It is Darner's
form of **Hustler** by CoinTosser (GPL-3.0-or-later), which stands on **larp** by CNF and LarpCity (GPL-3.0-or-later). Everybody they
name is named in `native/NOTICE.md` and `native/CREDITS.md`, their own pages word for word; `native/NOTICE-KEYS.md` says which project a mark
`NOTICE#nn` in the code means. Among them:

- **worldsmith by worldsmithh** and the worldsmith contributors (GPL-3.0-or-later, with the term that this credit stays): the addresses and checks of the game's
  script functions that `script_watch.rs` calls. The trainer itself is not in here.
- **TrueKeys** by FiveNine (GPL-3.0-only), with button and key pictures by **Kenney** (CC0): keyboard and mouse. TrueKeys is part of the finished
  Native programs, so those are given out under the **GNU GPL, version 3 only** (`native/PROGRAM-LICENSE.txt`).
- **Vodka** by skuza, **vodka-rdna** (VGLALALA), **larp-more-better**, **PengVIn**, **Coroq**, **kelvaroq**, **tequila** (recompdev),
  **clancy-larp** (ka1qux), **larp-amd** (iceboerg00), **larp-nerr**, **larp-rt-ultra**, **larp-weather-fix** (sov87), **funk-larp**, **Whiskey**
  (nerofrizzy), **jaxe** (MrEikka), **VIctory** and its forks, **SAS CNF LARP LAUNCHER** (SASKOMANDO), **ImpulseTriggersVI** (okone1995),
  **VI-Patch** (ZiZc3), all under the GPL version 3; **VI-Ultrawide** (outcome), **Meritline** (SumoNoir), **DriveLab** and **Larp Universal Rain Fix**
  (KetcappDev), under the MIT licence. The multiplayer and the weapon list after **Menyoo DX12** (joeplenty, MIT) are not in here.
- **z3r0's port** by GamingRipperDoc (GPL-3.0-or-later), by way of larp (gamingwithhomie): no library for
  upscaling is called on a card that is gone.
- **NEAT by clemthohere - https://github.com/clemthohere/NEAT-Xbox-compatibility-layer** (GPL-3.0-or-later, with
  the term that this line stays), which stands on Hustler too: the second thread that makes the driver's calls and the one that carries big buffers
  (`render/scribe.rs`, `render/porter.rs`) follow two of its files; mends of eleven faults of the memory, the lists, the textures and the kept
  pipelines, most of them with its code and its tests (branch `claude/bug-check`; the messages of the commits say which); and the idea of fetching
  ahead what rays can hit. For PCs with two graphics cards only the fault is from there, the code is ours.
- **Tequila** (recompdev/tequila, 0.8.1, recompdev and contributors, GPL-3.0-or-later) further: that the interface has a picture
  of its own at 3840x2160 too; and, written anew here, the exact waits between two commands, one wait between two lists, one
  change of a texture's layout in place of several, rows read back by address, the rings for particles and the waits of the
  exposure.
- **fast-bcpack** (Sergey Aksenov, MIT or Apache-2.0), **libdeflate** (Eric Biggers, MIT), **Opus** (Xiph.Org and others, BSD) and **mimalloc**
  (Microsoft, MIT); **opus-pure** (Stephen Berry and restsend.com, BSD); **addrlib**, **FidelityFX CAS** and **RCAS** (AMD, MIT); **Image
  Scaling** (NVIDIA, MIT); the instruction tables of **ACO** in Mesa (Valve, MIT); **FFmpeg**'s reading of the console's sound format (LGPL 2.1 or
  later, used here under the GPL); Microsoft's **silicon-rans** and the BC2 work of the **Xbox2Windows** contributors (MIT). Their licences word for
  word are in `native/THIRD-PARTY-NOTICES.md`.

And to every tester who sent logs and reports.
