# screen-rtsp

Phát trực tiếp một màn hình Ubuntu Desktop dưới dạng video H.264. Chọn màn hình bằng tên trên X11 hoặc bằng hộp thoại chia sẻ của desktop trên Wayland. VLC, FFplay và các RTSP client hỗ trợ H.264 có thể cùng xem một luồng.

## Dùng nhanh

Trong terminal của phiên desktop đang đăng nhập, chạy từ thư mục dự án. Máy nghiệm thu đã có binary tại `target/release/screen-rtsp` cùng thư viện RTSP trong `target/release/lib/`. Với một checkout mới, làm theo mục **Build trên Ubuntu**.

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

Nhấn **Ctrl+C** trong terminal phát để dừng. Trên X11, hãy dừng server **trước khi** cắm, rút hoặc đổi bố trí màn hình. Sau đó chọn lại để dùng vùng capture mới.

### Xem từ máy khác

Mặc định server chỉ nghe trên loopback, ở 30 fps và 4.000 kbit/s. Để chia sẻ trong mạng LAN tin cậy, chỉ định IP của máy Ubuntu. Ví dụ máy phát có địa chỉ `192.168.1.20`

```sh
./target/release/screen-rtsp serve --monitor DP-6 --bind 192.168.1.20 --port 8554 --fps 25 --bitrate 3500
```

Trên máy xem, mở `rtsp://192.168.1.20:8554/screen`. Chọn RTSP-over-TCP để truyền cả tín hiệu điều khiển và video qua cùng cổng. Người có kết nối mạng tới cổng đang mở có thể xem hình. Phiên bản này phát video, dùng RTSP không mã hóa và không yêu cầu mật khẩu.

## Build trên Ubuntu

Dùng Rust stable qua rustup với Cargo và compiler từ 1.88. Cài các thư viện hệ thống từ kho Ubuntu

```sh
sudo apt install build-essential pkg-config libx11-dev libgstrtspserver-1.0-dev \
  gstreamer1.0-plugins-base gstreamer1.0-plugins-good gstreamer1.0-plugins-ugly \
  gstreamer1.0-x gstreamer1.0-pipewire x11-xserver-utils
cargo build --release --locked
```

Ubuntu Desktop dùng GNOME cần PipeWire và backend ScreenCast của GNOME trong phiên Wayland (`pipewire`, `xdg-desktop-portal`, `xdg-desktop-portal-gnome`). Server yêu cầu quyền mỗi lần chạy. Desktop quản lý danh sách màn hình và trả về nguồn người dùng đã chọn. [Giao thức ScreenCast](https://flatpak.github.io/xdg-desktop-portal/docs/doc-org.freedesktop.portal.ScreenCast.html)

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

Bài X11 chạy Xvfb riêng, dựng hai màn hình cạnh nhau rồi kiểm tra pixel, kích thước, codec, đổi nội dung khi đang xem, hai client và kết nối lại. Bài portal chạy D-Bus riêng để kiểm tra yêu cầu chọn đúng một màn hình, hủy hộp thoại và thu hồi quyền. Có thể truyền đường dẫn binary release vào cả hai script.

Khi nghiệm thu trên desktop thật, mở luồng trong client, di chuyển một cửa sổ trên màn hình đã chọn rồi đối chiếu với bản xem trước. Kết quả đã chạy trên máy phát nằm trong [nhật ký nghiệm thu](WORKLOG.md).
