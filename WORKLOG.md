# Nhật ký nghiệm thu

## 01/12/2026 · GUI và AppImage 0.2.0

**Bản bàn giao.** Build trên Ubuntu 22.04.5 x86_64. Tệp `dist/screen-rtsp-0.2.0-x86_64.AppImage` có 6.552.056 byte, SHA-256 `803b0f9a74cb0ea12a5de3b1344c94d3f3517cde0b649ac9b208e764d7b9202e`. Tệp checksum đi kèm đã được kiểm tra lại trên bản bàn giao.

| Môi trường | Đã xác minh |
| --- | --- |
| Ubuntu 22.04.5, X11 ảo | Thao tác GUI chọn RIGHT, cấu hình IP, cổng, 15 fps, bitrate. Phục hồi sau lỗi cổng bận, sao chép đúng URL. FFprobe giải mã đúng H.264 320×240 ở 15 fps. Dừng, phát lại, đóng cửa sổ đều giải phóng cổng. |
| Ubuntu 22.04.5, Wayland ảo | Hai màn hình Sway với portal và PipeWire thật. Qua GUI, FFmpeg nhận màu xanh lá ở màn hình đã chọn, sau đó nhận màu xanh dương khi đổi nội dung và kết nối lại. Đóng cửa sổ kết thúc luồng. |
| Ubuntu 24.04.5 x86_64, rootfs riêng | Chạy chính AppImage với GTK 4.14 của Ubuntu 24.04 và bộ GStreamer bên trong gói. Bài GUI chọn đúng màn hình, giải mã RTSP, kiểm tra clipboard, phục hồi lỗi cổng, phát lại và đóng cửa sổ đều đạt. Xvfb, D-Bus thử nghiệm và client quan sát chạy bên ngoài rootfs. |

Đã kiểm tra GUI bị đóng, nhận SIGINT hoặc SIGKILL trong lúc tiến trình con đang chờ portal. Phiên D-Bus của tiến trình con kết thúc ở cả ba trường hợp. Trên X11, ngắt GUI khi đang phát cũng giải phóng cổng. Đã kiểm tra CLI trực tiếp với hai client TCP/UDP và xác nhận gửi SIGTERM riêng cho runtime AppImage ở chế độ giải nén cũng dừng listener.

Kiểm tra định dạng Rust, Clippy với `-D warnings`, ba bài test CLI và kiểm tra tệp desktop đều đạt. Hai lượt chạy script release đồng thời trong một bản sao dự án đều chờ khóa thư mục xuất, sau đó hoàn tất với mã 0. AppImage cuối trong bản sao khớp checksum và trả về phiên bản 0.2.0.

Kernel của môi trường nghiệm thu từ chối mount FUSE. Các bài GUI trên dùng chính AppImage ở chế độ `--appimage-extract-and-run`. Nhấp đúp bằng trình quản lý tệp trên một máy vật lý khác và chọn màn hình qua hộp thoại GNOME Wayland vật lý vẫn chưa được kiểm tra.

## 01/12/2026 · Ubuntu Desktop 22.04.5 x86_64

- Dùng `codebase-design` để xác định phần chọn nguồn và phần phát, `tdd` để kiểm tra qua CLI và client, `writing-for-agents` để soạn hướng dẫn làm việc. Test cổng 0 thất bại với CLI rỗng rồi đạt khi nối bộ phân tích tham số.
- Xvfb chạy hai monitor RandR cạnh nhau. Chọn RIGHT có độ lệch ngang 320 px. FFmpeg nhận xanh lam rồi xanh lá trong cùng phiên, FFprobe đồng thời nhận H.264 đúng 320×480. Đã kiểm tra TCP, UDP, kết nối lại, tên sai, thiếu lựa chọn khi có nhiều màn hình, cổng bận, SIGTERM và giải phóng cổng. Thử riêng SIGINT khi client còn xem cũng đạt.
- Portal trên D-Bus riêng nhận yêu cầu một monitor, xử lý hủy và dừng listener khi nhận tín hiệu thu hồi quyền.
- Trên desktop X11 vật lý, CLI liệt kê DP-6, DP-2 và DP-4. RTSP client dùng TCP trên loopback đã giải mã và hiển thị DP-6 ở 1920×1080. Người dùng xác nhận đúng màn hình và hình cập nhật khi di chuyển cửa sổ. Đã đóng bản xem trước và dừng server với mã 0.
- Wayland trên Sway/wlroots với hai màn hình ảo, portal và PipeWire thật. Backend chọn HEADLESS-2 có kích thước 320×240, màn hình còn lại là 640×480. FFmpeg nhận H.264 30 fps, đo RGB (0, 255, 0). Sau khi ngắt client, đổi màu và kết nối lại, RGB là (0, 0, 249). Hủy chọn màn hình trả mã 1. Chưa nghiệm thu trực quan hộp thoại GNOME Wayland trên màn hình vật lý.
- Rà soát theo hai hướng của `code-review`. Về quy ước, đã ghi transport của lần nghiệm thu vật lý và dùng chung định danh nguồn PipeWire giữa capture và RTSP factory. Về đặc tả, đã ghi điều kiện bố trí X11 cố định và kết quả xác nhận trực tiếp của người dùng.
- Rust 1.100.1 đã build release thành công. `cargo fmt --check`, Clippy với `-D warnings` và ba test CLI đều đạt. Bản release cuối chạy lại thành công bài Xvfb, bài hủy/thu hồi quyền trên D-Bus riêng và bài giải mã hai màu qua Wayland/PipeWire thật.
