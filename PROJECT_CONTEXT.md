# Ngữ cảnh dự án

`src/main.rs` phân tích lệnh rồi chọn nguồn trước khi khởi tạo GStreamer. Trật tự này cho phép gọi `XInitThreads` trước khi dùng Xlib đa luồng.

`src/capture/` quản lý nguồn hình. X11 đọc monitor RandR, tính tọa độ pixel cuối cùng và cố định kích thước nguồn. Wayland dùng ashpd để giữ một phiên ScreenCast và mở một PipeWire remote mới khi GStreamer dựng media. Vòng đời của file descriptor gắn với nguồn của media đó để hỗ trợ kết nối lại.

`src/server.rs` giữ một RTSP media factory dùng chung ở `/screen`. Pipeline chuyển sang I420, điều chỉnh kích thước lẻ về kích thước chẵn để mã hóa H.264 và đóng gói RTP. GStreamer quản lý các kết nối RTSP. GLib xử lý tín hiệu thoát và theo dõi lúc desktop thu hồi quyền.

Đặc tả và các điều kiện nghiệm thu nằm trong [docs/spec.md](docs/spec.md). Nhật ký xác minh thực tế nằm trong [WORKLOG.md](WORKLOG.md).
