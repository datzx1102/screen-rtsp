use gtk::gio;
use std::{
    env,
    ffi::{OsStr, OsString},
    net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr},
};

pub(super) fn spawn(arguments: Vec<String>) -> Result<gio::Subprocess, String> {
    let executable =
        env::current_exe().map_err(|e| format!("Could not locate the executable: {e}"))?;
    let mut argv = vec![executable.into_os_string()];
    argv.extend(arguments.into_iter().map(OsString::from));
    let argv: Vec<&OsStr> = argv.iter().map(OsString::as_os_str).collect();
    let launcher = gio::SubprocessLauncher::new(
        gio::SubprocessFlags::STDOUT_PIPE | gio::SubprocessFlags::STDERR_MERGE,
    );
    let parent = std::process::id() as libc::pid_t;
    launcher.set_child_setup(move || {
        // Only async-signal-safe syscalls in this post-fork callback. The
        // parent check covers a GUI exit between fork and installing the signal.
        unsafe {
            if libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGKILL) != 0 || libc::getppid() != parent
            {
                libc::_exit(1);
            }
        }
    });
    launcher
        .spawn(&argv)
        .map_err(|e| format!("Could not start the streaming process: {e}"))
}

pub(super) fn viewer_url(line: &str) -> Option<(String, bool)> {
    let mut address: SocketAddr = line
        .strip_prefix("RTSP ready rtsp://")?
        .strip_suffix("/screen")?
        .parse()
        .ok()?;
    let wildcard = address.ip().is_unspecified();
    if wildcard {
        address.set_ip(match address.ip() {
            IpAddr::V4(_) => Ipv4Addr::LOCALHOST.into(),
            IpAddr::V6(_) => Ipv6Addr::LOCALHOST.into(),
        });
    }
    Some((format!("rtsp://{address}/screen"), wildcard))
}
