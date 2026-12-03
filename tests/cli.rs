use std::process::Command;

#[test]
fn invalid_port_is_reported_before_accessing_the_desktop() {
    let output = Command::new(env!("CARGO_BIN_EXE_screen-rtsp"))
        .args(["serve", "--port", "0"])
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("--port"));
}

#[test]
fn h265_cpu_rejects_bitrates_above_the_x265_limit() {
    let output = Command::new(env!("CARGO_BIN_EXE_screen-rtsp"))
        .args(["serve", "--codec", "h265", "--bitrate", "102401"])
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr)
        .contains("H.265 on CPU supports a maximum bitrate of 102400 kbit/s"));
}

#[test]
fn wayland_list_points_to_the_desktop_picker_without_opening_it() {
    let output = Command::new(env!("CARGO_BIN_EXE_screen-rtsp"))
        .arg("list")
        .env("XDG_SESSION_TYPE", "wayland")
        .env_remove("DBUS_SESSION_BUS_ADDRESS")
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .output()
        .unwrap();
    assert!(output.status.success());
    assert!(String::from_utf8_lossy(&output.stdout)
        .contains("choose a monitor in the desktop sharing dialog"));
}

#[test]
fn x11_list_explains_when_the_desktop_is_unavailable() {
    let output = Command::new(env!("CARGO_BIN_EXE_screen-rtsp"))
        .arg("list")
        .env("XDG_SESSION_TYPE", "x11")
        .env_remove("DISPLAY")
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("DISPLAY is not set"));
}

#[test]
fn help_describes_the_commands_and_stream_options_in_english() {
    for (args, descriptions) in [
        (
            vec!["--help"],
            vec!["Open the graphical interface", "List active X11 monitors"],
        ),
        (
            vec!["serve", "--help"],
            vec![
                "X11 monitor name",
                "Target video bitrate",
                "WIDTHxHEIGHT",
                "--stat",
            ],
        ),
    ] {
        let output = Command::new(env!("CARGO_BIN_EXE_screen-rtsp"))
            .args(args)
            .env("LANGUAGE", "vi")
            .output()
            .unwrap();
        assert!(output.status.success());
        let help = String::from_utf8_lossy(&output.stdout);
        for description in descriptions {
            assert!(
                help.contains(description),
                "{description:?} missing from {help}"
            );
        }
    }
}

#[test]
fn low_cpu_is_documented_and_rejects_a_gpu_encoder_before_capture() {
    let exe = env!("CARGO_BIN_EXE_screen-rtsp");
    let help = Command::new(exe)
        .args(["serve", "--help"])
        .output()
        .unwrap();
    assert!(String::from_utf8_lossy(&help.stdout).contains("--low-cpu"));
    let result = Command::new(exe)
        .args(["serve", "--encoder", "nvidia", "--low-cpu"])
        .env_remove("DISPLAY")
        .output()
        .unwrap();
    assert!(!result.status.success());
    assert!(String::from_utf8_lossy(&result.stderr).contains("--low-cpu requires --encoder cpu"));
}
