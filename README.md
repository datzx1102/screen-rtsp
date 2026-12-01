# screen-rtsp

Chọn một màn hình trên Ubuntu Desktop và phát trực tiếp qua RTSP để xem bằng VLC hoặc FFplay. Mặc định ứng dụng dùng H.264 trên CPU.

## Tải và mở ứng dụng

Tải tệp `.AppImage` cho x86_64 và tệp `.sha256` cùng tên từ [bản phát hành mới nhất](https://github.com/datzx1102/screen-rtsp/releases/latest). Đặt cả hai vào một thư mục trống, mở terminal tại đó rồi chạy các lệnh sau.

```sh
sha256sum -c -- screen-rtsp-*.AppImage.sha256 &&
  chmod +x ./screen-rtsp-*.AppImage &&
  ./screen-rtsp-*.AppImage
```

## Phát và xem màn hình

1. Mở tab **Cài đặt**. Trên X11, chọn màn hình trong danh sách. Trên Wayland, chọn màn hình trong hộp thoại của desktop sau khi bấm **Bắt đầu phát**.
2. Để xem trên cùng máy, giữ IP `127.0.0.1`. Để xem từ máy khác, chọn IP LAN của máy phát. Chỉ chia sẻ trong mạng tin cậy vì người kết nối tới cổng RTSP có thể xem màn hình.
3. Bấm **Bắt đầu phát**, sao chép URL rồi mở trong VLC qua **Media → Open Network Stream**. URL mặc định là `rtsp://127.0.0.1:8554/screen`.
4. Mở tab **Giám sát** để xem số client, FPS và bitrate. Bấm **Dừng phát** để kết thúc hoặc đổi cấu hình.

## Dùng terminal

Trên X11, lấy tên màn hình bằng `list` rồi thay `DP-6` trong ví dụ bằng tên vừa thấy.

```sh
./screen-rtsp-*.AppImage list
./screen-rtsp-*.AppImage serve --monitor DP-6 --stats
```

Trên Wayland hoặc khi X11 chỉ có một màn hình, chạy `./screen-rtsp-*.AppImage serve`. Nhấn **Ctrl+C** để dừng. Xem các tùy chọn bằng `./screen-rtsp-*.AppImage serve --help`.

Xem cách chọn codec, cấu hình NVENC và đọc số liệu giám sát trong [Wiki của Screen RTSP](https://github.com/datzx1102/screen-rtsp/wiki).
