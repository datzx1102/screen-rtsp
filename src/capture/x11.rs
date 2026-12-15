use std::{env, process::Command};

#[link(name = "X11")]
extern "C" {
    fn XInitThreads() -> std::os::raw::c_int;
}

pub(crate) struct Monitor {
    pub(crate) name: String,
    pub(crate) width: u32,
    pub(crate) height: u32,
    x: u32,
    y: u32,
}

impl Monitor {
    pub(super) fn description(&self) -> String {
        format!(
            "{}\t{}x{}+{}+{}",
            self.name, self.width, self.height, self.x, self.y
        )
    }

    pub(super) fn source_launch(&self) -> String {
        self.source_for_display(&env::var("DISPLAY").unwrap_or_default())
    }

    fn source_for_display(&self, display: &str) -> String {
        // On local X11, XShm can read the selected region directly. XDamage
        // copies the previous frame and reads dirty rectangles via XGetSubImage.
        // Without XShm, remote=true keeps reads in the allocated output buffer.
        let options = if display.starts_with(':') || display.starts_with("unix:") {
            " use-damage=false remote=true"
        } else {
            ""
        };
        // ximagesrc uses inclusive coordinates. Pin caps so a changed desktop
        // geometry cannot silently negotiate a larger, full-root capture.
        format!(
            "ximagesrc{options} startx={} starty={} endx={} endy={} ! capsfilter caps=video/x-raw,width={},height={}",
            self.x, self.y, self.x + (self.width - 1), self.y + (self.height - 1), self.width, self.height
        )
    }
}

pub(super) fn select(name: Option<&str>) -> Result<Monitor, String> {
    let mut monitors = monitors()?;
    let monitor = match name {
        Some(name) => monitors.into_iter().find(|monitor| monitor.name == name).ok_or_else(|| {
            format!("No active monitor named '{name}'. Run `screen-rtsp list` to see available monitors.")
        })?,
        None if monitors.len() == 1 => monitors.remove(0),
        None => return Err("Multiple monitors are active. Run `screen-rtsp list`, then `screen-rtsp serve --monitor NAME`.".into()),
    };
    // SAFETY: XInitThreads has no arguments. select runs on the main thread
    // before GStreamer initialization or any local Xlib call.
    if unsafe { XInitThreads() } == 0 {
        return Err("Could not initialize Xlib for multithreaded capture.".into());
    }
    Ok(monitor)
}

pub(crate) fn monitors() -> Result<Vec<Monitor>, String> {
    if env::var_os("DISPLAY").is_none_or(|value| value.is_empty()) {
        return Err(
            "DISPLAY is not set. Run this command in a terminal in your Ubuntu desktop session."
                .into(),
        );
    }
    let output = Command::new("xrandr")
        .arg("--listactivemonitors")
        .env("LC_ALL", "C")
        .output()
        .map_err(|e| {
            format!("Could not run xrandr ({e}). Check that x11-xserver-utils is installed.")
        })?;
    if !output.status.success() {
        return Err(format!(
            "Could not list X11 monitors. {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    let listing = String::from_utf8(output.stdout)
        .map_err(|_| "The xrandr monitor list is not valid UTF-8.")?;
    let mut monitors = Vec::new();
    for line in listing
        .lines()
        .skip(1)
        .filter(|line| !line.trim().is_empty())
    {
        monitors.push(
            parse_monitor(line)
                .ok_or_else(|| format!("Could not parse monitor geometry from xrandr: {line}"))?,
        );
    }
    if monitors.is_empty() {
        return Err("xrandr found no active monitors.".into());
    }
    Ok(monitors)
}

fn parse_monitor(line: &str) -> Option<Monitor> {
    // xrandr prints "0: +*NAME WIDTH/mmxHEIGHT/mm+X+Y [output ...]".
    // Logical monitors can have a name containing spaces and zero outputs.
    let (_, rest) = line.split_once(':')?;
    let rest = rest
        .trim_start()
        .trim_start_matches('+')
        .trim_start_matches('*');
    for token in rest.split_whitespace() {
        if let Some((width, height, x, y)) = geometry(token) {
            let name = rest.split_once(token)?.0.trim_end();
            if !name.is_empty() {
                return Some(Monitor {
                    name: name.to_owned(),
                    width,
                    height,
                    x,
                    y,
                });
            }
        }
    }
    None
}

fn geometry(token: &str) -> Option<(u32, u32, u32, u32)> {
    let mut parts = token.split('+');
    let (width, height) = parts.next()?.split_once('x')?;
    let width: u32 = width.split_once('/')?.0.parse().ok()?;
    let height: u32 = height.split_once('/')?.0.parse().ok()?;
    let x: u32 = parts.next()?.parse().ok()?;
    let y: u32 = parts.next()?.parse().ok()?;
    if parts.next().is_some()
        || width < 2
        || height < 2
        || x.checked_add(width)? > i32::MAX as u32
        || y.checked_add(height)? > i32::MAX as u32
    {
        return None;
    }
    Some((width, height, x, y))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_local_x11_uses_full_frame_capture() {
        let monitor = parse_monitor("0: HDMI-0 1920/480x1080/270+0+0 HDMI-0").unwrap();
        for display in [":0", ":1.0", "unix:2"] {
            let launch = monitor.source_for_display(display);
            assert!(launch.contains("use-damage=false"), "{launch}");
            assert!(launch.contains("remote=true"), "{launch}");
        }
        for display in ["localhost:10.0", "server:0", ""] {
            assert!(!monitor
                .source_for_display(display)
                .contains("use-damage=false"));
        }
    }

    #[test]
    fn logical_monitors_keep_their_name_and_inclusive_capture_region() {
        let monitor = parse_monitor(" 1: +*Wide Panel 3440/798x1440/335+1920+24 DP-6").unwrap();
        assert_eq!(monitor.description(), "Wide Panel\t3440x1440+1920+24");
        assert!(monitor
            .source_launch()
            .contains("startx=1920 starty=24 endx=5359 endy=1463"));
        assert!(parse_monitor(" 1: TEST 0/1x100/1+0+0").is_none());
        assert!(parse_monitor(" 1: TEST 16/1x16/1+4294967294+0").is_none());
    }
}
