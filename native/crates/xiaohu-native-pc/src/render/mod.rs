//! The renderer: what draws the game's frame (`docs/PC_RENDER.md`).
//!
//! The engine's own graphics functions are replaced as a whole: what they would have written as console commands is read from the
//! engine's state and recorded into D3D12 command lists of ours. No console command, table or descriptor is made or read on the way.
//!
//! * [`desc`]: a pipeline as the engine describes it (programs by hash, fixed-function state).
//! * [`plan`]: what a pipeline of ours wants set before a draw or dispatch, in root parameter order.
//! * [`pack`]: the finished PC programs and their binding data ([`bindings`]). [`rootsig`]: a pipeline's root signature and its plan, made
//!   of that data. [`pipelines`]: all of it for a description, and the pipeline state from a thread of its own ([`values`] and [`joined`]: which
//!   programs fit each other; [`formats`]: the engine's formats as the card has them). [`programs`]: the engine's pipeline objects.
//! * [`card`]: which card, and its device. [`space`]: the title's memory on the card, [`buffers`]: what the engine puts into it. [`textures`], [`targets`], [`views`]: what is
//!   drawn into and read from. [`files`]: the textures of the game's files. [`rays`]: the structures rays are traced through.
//! * [`device`]: what the engine takes for the console's device; [`objects`], [`resources`], [`samplers`]: what that gives it; [`sizes`], [`pace`],
//!   [`met`]: what it answers and hears.
//! * [`engine`]: what is read of the engine's state. [`recorder`]: draws, dispatches, clears, copies and queries, made of it; [`layouts`]: the
//!   barriers between them, [`waits`]: what those wait for. [`submit`]: the lists on the card's queues. [`present`]: the end of a frame. [`screen`]: the window.
//! * [`neural`]: NVIDIA's neural rendering on the finished picture, under the interface.
//! * [`dlss`]: NVIDIA's upscaler in the place of the engine's. [`generate`], [`dlssg`]: pictures between the engine's frames.
//! * [`hooks`]: the engine's functions that all this takes the place of, [`on256`]: numbers changed in others; [`start`]: how it gets there. [`sheet`]: what is in our textures,
//!   [`listing`]: what was drawn, [`figures`]: what the player's panel shows of it, [`crash`]: what the card was at when it stopped, [`driver`]: what the driver does about pipelines,
//!   [`broken`]: those its compiler crashes on.
mod ahead;
mod alike;
mod antilag;
mod asked;
mod arch;
pub mod bindings;
mod broken;
pub(crate) mod buffers;
mod cached;
mod carry;
pub(crate) mod canvas;
mod card;
pub(crate) mod clock;
pub(crate) mod compiled;
mod crash;
pub(crate) mod crawl;
pub(crate) use crash::after_loss as watch_the_card;
pub(crate) mod cvv;
mod driver;
mod driver_profile;
pub(crate) mod created;
pub mod desc;
pub(crate) mod dlss;
pub(crate) mod neural;
mod dlssg;
mod many;
mod nvidia_files;
mod device;
pub mod formats;
pub mod joined;
pub mod pack;
pub mod pipelines;
pub mod plan;
pub(crate) mod pool;
pub mod rootsig;
mod rings;
pub(crate) mod rr;
pub mod values;
pub(crate) mod decode;
mod ends;
mod even;
pub(crate) mod engine;
mod fast;
mod fg_times;
mod field;
pub(crate) mod figures;
mod filling;
mod finished;
pub mod generate;
mod given_back;
mod guard;
pub(crate) mod files;
pub(crate) mod host_cache;
mod files_card;
mod files_tiles;
pub mod frames;
pub(crate) mod fsr;
pub(crate) mod handles;
pub(crate) mod hdr;
mod hooks;
pub(crate) mod kept;
pub(crate) mod labels;
pub(crate) mod laid;
mod lead;
mod lend;
pub(crate) mod light;
mod layouts;
pub(crate) mod libraries;
pub(crate) mod limit;
pub(crate) mod mapper;
mod meanwhile;
mod met;
mod ngx_memory;
mod nvidia;
mod objects;
mod on256;
mod orderly;
pub(crate) mod idle;
mod mvfg;
pub(crate) mod outputrate;
mod pace;
mod passes;
pub mod pictures;
mod porter;
mod present;
mod listing;
mod looks;
mod room_left;
mod screen;
mod scribe;
pub(crate) mod sharpen;
mod sheet;
pub(crate) mod places;
mod prepare;
pub(crate) mod refresh;
pub(crate) mod programs;
pub(crate) mod promise;
pub(crate) mod rays;
pub(crate) mod read_back;
mod record;
pub(crate) use record::{crashes as record_crash, ends as record_ends, ends_by_itself as record_ends_itself, ends_here as record_ends_here, flush as record_flush, settings as record_settings};
pub(crate) mod recorder;
mod rectangles;
pub(crate) mod reflex;
pub(crate) mod records;
pub(crate) mod renewed;
pub(crate) mod resources;
mod sampler_places;
pub(crate) mod samplers;
mod sizes;
pub(crate) mod slow;
pub(crate) mod smooth;
pub(crate) mod space;
mod stale;
mod start;
mod stock;
mod strangers;
pub(crate) mod strayed;
pub(crate) mod streamline;
mod stretch;
mod unseen;
pub(crate) mod submit;
pub(crate) mod targets;
pub(crate) mod textures;
pub mod upscaler;
mod tokens;
mod trial;
mod usual;
mod tick;
mod turns;
pub(crate) mod views;
pub(crate) mod warp;
pub(crate) mod xess;
mod waits;
mod work;
pub(crate) mod hold;
mod world_icons;
#[cfg(test)]
pub(crate) mod testgpu;
#[cfg(test)]
mod barriers_cost;
#[cfg(test)]
mod indirect_cost;

