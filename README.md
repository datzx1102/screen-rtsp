# screen-rtsp

Phát trực tiếp một màn hình Ubuntu Desktop dưới dạng video H.264. Chọn màn hình bằng tên trên X11 hoặc bằng hộp thoại chia sẻ của desktop trên Wayland. VLC, FFplay và các RTSP client hỗ trợ H.264 có thể cùng xem một luồng.

## Chạy AppImage trên máy Ubuntu khác

Chép `screen-rtsp-0.2.0-x86_64.AppImage` và tệp `.sha256` từ `dist/` sang cùng một thư mục trên Ubuntu Desktop x86_64. Trong thư mục đó, kiểm tra tệp và cấp quyền chạy một lần.

```sh
sha256sum -c screen-rtsp-0.2.0-x86_64.AppImage.sha256
chmod +x screen-rtsp-0.2.0-x86_64.AppImage
./screen-rtsp-0.2.0-x86_64.AppImage
```

Những lần sau có thể nhấp đúp AppImage. Nếu môi trường chặn FUSE, chạy `./screen-rtsp-0.2.0-x86_64.AppImage --appimage-extract-and-run`.

1. Trên **X11**, chọn tên và độ phân giải trong ô **Màn hình**. Trên **Wayland**, hộp thoại của desktop xuất hiện khi bấm **Bắt đầu phát**.
2. Giữ IP `127.0.0.1` để xem trên chính máy phát. Để máy khác trong LAN xem được, nhập **IP LAN của máy phát**, ví dụ `192.168.1.20`. Có thể chỉnh cổng, FPS và bitrate trước khi phát.
3. Bấm **Bắt đầu phát**. Khi thấy **Đang phát**, sao chép URL và mở trong VLC qua **Media → Open Network Stream**.
4. Bấm **Dừng phát** để thay đổi cấu hình. Đóng cửa sổ cũng dừng server. Với X11, hãy dừng trước khi cắm, rút hoặc sắp xếp lại màn hình.

![Cửa sổ đang phát màn hình RIGHT ở 15 fps, với URL để sao chép](docs/giao-dien.png)

Gói mang theo server GStreamer RTSP, encoder H.264, plugin capture và `xrandr`. Máy đích dùng thư viện GTK4, PipeWire, driver đồ họa và phiên đăng nhập của Ubuntu Desktop. Trên GNOME Wayland cần backend `xdg-desktop-portal-gnome`. Hãy mở ứng dụng bằng tài khoản đang dùng desktop.

## Dùng CLI

Có thể thay `./target/release/screen-rtsp` trong các ví dụ bằng đường dẫn AppImage. Khi chạy từ mã nguồn, build trước theo hướng dẫn bên dưới.

```sh
./target/release/screen-rtsp list
./target/release/screen-rtsp serve --monitor DP-6
```

Thay `DP-6` bằng tên từ lệnh `list`. Với một màn hình X11, chỉ cần chạy `serve`. Trên Wayland, chạy lệnh dưới đây rồi chọn màn hình trong hộp thoại của desktop.

```sh
./target/release/screen-rtsp serve
```

Mở URL `rtsp://127.0.0.1:8554/screen` trong VLC bằng **Media → Open Network Stream**, hoặc chạy trên cùng máy phát

```sh
ffplay -rtsp_transport tcp rtsp://127.0.0.1:8554/screen
```

Nhấn **Ctrl+C** trong terminal phát để dừng.

### Xem từ máy khác

Mặc định server chỉ nghe trên loopback, ở 30 fps và 4.000 kbit/s. Để chia sẻ trong mạng LAN tin cậy, chỉ định IP của máy Ubuntu. Ví dụ máy phát có địa chỉ `192.168.1.20`

```sh
./target/release/screen-rtsp serve --monitor DP-6 --bind 192.168.1.20 --port 8554 --fps 25 --bitrate 3500
```

Trên máy xem, mở `rtsp://192.168.1.20:8554/screen`. Chọn RTSP-over-TCP để truyền cả tín hiệu điều khiển và video qua cùng cổng. Người có kết nối mạng tới cổng đang mở có thể xem hình. Phiên bản này phát video, dùng RTSP không mã hóa và không yêu cầu mật khẩu.

## Build trên Ubuntu

Dùng Rust stable qua rustup với Cargo và compiler từ 1.88. Cài các thư viện hệ thống từ kho Ubuntu

```sh
sudo apt install build-essential pkg-config libgtk-4-dev libx11-dev libgstrtspserver-1.0-dev \
  gstreamer1.0-plugins-base gstreamer1.0-plugins-good gstreamer1.0-plugins-ugly \
  gstreamer1.0-x gstreamer1.0-pipewire x11-xserver-utils
cargo build --release --locked
```

Ubuntu Desktop dùng GNOME cần PipeWire và backend ScreenCast của GNOME trong phiên Wayland (`pipewire`, `xdg-desktop-portal`, `xdg-desktop-portal-gnome`). Server yêu cầu quyền mỗi lần chạy. Desktop quản lý danh sách màn hình và trả về nguồn người dùng đã chọn. [Giao thức ScreenCast](https://flatpak.github.io/xdg-desktop-portal/docs/doc-org.freedesktop.portal.ScreenCast.html)

### Tạo bản release

Để phát hành cho Ubuntu Desktop 22.04 và 24.04 x86_64, chạy trên **Ubuntu 22.04 x86_64** với các gói build phía trên. Phiên bản trong tên tệp lấy từ `Cargo.toml`. [Hướng dẫn tương thích của AppImage](https://docs.appimage.org/reference/best-practices.html)

```sh
sudo apt install curl python3 squashfs-tools gstreamer1.0-tools
./scripts/release-appimage.sh
```

Script build Rust ở chế độ release với `Cargo.lock`, kiểm tra SHA-256 của AppImage runtime, đóng gói rồi chạy `--version` từ chính AppImage trước khi xuất hai tệp vào `dist/`. Có thể đặt `APPIMAGE_RUNTIME` thành đường dẫn bản runtime đã tải để tái sử dụng khi build.

## Kiểm thử và nghiệm thu

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo build --locked
sudo apt install xvfb xauth x11-xserver-utils ffmpeg dbus-daemon python3-dbus python3-gi
python3 scripts/acceptance.py
/usr/bin/python3 scripts/portal-acceptance.py target/debug/screen-rtsp
```

Để kiểm tra giao diện của chính bản phát hành trên X11 ảo, chạy

```sh
sudo apt install at-spi2-core python3-gi gir1.2-atspi-2.0 gir1.2-gtk-3.0
/usr/bin/python3 scripts/gui-acceptance.py dist/screen-rtsp-0.2.0-x86_64.AppImage
```

Bài X11 chạy Xvfb riêng, dựng hai màn hình cạnh nhau rồi kiểm tra pixel, kích thước, codec, đổi nội dung khi đang xem, hai client và kết nối lại. Bài portal chạy D-Bus riêng để kiểm tra yêu cầu chọn đúng một màn hình, hủy hộp thoại và thu hồi quyền. Có thể truyền đường dẫn binary release vào cả hai script.

Khi nghiệm thu trên desktop thật, mở luồng trong client, di chuyển một cửa sổ trên màn hình đã chọn rồi đối chiếu với bản xem trước. Kết quả đã chạy trên máy phát nằm trong [nhật ký nghiệm thu](WORKLOG.md).
