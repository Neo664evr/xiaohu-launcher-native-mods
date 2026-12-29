# What the marks NOTICE#nn in the code stand for

The native engine carries the work of many projects. In its code a project is named by a mark, `NOTICE#nn`, and this page says which
project each mark means. Who made what, under which licence and from which commit is in [NOTICE.md](NOTICE.md) and
[CREDITS.md](CREDITS.md), which are the base's own files, kept word for word.

The base (mark 01) is renamed throughout: its program, crates, folders and switches go by our names. Where a comment says that something is
"Xiaohu Native's" or comes "from Xiaohu Native", it speaks of the base, not of work first done here. What was changed here is in this
repository's history, from the commit that took the base in.

The script that took the sources in (ours alone, not in this package) reads the table below: the last column holds what is looked for, as regular expressions with `;` between
them. The order counts, the longer names stand first.

| Mark | Project | Where, licence | Looked for |
|---|---|---|---|
| 01 | Darner, the base | git.gtahub.st/TrustNo1/Darner, commit 7eff009, GPL-3.0-or-later | (?:https?://)?git\.gtahub\.st/(?:api/v1/repos/)?trustno1/darner;tyr0nsur/darner;trustno1/darner |
| 05 | larp-more-better | GPL-3.0-or-later | larp[- ]more[- ]better |
| 06 | larp-nerr | Nerr/larp-nerr, GPL-3.0-or-later | nerr/larp-nerr;larp-nerr |
| 07 | VIctory and its forks (Marvisak, lobomfz's VIctory-xmem, ToLIManl's VIctory-Hydra) | GPL-3.0-or-later | lobomfz/victory-xmem;tolimanl/victory-hydra;victory-[a-z0-9]+;victory |
| 08 | PengVIn | radicle rad:z2K8fticzSEZb5PF9YDFk2GHY3V3b, GPL-3.0-or-later | pengvin |
| 09 | Coroq | git.gtahub.st/InternalEXE/coroq, GPL-3.0-or-later | coroq |
| 10 | kelvaroq | GPL-3.0-or-later | kelvaroq |
| 11 | tequila | recompdev/tequila, GPL-3.0-or-later | recompdev/tequila;tequila |
| 12 | vodka-rdna | VGLALALA, GPL-3.0 | vodka-rdna |
| 13 | clancy-larp | ka1qux, GPL-3.0-or-later | clancy-larp;clancy |
| 14 | larp-amd | iceboerg00, GPL-3.0-or-later | larp-amd |
| 15 | Menyoo DX12 | joeplenty, MIT | menyoo dx12;menyoo |
| 16 | VI-Patch, by way of VIda | ZiZc3, GPL-3.0-or-later | (?:github\.com/zizc3/)?vi-patch |
| 17 | VI-Ultrawide | outcome, MIT | vi-ultrawide |
| 18 | Whiskey | nerofrizzy, GPL-3.0-or-later | nerofrizzy/whiskey;whiskey |
| 19 | jaxe | MrEikka, GPL-3.0 | jaxe |
| 20 | Meritline | SumoNoir (iamdopamine), MIT | meritline |
| 21 | ImpulseTriggersVI and DriveLab | okone1995, GPL-3.0-or-later; MIT | impulsetriggersvi;drivelab |
| 22 | SAS CNF LARP LAUNCHER | SASKOMANDO, GPL-3.0 | sas cnf larp launcher |
| 23 | Larp Universal Rain Fix | KetcappDev, MIT | (?:https?://github\.com/)?ketcappdev/larp-universal-rain-fix;larp universal rain fix |
| 24 | larp-weather-fix, larp-dilih | sov87, GPL-3.0-or-later | (?:https?://github\.com/)?sov87/larp-weather-fix;larp-weather-fix;larp-dilih |
| 25 | larp-rt-ultra | GPL-3.0 | larp-rt-ultra |
| 26 | funk-larp | funkyraptorzz, GPL-3.0-or-later | funk-larp |
| 27 | NEAT, by clemthohere, on 03 | github.com/clemthohere/NEAT-Xbox-compatibility-layer, GPL-3.0-or-later, with an attribution term (section 7(b)) for some of its files | clemthohere/neat-xbox-compatibility-layer;neat[- ]xbox[- ]compatibility[- ]layer |
| 12 | vodka-rdna's pull requests | VGLALALA, GPL-3.0 | rdna #(?=118) |
| 02 | larp by CNF and LarpCity | larpcity/larp, GPL-3.0-or-later | larpcity/larp;larpcity;larp |
| 03 | Hustler | CoinTosser, git.gtahub.st/skodar/CoinTosser, GPL-3.0-or-later | hustler |
| 04 | Vodka | skuza, git.gtahub.st/skuza/vodka, GPL-3.0-or-later | git\.gtahub\.st/skuza/vodka;https://github\.com/sergeax/vodka;skuza-oss/vodka;vodka |

Of mark 27 there is code in here, of two kinds:

- `render/scribe.rs` and `render/porter.rs` follow two of its files that carry its attribution notice. Its term asks that the notice stays in every
  file its code ends up in: it stands at the head of both, and has to stay there and in [NOTICE.md](NOTICE.md).
- Mends of faults with their tests, in `render/ahead.rs`, `created.rs`, `met.rs`, `sampler_places.rs`, `start.rs`, `files.rs`, `views.rs`, `submit.rs`,
  `structures.rs`, `space.rs` and `recorder.rs`. They come from files that have no such notice, under the GPL as it is; the messages of the commits say
  from which of its commits.

`engine/ray_ahead.rs` has the idea from there and the code from here.

Named in the code as they are, because their licence asks for it or because they are parts with a name and a licence of their own:

- **worldsmith by worldsmithh** and the worldsmith contributors (GPL-3.0-or-later with an additional term, section 7(b)): the trainer is not in
  here, but addresses and checks of a few of the game's script functions are (`script_watch.rs`). This line, the one in the root's
  CREDITS.md and the notice in [NOTICE.md](NOTICE.md) must stay.
- **TrueKeys** by FiveNine (`truekeys/`, GPL-3.0-only): keyboard and mouse. With it in the program, the program as a whole is given out under the
  GNU GPL, version 3 only ([THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md)).
- **fast-bcpack**, **libdeflate** and **Opus** (`third-party/`), and what `Cargo.lock` names.
