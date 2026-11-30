# Nhật ký nghiệm thu

## 01/12/2026 · Ubuntu Desktop 22.04.5 x86_64

- Dùng `codebase-design` để xác định phần chọn nguồn và phần phát, `tdd` để kiểm tra qua CLI và client, `writing-for-agents` để soạn hướng dẫn làm việc. Test cổng 0 thất bại với CLI rỗng rồi đạt khi nối bộ phân tích tham số.
- Xvfb chạy hai monitor RandR cạnh nhau. Chọn RIGHT có độ lệch ngang 320 px. FFmpeg nhận xanh lam rồi xanh lá trong cùng phiên, FFprobe đồng thời nhận H.264 đúng 320×480. Đã kiểm tra TCP, UDP, kết nối lại, tên sai, thiếu lựa chọn khi có nhiều màn hình, cổng bận, SIGTERM và giải phóng cổng. Thử riêng SIGINT khi client còn xem cũng đạt.
- Portal trên D-Bus riêng nhận yêu cầu một monitor, xử lý hủy và dừng listener khi nhận tín hiệu thu hồi quyền.
- Trên desktop X11 vật lý, CLI liệt kê DP-6, DP-2 và DP-4. RTSP client trên loopback đã giải mã và hiển thị DP-6 ở 1920×1080.
