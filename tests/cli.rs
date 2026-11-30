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
    assert!(String::from_utf8_lossy(&output.stdout).contains("screen-rtsp serve"));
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
    assert!(String::from_utf8_lossy(&output.stderr).contains("DISPLAY"));
}
