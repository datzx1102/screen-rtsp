# Ngữ cảnh dự án

`src/main.rs` mở GUI GTK4 khi chạy không có đối số hoặc với `gui`. Lệnh `serve` chọn nguồn trước khi khởi tạo GStreamer để gọi `XInitThreads` trước khi dùng Xlib đa luồng.

`src/gui/` và `src/gui.rs` dùng cùng danh sách monitor và các giá trị cấu hình mặc định với CLI. GUI chạy chính executable của mình với subcommand `serve`, đọc thông báo sẵn sàng và lỗi qua pipe. Dừng phát, đóng cửa sổ hoặc thoát bất thường đều cần giải phóng tiến trình con.

`src/capture/` quản lý nguồn hình. X11 đọc monitor RandR, tính tọa độ pixel cuối cùng và cố định kích thước nguồn. Wayland dùng ashpd để giữ một phiên ScreenCast và mở một PipeWire remote mới khi GStreamer dựng media. Vòng đời của file descriptor gắn với nguồn của media đó để hỗ trợ kết nối lại.

`src/server.rs` giữ một RTSP media factory dùng chung ở `/screen`. Pipeline chuyển sang I420, điều chỉnh kích thước lẻ về kích thước chẵn để mã hóa H.264 và đóng gói RTP. GStreamer quản lý các kết nối RTSP. GLib xử lý tín hiệu thoát và theo dõi lúc desktop thu hồi quyền.

Đặc tả và các điều kiện nghiệm thu nằm trong [docs/spec.md](docs/spec.md). Nhật ký xác minh thực tế nằm trong [WORKLOG.md](WORKLOG.md).

Từ 0.2.0, định dạng triển khai là AppImage Type 2 cho Ubuntu Desktop x86_64. `scripts/release-appimage.sh` build bằng Cargo và tạo hai tệp trong `dist/`. `packaging/AppRun` thiết lập môi trường để tiến trình phát tìm được GStreamer, các plugin và scanner trong gói. GTK4, PipeWire, desktop portal và driver dùng phiên bản của hệ điều hành đích. Quy trình build và kiểm tra checksum nằm trong [README](README.md).
