# Ma trận nghiệm thu

| Tính năng | Ca kiểm thử và tiêu chí đạt | Nơi chạy |
| --- | --- | --- |
| Cấu hình CLI | Giá trị mặc định H.264/CPU, loopback, 30 FPS, 4000 kbit/s. Từ chối cổng, IP, codec, encoder, FPS, bitrate và kích thước sai. Kiểm tra biên x265, ảnh dọc, siêu rộng, dấu ×, hai chiều chẵn. | Rust unit và tests/cli.rs, CI |
| Chọn nguồn X11 | Liệt kê hai monitor RandR, báo thiếu hoặc sai tên, xử lý thiếu DISPLAY. Chọn RIGHT có tọa độ lệch và chỉ nhận màu của RIGHT khi màn hình đổi nội dung. | Rust và scripts/acceptance.py, CI |
| Wayland | Yêu cầu chọn một màn hình qua portal, hủy hộp thoại trả lỗi, thu hồi quyền dừng server. Kiểm tra thêm pixel sau đổi màu và kết nối lại trên Sway/PipeWire. | scripts/portal-acceptance.py trên CI, Sway ở máy nghiệm thu |
| Video 1080p | Mỗi codec có client đầu xem qua TCP. Client thứ hai vào bằng UDP rồi kết nối lại qua TCP. Kiểm tra đúng số byte và đúng màu từ khung đầu tới khung 95 ở mỗi lượt. Bắt lỗi giải mã và nguồn kết thúc sớm. | scripts/acceptance.py, CPU trên CI, thêm --nvidia trên máy có GPU |
| RTP và ghi tệp | Đối chiếu RTP-Info của PLAY với gói đầu, thứ tự gói TCP và nhịp timestamp RTP 90 kHz qua nhiều khung. Ghi MKV bằng FFmpeg, kiểm tra 45 timestamp tăng liên tiếp. | scripts/rtp_timing.py và scripts/acceptance.py |
| Giám sát | Khi có hai client, CLI báo đủ hai transport, kích thước, độ trễ, hàng đợi, FPS, bitrate và CPU trong khoảng 0–100%. GUI nhận RTCP từng client và trở về 0 sau ngắt. Kiểm thử hàng đợi quá tải đối chiếu số khung đầu vào, đầu ra và khung bị bỏ. | Rust, CLI và GUI, CI |
| GUI và vòng đời | Chuyển tab, cấu hình codec/encoder, Gốc/720p/1080p/tùy chỉnh, sửa kích thước lẻ, sao chép URL. Phục hồi khi cổng bận, dừng, phát lại và đóng khi đang xem phải giải phóng cổng. | scripts/gui-acceptance.py trên AppImage, CI và máy có GPU |
| Triển khai | Build AppImage, kiểm tra phiên bản, SHA-256, chạy CLI và GUI trên chính gói. Kiểm tra nhập version đúng/sai, giữ version dependency và xử lý Cargo.lock thiếu gói gốc. | Unit Python và workflow Test and release |
| Tương thích máy đích | Chạy AppImage trong Ubuntu 24.04 x86_64 tách khỏi thư viện build. Trên máy NVIDIA đối chiếu codec và PID trong nvidia-smi. Khi ẩn GPU, yêu cầu NVENC phải trả lỗi trước khi báo URL. | Máy nghiệm thu |
| Desktop vật lý | Chọn đúng màn hình, chuyển động trên màn hình phải xuất hiện ở client. Trên GNOME Wayland, người dùng cấp quyền qua hộp thoại của desktop. | Nghiệm thu trực tiếp |

Chạy các lệnh trong [README](../README.md). Kết quả theo phiên bản và các giới hạn đã quan sát nằm trong [nhật ký nghiệm thu](../WORKLOG.md).
