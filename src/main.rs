//! findex for Windows: a tray icon over the findex Agent. It shows the Agent's status, pauses
//! and resumes background syncing, starts a sync, opens the web UI, and holds off shutdown while
//! a sync or a Transfer runs (opt out in the menu). It talks to the Agent service over the
//! control pipe (`findex-agent sync … --control`); it never touches the index itself.
#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(windows)]
mod focus;
#[cfg(windows)]
mod shutdown;
#[cfg(windows)]
mod tray;

fn main() -> anyhow::Result<()> {
    #[cfg(windows)]
    {
        tray::run()
    }
    #[cfg(not(windows))]
    {
        anyhow::bail!("findex-tray runs on Windows only")
    }
}
