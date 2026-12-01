# Ngữ cảnh dự án

`src/main.rs` mở GUI GTK4 khi chạy không có đối số hoặc với `gui`. Lệnh `serve` chọn nguồn trước khi khởi tạo GStreamer để gọi `XInitThreads` trước khi dùng Xlib đa luồng.

`src/gui/` và `src/gui.rs` dùng cùng danh sách monitor và các giá trị cấu hình mặc định với CLI. GUI chạy chính executable của mình với subcommand `serve`, đọc thông báo sẵn sàng và lỗi qua pipe. Dừng phát, đóng cửa sổ hoặc thoát bất thường đều cần giải phóng tiến trình con.

`src/capture/` quản lý nguồn hình. X11 đọc monitor RandR, tính tọa độ pixel cuối cùng và cố định kích thước nguồn. Wayland dùng ashpd để giữ một phiên ScreenCast và mở một PipeWire remote mới khi GStreamer dựng media. Vòng đời của file descriptor gắn với nguồn của media đó để hỗ trợ kết nối lại.

`src/server.rs` tạo một RTP payloader riêng cho mỗi phiên RTSP ở `/screen`. `src/server/producer.rs` dùng chung pipeline capture/encode giữa các client, nối từng appsrc sau khung truy cập ngẫu nhiên và trả lại tài nguyên khi client cuối ngắt. `src/encoding.rs` chọn encoder, định dạng pixel và parser phát access unit có header ở IDR. CPU dùng I420 với x264/x265. GPU dùng NV12 với NVIDIA NVENC và thử một khung hình trước khi mở listener. GStreamer quản lý các kết nối RTSP. GLib xử lý tín hiệu thoát và theo dõi lúc desktop thu hồi quyền.

Đặc tả và các điều kiện nghiệm thu nằm trong [docs/spec.md](docs/spec.md). Nhật ký xác minh thực tế nằm trong [WORKLOG.md](WORKLOG.md).

Từ 0.2.0, định dạng triển khai là AppImage Type 2 cho Ubuntu Desktop x86_64. `scripts/release-appimage.sh` build bằng Cargo và tạo hai tệp trong `dist/`. `packaging/AppRun` thiết lập môi trường để tiến trình phát tìm được GStreamer, các plugin và scanner trong gói. GTK4, PipeWire, desktop portal và driver dùng phiên bản của hệ điều hành đích. Quy trình build và kiểm tra checksum nằm trong [README](README.md).

Trên Ubuntu 22.04, bước đóng gói gọi `scripts/build-nvcodec.sh` để build plugin GStreamer 1.20 có hỗ trợ preset P4 khi driver NVIDIA chỉ cung cấp preset mới. Gói kèm mã nguồn, bản vá và thư viện mã hóa CPU. Máy build có thể tạo AppImage khi không có GPU. Máy phát chỉ cần GPU NVIDIA và driver NVENC khi người vận hành chọn NVIDIA.

`src/stats.rs` gắn probe ở đầu ra encoder và đếm khoảng trống trong số thứ tự khung ở đầu ra hàng đợi leaky khi bật `--stats`. Timer lấy trạng thái RTSP của các client. GUI nhận các dòng `RTSP stats` từ tiến trình con. Các preset độ phân giải được áp dụng ở caps sau videoscale.

Tab Giám sát nhận thêm các dòng `RTSP monitor` và `RTSP clients`. `src/stats/clients.rs` đọc bộ đếm TCP Linux, các bộ đếm multiudpsink và đối chiếu báo cáo RTCP theo endpoint cùng SSRC. `src/stats/system.rs` quy đổi thời gian CPU của tiến trình sang phần trăm công suất toàn máy theo số CPU logic online và lấy thông tin NVENC ngoài main loop.