pub(crate) use broken::nothing_in_hand;
pub(crate) use files::Landing;
pub use prepare::{compile_everything, only_compiles};
pub use start::{Places, install};

/// Makes the device this renderer draws with. An error says what the PC's cards lack. Call once, before anything else asks for a device.
pub fn card() -> Result<(), String> {
    card::make().map_err(|e| format!("PC renderer: {e}"))
}

/// The maker of the card that will draw and the megabytes it has, before it is made.
pub(crate) fn first_card() -> Option<(u32, u64)> {
    card::first()
}

pub(crate) use upscaler::Lack;

/// See [`upscaler::lacks`].
pub(crate) fn lacks_dlss() -> Option<(Lack, String)> {
    upscaler::lacks()
}

/// See [`crash::is_after_loss`].
pub(crate) fn lost_lately() -> bool {
    crash::is_after_loss()
}

/// The player's card: so many-th of [`cards`], from 1 (none: Windows' choice). Before [`card`].
pub(crate) fn choose_card(which: Option<usize>) {
    card::choose(which);
}

pub(crate) use canvas::{meant_for, stretches};
pub(crate) use prepare::{ANEW, begins_again, set_threads as set_compile_threads};

/// How far the engine's bars above and below its scenes are in is known from here on.
///
/// # Safety
/// The program of this build is mapped at `base`, for good.
pub unsafe fn watch_scene_bars(base: usize) {
    // SAFETY: the caller's.
    unsafe { canvas::install(base) }
}

/// The names of the PC's graphics cards, in the order the setting `adapter` counts them: `#1` is the first.
pub fn cards() -> Vec<String> {
    card::names()
}

/// Wants pictures of everything this renderer draws into, at the end of the next frame: files whose names begin with `path`.
pub fn contact_sheet(path: &std::path::Path) {
    sheet::ask(path);
}

/// How many of the engine's pipelines are asked for and not made yet.
pub fn pipelines_waiting() -> u64 {
    hooks::pipelines_waiting()
}

/// Whether pipelines nobody wants any more stay ([`pipelines::all_stay`]).
pub(crate) fn pipelines_stay(on: bool) {
    pipelines::all_stay(on);
}

/// Whether pipelines are being made, or the driver's own threads work on some.
pub(crate) fn compiles() -> bool {
    /// Milliseconds in a second that are nothing (`driver::quiet` has the same measure).
    const NOTHING: f64 = 20.0;
    pipelines_waiting() > 0 || driver::lately() > NOTHING
}

