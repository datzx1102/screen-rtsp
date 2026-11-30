# Nhật ký nghiệm thu

## 01/12/2026 · Ubuntu Desktop 22.04.5 x86_64

- Dùng `codebase-design` để xác định phần chọn nguồn và phần phát, `tdd` để kiểm tra qua CLI và client, `writing-for-agents` để soạn hướng dẫn làm việc. Test cổng 0 thất bại với CLI rỗng rồi đạt khi nối bộ phân tích tham số.
- Xvfb chạy hai monitor RandR cạnh nhau. Chọn RIGHT có độ lệch ngang 320 px. FFmpeg nhận xanh lam rồi xanh lá trong cùng phiên, FFprobe đồng thời nhận H.264 đúng 320×480. Đã kiểm tra TCP, UDP, kết nối lại, tên sai, thiếu lựa chọn khi có nhiều màn hình, cổng bận, SIGTERM và giải phóng cổng. Thử riêng SIGINT khi client còn xem cũng đạt.
- Portal trên D-Bus riêng nhận yêu cầu một monitor, xử lý hủy và dừng listener khi nhận tín hiệu thu hồi quyền.
- Trên desktop X11 vật lý, CLI liệt kê DP-6, DP-2 và DP-4. RTSP client dùng TCP trên loopback đã giải mã và hiển thị DP-6 ở 1920×1080. Người dùng xác nhận đúng màn hình và hình cập nhật khi di chuyển cửa sổ. Đã đóng bản xem trước và dừng server với mã 0.
- Wayland trên Sway/wlroots với hai màn hình ảo, portal và PipeWire thật. Backend chọn HEADLESS-2 có kích thước 320×240, màn hình còn lại là 640×480. FFmpeg nhận H.264 30 fps, đo RGB (0, 255, 0). Sau khi ngắt client, đổi màu và kết nối lại, RGB là (0, 0, 249). Hủy chọn màn hình trả mã 1. Chưa nghiệm thu trực quan hộp thoại GNOME Wayland trên màn hình vật lý.
- Rà soát theo hai hướng của `code-review`. Về quy ước, đã ghi transport của lần nghiệm thu vật lý và dùng chung định danh nguồn PipeWire giữa capture và RTSP factory. Về đặc tả, đã ghi điều kiện bố trí X11 cố định và kết quả xác nhận trực tiếp của người dùng.
- Rust 1.100.1 đã build release thành công. `cargo fmt --check`, Clippy với `-D warnings` và ba test CLI đều đạt. Bản release cuối chạy lại thành công bài Xvfb, bài hủy/thu hồi quyền trên D-Bus riêng và bài giải mã hai màu qua Wayland/PipeWire thật.
