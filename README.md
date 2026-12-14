# screen-rtsp

Chọn một màn hình trên Ubuntu Desktop và phát trực tiếp qua RTSP để xem bằng VLC hoặc FFplay. Mặc định ứng dụng dùng H.264 trên CPU. Khi xác định được kích thước đầu ra trong phạm vi 1920×1080 hoặc 1080×1920 ở tối đa 30 FPS, ứng dụng tự giảm số luồng mã hóa.

## Tải và mở ứng dụng

Tải tệp `.AppImage` cho x86_64 và tệp `.sha256` cùng tên từ [bản phát hành mới nhất](https://github.com/datzx1102/screen-rtsp/releases/latest). Đặt cả hai vào một thư mục trống, mở terminal tại đó rồi chạy các lệnh sau.

```sh
sha256sum -c -- screen-rtsp-*.AppImage.sha256 &&
  chmod +x ./screen-rtsp-*.AppImage &&
  ./screen-rtsp-*.AppImage
```

Trên Ubuntu Server, hãy chạy `list` và `serve` từ phiên đồ họa có màn hình cần phát. Nếu đăng nhập bằng SSH, chạy `xrandr --listactivemonitors` trong cùng terminal để kiểm tra quyền truy cập màn hình X11. Máy chỉ có console cần khởi tạo một phiên đồ họa trước khi thu hình.

## Phát và xem màn hình

1. Mở tab **Settings**. Trên X11, chọn màn hình trong danh sách. Trên Wayland, chọn màn hình trong hộp thoại của desktop sau khi bấm **Start streaming**.
2. Để xem trên cùng máy, giữ IP `127.0.0.1`. Để xem từ máy khác, chọn IP LAN của máy phát. Chỉ chia sẻ trong mạng tin cậy vì người kết nối tới cổng RTSP có thể xem màn hình.
3. Bấm **Start streaming**, bấm **Copy URL** rồi mở địa chỉ trong VLC qua **Media → Open Network Stream**. URL mặc định là `rtsp://127.0.0.1:8554/screen`.
4. Mở tab **Monitoring** để xem số client, FPS và bitrate. Bấm **Stop streaming** để kết thúc hoặc đổi cấu hình.

## Các lệnh CLI thường dùng

Chạy trong thư mục chứa một AppImage. Trên X11, thay `DP-6` bằng tên màn hình do lệnh `list` trả về. Mỗi lệnh `serve` mở một phiên phát riêng. Nhấn **Ctrl+C** để dừng trước khi thử cấu hình khác.

```sh
# Liệt kê màn hình X11
./screen-rtsp-*.AppImage list

# Phát trên cùng máy bằng H.264/CPU và in thống kê mỗi giây
./screen-rtsp-*.AppImage serve --monitor DP-6 --stats

# Phát 720p qua LAN. Thay IP ví dụ bằng IP LAN của máy phát
./screen-rtsp-*.AppImage serve --monitor DP-6 --bind 192.168.1.20 \
  --resolution 720p --fps 25 --bitrate 2500

# Phát màn hình siêu rộng bằng H.265 trên GPU NVIDIA có NVENC
./screen-rtsp-*.AppImage serve --monitor DP-6 --resolution 2560x1080 \
  --codec h265 --encoder nvidia --stats

# Xem tất cả tùy chọn phát
./screen-rtsp-*.AppImage serve --help
```

Trên Wayland, chạy `./screen-rtsp-*.AppImage serve --stats` rồi chọn màn hình trong hộp thoại của desktop. Để xem ví dụ LAN ở trên, chạy lệnh sau tại **máy xem**.

```sh
ffplay -rtsp_transport tcp rtsp://192.168.1.20:8554/screen
```

Tra giá trị mặc định, giới hạn và cú pháp của từng đối số trong [Tham chiếu CLI](https://github.com/datzx1102/screen-rtsp/wiki/Tham-chieu-CLI). Xem cách đọc FPS, bitrate, tải CPU và số liệu từng client trong [hướng dẫn giám sát](https://github.com/datzx1102/screen-rtsp/wiki/Giam-sat).
