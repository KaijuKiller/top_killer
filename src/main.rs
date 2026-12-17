mod about;
mod app;
mod collect;
mod config;
mod gpu;
mod logo;
mod metrics;
mod page;
mod procs;
mod sensors;
#[cfg(test)]
mod testutil;
mod theme;
mod ui;

use color_eyre::Result;

fn main() -> Result<()> {
    color_eyre::install()?;
    // Read the config before touching the terminal, so a broken file prints a normal error.
    let config = config::Config::load()?;
    let app = app::App::new(&config)?;
    // ratatui::run sets up raw mode and the alternate screen, and restores them on exit or panic.
    ratatui::run(|terminal| app.run(terminal))
}
