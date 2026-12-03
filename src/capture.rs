mod wayland;
mod x11;

use std::{env, os::fd::OwnedFd};

use wayland::Portal;
pub(crate) use x11::{monitors, Monitor};

pub const PIPEWIRE_SOURCE_NAME: &str = "desktop_capture";

pub struct Capture(Backend);

enum Backend {
    X11(Monitor),
    Wayland(Box<Portal>),
}

pub(crate) fn wayland_session() -> bool {
    match env::var("XDG_SESSION_TYPE").as_deref() {
        Ok("wayland") => true,
        Ok("x11") => false,
        _ => env::var_os("WAYLAND_DISPLAY").is_some_and(|value| !value.is_empty()),
    }
}

pub fn list() -> Result<String, String> {
    if wayland_session() {
        Ok("Wayland: run `screen-rtsp serve`, then choose a monitor in the desktop sharing dialog.".into())
    } else {
        Ok(x11::monitors()?
            .iter()
            .map(Monitor::description)
            .collect::<Vec<_>>()
            .join("\n"))
    }
}

pub fn select(selection: Option<&str>) -> Result<Capture, String> {
    if wayland_session() {
        if selection.is_some() {
            return Err("On Wayland, omit --monitor and run `screen-rtsp serve` to open the desktop sharing dialog.".into());
        }
        async_io::block_on(Portal::select())
            .map(|portal| Capture(Backend::Wayland(Box::new(portal))))
    } else {
        x11::select(selection).map(|monitor| Capture(Backend::X11(monitor)))
    }
}

impl Capture {
    pub fn x11_size(&self) -> Option<(u32, u32)> {
        match &self.0 {
            Backend::X11(monitor) => Some((monitor.width, monitor.height)),
            Backend::Wayland(_) => None,
        }
    }

    pub fn source_launch(&self) -> String {
        match &self.0 {
            Backend::X11(monitor) => monitor.source_launch(),
            Backend::Wayland(portal) => portal.source_launch(),
        }
    }

    pub fn open_remote(&self) -> Result<Option<OwnedFd>, String> {
        match &self.0 {
            Backend::X11(_) => Ok(None),
            Backend::Wayland(portal) => portal.open_remote().map(Some),
        }
    }

    pub fn is_closed(&self) -> bool {
        match &self.0 {
            Backend::X11(_) => false,
            Backend::Wayland(portal) => portal.is_closed(),
        }
    }
}
