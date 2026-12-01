# screen-rtsp

Phát trực tiếp một màn hình Ubuntu Desktop qua RTSP. Mặc định video dùng H.264 với bộ mã hóa CPU. Có thể chọn H.265 (HEVC) và dùng NVIDIA NVENC cho cả hai chuẩn. Chọn màn hình bằng tên trên X11 hoặc bằng hộp thoại chia sẻ của desktop trên Wayland. VLC, FFplay và các RTSP client hỗ trợ chuẩn video đã chọn có thể cùng xem một luồng.

## Chạy AppImage trên máy Ubuntu khác

Tải AppImage và tệp SHA-256 từ [GitHub Releases](https://github.com/datzx1102/screen-rtsp/releases/latest). Nếu build trên máy của bạn, chép `screen-rtsp-0.3.6-x86_64.AppImage` và tệp `.sha256` từ `dist/` sang cùng một thư mục trên Ubuntu Desktop x86_64. Các lệnh dưới đây dùng phiên bản 0.3.6 làm ví dụ. Thay bằng tên tệp bạn vừa tải.

```sh
sha256sum -c screen-rtsp-0.3.6-x86_64.AppImage.sha256
chmod +x screen-rtsp-0.3.6-x86_64.AppImage
./screen-rtsp-0.3.6-x86_64.AppImage
```

Những lần sau có thể nhấp đúp AppImage. Nếu môi trường chặn FUSE, chạy `./screen-rtsp-0.3.6-x86_64.AppImage --appimage-extract-and-run`.

1. Trên **X11**, chọn tên và độ phân giải trong ô **Màn hình**. Trên **Wayland**, hộp thoại của desktop xuất hiện khi bấm **Bắt đầu phát**.
2. Giữ IP `127.0.0.1` để xem trên chính máy phát. Để máy khác trong LAN xem được, nhập **IP LAN của máy phát**, ví dụ `192.168.1.20`. Có thể chỉnh cổng, FPS, bitrate, **Chuẩn video** và **Bộ mã hóa** trước khi phát.
3. Bấm **Bắt đầu phát**. Khi thấy **Đang phát**, sao chép URL và mở trong VLC qua **Media → Open Network Stream**.
4. Bấm **Dừng phát** để thay đổi cấu hình. Đóng cửa sổ cũng dừng server. Với X11, hãy dừng trước khi cắm, rút hoặc sắp xếp lại màn hình.

Trong tab **Cài đặt**, chọn **Gốc**, **1080p**, **720p** hoặc **Tùy chỉnh**. Với tùy chỉnh, nhập rộng × cao, ví dụ `2560x1080` hoặc `1080x1920`. Mỗi chiều phải chẵn, từ 2 đến 32766 pixel; kích thước sử dụng được còn phụ thuộc encoder. Hình giữ đúng tỷ lệ, có viền nếu tỷ lệ nguồn khác tỷ lệ đầu ra. CLI hỗ trợ cùng cú pháp, ví dụ `serve --resolution 2560x1080`.

Tab **Giám sát** cập nhật mỗi giây. CLI in cùng dữ liệu với `serve --stats` (hoặc `--stat`). Ví dụ trên X11: `screen-rtsp serve --monitor DP-6 --stats`. Mỗi giây, `RTSP stats` hiển thị thống kê luồng, `RTSP monitor` hiển thị số liệu hệ thống và encoder, `RTSP clients` hiển thị chi tiết từng client và phản hồi RTCP.

| Chỉ số | Cách đọc |
| --- | --- |
| Client, FPS, bitrate, khung bị bỏ | Số kết nối đang PLAY, khung/giây và kbit/s thực tại đầu ra encoder dùng chung, tổng khung bị loại ở hàng đợi trước encoder từ đầu phiên. |
| Đầu ra và phiên phát | Kích thước video encoder đã thương lượng và số giây từ khi server bắt đầu. |
| Tổng gửi | Tốc độ gửi tổng cộng qua các socket TCP của server và các đích UDP, gồm dữ liệu RTP/RTCP và điều khiển RTSP. |
| Hàng đợi và độ trễ encode | Số khung đang chờ trên sức chứa, và thời gian trung bình từ đầu vào đến đầu ra encoder của các khung khớp timestamp trong kỳ đo. |
| CPU và NVENC | CPU của tiến trình phát, 100% tương ứng toàn bộ CPU logic đang online của máy. Dùng trọn một lõi trên máy 8 CPU logic tương ứng 12,5%. NVENC là mức sử dụng bộ mã hóa trên từng GPU của máy, lấy từ `nvidia-smi` khoảng hai giây một lần. Dấu — nghĩa là chưa có số đo. |
| Client RTSP | IP, giao thức TCP/UDP, trạng thái, thời gian kết nối và cổng tương ứng. Mất gói (%) và jitter (ms) lấy từ báo cáo RTCP gần nhất của chính client. Khi client chưa gửi báo cáo phù hợp, giao diện hiển thị **chưa có RTCP**. |


![Tab Giám sát với hai client TCP và UDP](docs/giao-dien.png)

Gói mang theo server GStreamer RTSP, bộ mã hóa CPU x264/x265, plugin NVIDIA NVENC, plugin capture và `xrandr`. Máy đích dùng thư viện GTK4, PipeWire, driver đồ họa và phiên đăng nhập của Ubuntu Desktop. Trên GNOME Wayland cần backend `xdg-desktop-portal-gnome`. Hãy mở ứng dụng bằng tài khoản đang dùng desktop. Để dùng NVENC, máy phát cần GPU NVIDIA hỗ trợ chuẩn đã chọn và driver NVIDIA Linux có thư viện NVENC. Với lựa chọn CPU, ứng dụng dùng bộ mã hóa phần mềm và chạy được trên máy không có GPU NVIDIA.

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

### Chọn chuẩn video và bộ mã hóa

Hai tùy chọn độc lập. Lệnh chỉ có `serve` dùng H.264 trên CPU. Ví dụ trên X11

```sh
./target/release/screen-rtsp serve --monitor DP-6 --codec h265
./target/release/screen-rtsp serve --monitor DP-6 --encoder nvidia
./target/release/screen-rtsp serve --monitor DP-6 --codec h265 --encoder nvidia
```

Trên Wayland, bỏ `--monitor DP-6` và chọn trong hộp thoại desktop. URL vẫn có đường dẫn `/screen`. Để xem H.265, client cần giải mã được HEVC qua RTP. Bộ mã hóa H.265 trên CPU nhận bitrate tối đa 102.400 kbit/s. Khi chọn NVIDIA, ứng dụng thử mở phiên NVENC trước khi báo sẵn sàng. Nếu GPU hoặc driver không đáp ứng, GUI hiển thị lỗi để bạn chỉnh cấu hình hoặc chọn CPU.

### Xem từ máy khác

Mặc định server chỉ nghe trên loopback, ở 30 fps và 4.000 kbit/s. Để chia sẻ trong mạng LAN tin cậy, chỉ định IP của máy Ubuntu. Ví dụ máy phát có địa chỉ `192.168.1.20`

```sh
./target/release/screen-rtsp serve --monitor DP-6 --bind 192.168.1.20 --port 8554 --fps 25 --bitrate 3500
```

Trên máy xem, mở `rtsp://192.168.1.20:8554/screen`. Chọn RTSP-over-TCP để truyền cả tín hiệu điều khiển và video qua cùng cổng. Người có kết nối mạng tới cổng đang mở có thể xem hình. Phiên bản này phát video, dùng RTSP không mã hóa và không yêu cầu mật khẩu.

### Ghi luồng bằng FFmpeg trên Ubuntu 22.04

FFmpeg 4.4.2 có thể gán timestamp đầu lớn hơn timestamp kế tiếp khi dò luồng RTSP. Khi ghi MKV, giới hạn bước dò rồi sao chép video nén. Lệnh này dùng được cho cả H.264 và H.265.

```sh
ffmpeg -rtsp_transport tcp -analyzeduration 1 -probesize 32 \
  -i rtsp://127.0.0.1:8554/screen -c:v copy screen.mkv
```

## Build trên Ubuntu

Dùng Rust stable qua rustup với Cargo và compiler từ 1.88. Cài các thư viện hệ thống từ kho Ubuntu

```sh
sudo apt install build-essential pkg-config libgtk-4-dev libx11-dev libgstrtspserver-1.0-dev \
  gstreamer1.0-plugins-base gstreamer1.0-plugins-good gstreamer1.0-plugins-bad gstreamer1.0-plugins-ugly \
  gstreamer1.0-x gstreamer1.0-pipewire x11-xserver-utils
cargo build --release --locked
```

Nếu chạy trực tiếp binary Cargo trên Ubuntu 22.04 với driver NVIDIA mới, plugin NVENC của hệ thống có thể báo `Selected preset not supported`. AppImage đã mang theo plugin tương thích. Để dùng bản native trên Ubuntu 22.04, build plugin vào thư mục dự án rồi thêm thư mục đó vào đường dẫn tìm plugin khi chạy.

```sh
sudo apt install meson ninja-build patch curl libffmpeg-nvenc-dev
./scripts/build-nvcodec.sh
GST_PLUGIN_PATH="$PWD/target/nvcodec${GST_PLUGIN_PATH:+:$GST_PLUGIN_PATH}" ./target/release/screen-rtsp
```

Ubuntu Desktop dùng GNOME cần PipeWire và backend ScreenCast của GNOME trong phiên Wayland (`pipewire`, `xdg-desktop-portal`, `xdg-desktop-portal-gnome`). Server yêu cầu quyền mỗi lần chạy. Desktop quản lý danh sách màn hình và trả về nguồn người dùng đã chọn. [Giao thức ScreenCast](https://flatpak.github.io/xdg-desktop-portal/docs/doc-org.freedesktop.portal.ScreenCast.html)

### Tạo bản release

Để phát hành cho Ubuntu Desktop 22.04 và 24.04 x86_64, chạy trên **Ubuntu 22.04 x86_64** với các gói build phía trên. Phiên bản trong tên tệp lấy từ `Cargo.toml`. [Hướng dẫn tương thích của AppImage](https://docs.appimage.org/reference/best-practices.html)

```sh
sudo apt install curl python3 squashfs-tools gstreamer1.0-tools meson ninja-build patch libffmpeg-nvenc-dev
./scripts/release-appimage.sh
```

Script build Rust ở chế độ release với `Cargo.lock`. Trên Ubuntu 22.04, script kiểm tra SHA-256 của mã nguồn GStreamer rồi build plugin NVENC hỗ trợ preset P4 của driver mới. Có thể chạy bước này trên máy build không có GPU. Sau khi xác minh runtime AppImage, script đóng gói và chạy `--version` từ chính AppImage trước khi xuất hai tệp vào `dist/`. Có thể tái sử dụng tệp tải về qua `GST_BAD_SOURCE_ARCHIVE` và `APPIMAGE_RUNTIME`. [Hướng dẫn chuyển đổi preset NVENC của NVIDIA](https://docs.nvidia.com/video-technologies/video-codec-sdk/13.0/nvenc-preset-migration-guide/index.html)

## Kiểm thử và nghiệm thu

```sh
sudo apt install shellcheck python3-flake8 desktop-file-utils
./scripts/lint.sh
python3 -m unittest discover -s scripts
cargo test --locked
cargo build --locked
sudo apt install xvfb xauth x11-xserver-utils ffmpeg dbus-daemon python3-dbus python3-gi
python3 scripts/acceptance.py
/usr/bin/python3 scripts/portal-acceptance.py target/debug/screen-rtsp
```

Để kiểm tra giao diện của chính bản phát hành trên X11 ảo, chạy

```sh
sudo apt install at-spi2-core python3-gi gir1.2-atspi-2.0 gir1.2-gtk-3.0
/usr/bin/python3 scripts/gui-acceptance.py dist/screen-rtsp-0.3.6-x86_64.AppImage
```

Để kiểm tra thêm cả H.264/NVENC và H.265/NVENC, thêm `--nvidia` vào lệnh `acceptance.py` hoặc `gui-acceptance.py` trên máy có GPU hỗ trợ. Mặc định hai bài kiểm tra chạy H.264 và H.265 trên CPU.

Danh sách ca kiểm thử, tiêu chí đạt và môi trường chạy nằm trong [ma trận nghiệm thu](docs/test-cases.md). Bài X11 chạy Xvfb riêng, dựng hai màn hình cạnh nhau rồi kiểm tra pixel, kích thước, codec, đổi nội dung khi đang xem, hai client và kết nối lại. Bài portal chạy D-Bus riêng để kiểm tra yêu cầu chọn đúng một màn hình, hủy hộp thoại và thu hồi quyền. Có thể truyền đường dẫn binary release vào cả hai script.

Khi nghiệm thu trên desktop thật, mở luồng trong client, di chuyển một cửa sổ trên màn hình đã chọn rồi đối chiếu với bản xem trước. Kết quả đã chạy trên máy phát nằm trong [nhật ký nghiệm thu](WORKLOG.md).

### Phát hành trên GitHub

Mở [Test and release](https://github.com/datzx1102/screen-rtsp/actions/workflows/ci-release.yml), bấm **Run workflow**, chọn nhánh **main** và nhập phiên bản mới dạng `X.Y.Z`. Để trống ô phiên bản nếu chỉ muốn chạy CI.

Runner Ubuntu 22.04 build và kiểm thử bằng phiên bản đã nhập. Khi CLI, RTSP và GUI đều đạt, workflow cập nhật phiên bản Cargo trên `main`, tạo tag `vX.Y.Z` tại cùng commit rồi đăng AppImage và SHA-256 lên [Releases](https://github.com/datzx1102/screen-rtsp/releases). Nếu `main` có commit mới trong lúc CI chạy, hãy chạy lại từ đầu trên `main` mới. Nếu bước tải tệp lên Releases bị gián đoạn sau khi tạo tag, dùng **Re-run failed jobs** của lượt đó.

Pull request và push lên `main` vẫn tự chạy CI. Bạn cũng có thể cập nhật phiên bản Cargo rồi push tag khớp phiên bản để phát hành.
