//! acompanion: a musician's window for a recording session with `recorder` on a LAN.
//! Finds the recorder by itself, streams the microphone (1 or 2 channels) to a free
//! input and plays the monitor mix that comes back, with the musician's own voice
//! mixed in locally.

mod audio;
mod config;
mod discovery;
mod gui;
mod link;

// In debug builds any allocation inside the audio callback aborts the program.
#[cfg(debug_assertions)]
#[global_allocator]
static ALLOC: assert_no_alloc::AllocDisabler = assert_no_alloc::AllocDisabler;

fn main() -> anyhow::Result<()> {
    let config = config::Config::load();
    // For tests and special setups: leave the ports unconnected (connect them by hand).
    let connect = !std::env::args().any(|a| a == "--no-connect");
    let result = match audio::Audio::start(config.channels, connect) {
        Ok(audio) => gui::run(audio, config),
        Err(e) => {
            eprintln!("{e:#}");
            gui::error_window(format!("{e:#}"))
        }
    };
    result.map_err(|e| anyhow::anyhow!("nie udało się otworzyć okna: {e}"))
}