/// How many bytes of the card's memory are in pictures that the engine gave up and that are not gone yet.
pub(crate) fn pictures_given_up() -> u64 {
    hooks::pictures_given_up()
}

/// How far the card has come with what it was given, for a game that stands still.
pub(crate) fn how_far() -> String {
    hooks::how_far().unwrap_or_else(|| "the card has been given nothing".into())
}

/// The PC is a Steam Deck.
pub(crate) fn is_steam_deck() -> bool {
    card::is_steam_deck()
}

/// Whether rays find anything in this run: settled at the start (`light`).
pub(crate) fn finds_with_rays() -> bool {
    light::rays()
}

/// How many bytes of memory the card has (0: there is no card yet).
pub(crate) fn card_memory() -> u64 {
    card::get().map_or(0, |card| card.memory)
}

/// The same before the renderer has its card: of the one it will take.
pub(crate) fn card_memory_to_be() -> u64 {
    card::memory_of_the_first()
}

/// The card runs programs that trace rays (`true` while none is chosen).
pub(crate) fn card_traces() -> bool {
    card::traces()
}

/// The cards a player can choose, as [`card_names`] has them, with the bytes of memory each has.
pub(crate) fn cards_to_choose() -> Vec<(String, u64)> {
    card::to_choose()
}

/// The card that will draw, before it is made: itself, its name and the bytes it has.
pub(crate) fn card_to_be() -> Option<(windows::Win32::Graphics::Dxgi::IDXGIAdapter1, String, u64)> {
    card::to_be()
}

/// The graphics cards of this PC by name, the fastest first.
pub(crate) fn card_names() -> Vec<String> {
    card::names()
}

/// What the game has of the card's memory, and what it may have.
pub(crate) fn card_memory_used() -> Option<[u64; 2]> {
    card::memory_used()
}

/// What the game can still put on the card before that is near its limit; below nought: what is over. Textures that only stay for later make room.
/// And whether the PC has memory to spare besides.
pub(crate) fn card_memory_left() -> Option<(i64, bool)> {
    let [used, room] = card::memory_used()?;
    let later = handles::files().map_or(0, |files| files.kept_for_later());
    Some((limit::left([used.saturating_sub(later), room]), limit::ordinary_has(0)))
}

/// What a large card has left until textures lose detail; below nought: what is over. And whether the PC has memory to spare besides.
pub(crate) fn large_card_left() -> Option<(i64, bool)> {
    let [used, room] = card::memory_used()?;
    let later = handles::files().map_or(0, |files| files.kept_for_later());
    Some((guard::left([used.saturating_sub(later), room]), limit::ordinary_has(0)))
}

/// Whether anybody looks after a full card ([`guard`]).
pub(crate) fn guards_the_card() -> bool {
    guard::on()
}

/// The card's name.
pub(crate) fn card_name() -> Option<String> {
    figures::card_name()
}

/// How busy the card is, in percent, by its driver's word and by the time of our own lists ([`work`]).
pub(crate) fn card_busy() -> Option<f32> {
    // (NVIDIA's driver speaks of its own card, which may stand idle beside the one that draws.)
    let said = if card::is_amds() { None } else { driver_profile::busy() };
    work::busier(said, work::share())
}

/// Where so many bytes of the game's files go that somebody wants at this address.
pub(crate) fn landing(at: usize, bytes: usize) -> Landing {
    handles::files().map_or(Landing::There, |files| files.landing(at, bytes))
}

/// They are there, or (`ok`) will not come.
pub(crate) fn landed(landing: Landing, bytes: usize, ok: bool) {
    if let (Landing::Texture(buffer, from), Some(files)) = (landing, handles::files()) {
        files.bytes_landed(&buffer, from, bytes, ok);
    }
}

/// Streamed memory goes back to its pool, and others get it: nothing of it may be seen any more.
pub(crate) fn memory_goes(address: usize, bytes: usize) {
    hooks::streamed_out(address, bytes);
}
