# Nhật ký nghiệm thu

## 01/12/2026 · Nghiệm thu toàn bộ 0.3.6

- Bài hồi quy 1080p mới thất bại trên AppImage 0.3.5 khi H.265/CPU nhận khung phụ thuộc ngay sau khi client UDP vào giữa phiên. Bản 0.3.6 dùng một encoder, một bộ đóng gói RTP cho từng client và bắt đầu từ khung truy cập ngẫu nhiên có header.
- Chạy lại nguồn đổi màu mỗi 300 ms trên X11 ảo 1920×1080 ở 30 FPS. Với từng tổ hợp H.264/H.265 trên CPU/RTX A4000, client TCP đầu tiên nhận đúng màu 420/420 khung, client UDP vào muộn 95/95, client TCP kết nối lại 95/95. Cả 12 lượt không có lỗi giải mã. Driver xác nhận cả phiên H.264 và H.265 của tiến trình server. Ẩn GPU khiến yêu cầu NVENC báo lỗi trước khi công bố URL.
- 7 unit test Rust, 4 test CLI và 6 unit test Python đạt. Chạy rustfmt, Clippy, ShellCheck, Flake8 và kiểm tra tệp desktop đạt. Bài version phát hành phát hiện Cargo.toml từng bị sửa khi Cargo.lock sai. Script hiện xác minh cả hai tệp trước khi cập nhật.
- X11 kiểm tra chọn màn hình, cổng bận, đổi màu, concurrent TCP/UDP, reconnect, nhịp RTP, thống kê khi có hai client và SIGTERM. GUI AppImage trên Ubuntu 22.04 x86_64 đạt trên CPU/NVENC. GUI của cùng gói trên rootfs Ubuntu 24.04.5 đạt bằng CPU, có kiểm tra hai tab, kích thước tùy chỉnh và RTCP của hai client. GUI tự động dùng Xvfb, AppImage chạy ở chế độ giải nén.
- Portal D-Bus kiểm tra hủy và thu hồi quyền. Qua Sway/PipeWire thật với màn hình ảo, AppImage phát 408×306, giải mã RGB (0,254,0) rồi (0,0,252) sau khi đổi màu và kết nối lại. Lượt này chưa nghiệm thu trực quan trên GNOME Wayland vật lý.
- Với FFmpeg 4.4.2, libavformat trả PTS đầu là AV_NOPTS_VALUE trước bước dò luồng, rồi suy ra 0,200 s trước 0,033 s sau bước dò mặc định. Kiểm tra RTP độc lập đối chiếu PLAY, thứ tự gói và timestamp thật. Cách ghi trong README dùng `-analyzeduration 1 -probesize 32`; tệp MKV 2 giây có đúng 60 timestamp tăng dần ở cả hai codec trên TCP/UDP.

## 01/12/2026 · Rà soát luồng nhiều người xem trên AppImage local 0.3.5

Đã phát từ Xvfb 1920×1080 ở 30 FPS, đổi màu nền mỗi 300 ms và dùng cổng loopback riêng. Với mỗi tổ hợp H.264/H.265 và CPU/NVENC (RTX A4000), client TCP đầu tiên giải mã 420 khung. Trong lúc đó, client thứ hai vào bằng UDP lấy 95 khung, ngắt rồi kết nối lại bằng TCP lấy thêm 95 khung. Để tách việc kiểm tra hình ra khỏi việc kiểm tra timestamp, phép đếm đặt lại PTS sau bộ giải mã và giữ nguyên mỗi khung đầu ra bằng `-vsync 0`.

- **H.265 khi vào giữa phiên.** FFmpeg 4.4.2 báo `Could not find ref with POC` trên cả hai encoder. Đối chiếu bốn góc của ảnh RGB thu nhỏ với ba màu nguồn cho thấy 6/95 khung sai ở đầu lượt kết nối lại bằng TCP trên CPU. Với NVENC, 13/95 khung sai khi vào bằng UDP và 7/95 khung sai khi vào lại bằng TCP. Cả hai client H.265 theo dõi từ đầu đều có 420/420 khung đúng màu. Hạng mục mở là bảo đảm người xem mới nhận được khung truy cập ngẫu nhiên giải mã độc lập trước các khung phụ thuộc.
- **Timestamp H.264 đầu phiên.** Phép kiểm tra pixel H.264 đạt đủ 420 + 95 + 95 khung trên mỗi encoder. Khi giữ PTS gốc, FFprobe 4.4.2 đọc hai mốc đầu khoảng 0,200 s rồi 0,033 s. FFmpeg với `-xerror -vsync 0 -f framemd5` dừng sau một khung vì DTS lùi trên CPU và NVENC. Mẫu RTP/TCP kiểm tra trực tiếp có timestamp khung tăng 2999–3001 tick trên đồng hồ 90 kHz và số thứ tự gói liên tục. Một server GStreamer tối giản cũng cho kết quả FFprobe tương tự với gói FFmpeg của Ubuntu 22.04. Nguyên nhân của chênh lệch ở phía đọc timestamp vẫn cần xác minh.
- **Bài nghiệm thu có thể báo đạt sớm.** `check_h264_keyframes` chỉ kiểm tra mã thoát. FFmpeg trả mã 0 khi nguồn chỉ có ba khung dù lệnh yêu cầu 95 khung. Bài 1080p hiện chỉ chạy H.264/CPU và nối TCP, UDP lần lượt. Ở bài hai client, FFprobe chỉ xác minh metadata của client UDP. Cần đếm khung đã giải mã và đối chiếu pixel của chính client vào muộn ngay từ khung đầu.

## 01/12/2026 · Khôi phục H.264 trên DP-6 trong 0.3.5

Đã tái hiện lỗi khung hỏng trên TCP và UDP ở v0.3.3 khi phát H.264/CPU từ DP-6 ở 1920×1080. Bài hồi quy 1080p với FFmpeg -xerror thất bại trên AppImage cũ. Đổi khoảng chèn SPS/PPS của rtph264pay sang một giây để tránh chèn giữa các slice của cùng khung IDR. Sau khi chuyển cổng 8554 sang AppImage local 0.3.5, FFmpeg giải mã sạch 120 khung cho mỗi transport trên DP-6 thật, GStreamer nhận 1920×1080 ở 30 FPS.

## 01/12/2026 · CPU tiến trình trên thang toàn máy 0.3.4

Kiểm thử quy đổi CPU trên máy 8 CPU logic, bao gồm trường hợp dùng nhiều lõi, bão hòa và không lấy được số CPU online. Sáu kiểm thử Rust, fmt và Clippy đạt. Trên X11 ảo, CLI in đủ chỉ số luồng, hệ thống và hai client TCP/UDP với báo cáo RTCP; CPU tiến trình trong lần chạy này từ 2,8% đến 3,4%. Đã xác minh SHA-256 và nghiệm thu hai tab của AppImage local.

## 01/12/2026 · Hai tab, độ phân giải tùy chỉnh và giám sát 0.3.3

Đã chạy Rust fmt, Clippy, năm kiểm thử Rust và bộ kiểm tra CLI TCP/UDP cho H.264/H.265 trên CPU/NVIDIA. GUI từ AppImage chuyển được giữa hai tab. Đã giải mã đúng 880×312 và ba preset, từ chối chiều lẻ 881×312, rồi phát lại được trong cùng cửa sổ. Hai client GStreamer trên loopback, một UDP và một TCP, nhận số đo mất gói và jitter riêng sau khi gửi RTCP. GUI cập nhật số client, FPS, bitrate, tổng gửi, kích thước thực, CPU, NVENC, hàng đợi và độ trễ encoder. Trên Wayland ảo, PipeWire phát 408×306 và FFmpeg nhận đúng màu sau khi ngắt, đổi nội dung rồi kết nối lại. Bản local chạy bằng chế độ giải nén AppImage.

## 01/12/2026 · Độ phân giải và thống kê 0.3.2

GUI AppImage chạy trên X11 ảo đã phát nguồn 320×240 ở kích thước gốc, 1280×720 và 1920×1080. FFprobe xác minh kích thước đầu ra và giải mã hình. Hai client FFmpeg chạy đồng thời cho thấy GUI chuyển từ 0 đến 1, 2 rồi về 0 khi đóng client. Trong lúc xem, FPS và bitrate đo được đều dương. Đã thử CPU và NVIDIA NVENC, H.264 và H.265. Bài CLI riêng kiểm tra cả bốn tổ hợp qua TCP/UDP, pixel, kết nối lại và đóng cổng. Bài kiểm thử hàng đợi làm chậm đầu ra, kiểm tra có khung thực sự bị bỏ và tổng số khung ra cùng số bị bỏ bằng 100 khung đầu vào. Đã xác minh checksum AppImage local và phiên bản 0.3.2.

## 01/12/2026 · H.265 và NVIDIA NVENC trong 0.3.0

AppImage Ubuntu Desktop x86_64 có 15.276.536 byte. SHA-256 của tệp trong `dist/` là `5ab45338849e10beda2f4f589bdbd1d64672ae657fbc4c3b9f357b22798db11a`. Đã đối chiếu bằng `sha256sum -c`. Script release đã tạo gói trên Ubuntu 22.04 khi môi trường build không thấy GPU.

| Môi trường | Kết quả |
| --- | --- |
| X11 ảo trên Ubuntu 22.04, AppImage | CLI mặc định phát H.264 trên CPU. Cả bốn tổ hợp H.264/H.265 và CPU/NVIDIA đều phát đúng màn hình RIGHT 320×480. FFprobe nhận đúng codec qua UDP trong khi FFmpeg xem qua TCP. FFmpeg nhận màu đổi từ xanh lam sang xanh lá và kết nối lại thành công. Cổng bận có lỗi và SIGTERM đóng listener. |
| NVIDIA RTX A4000, driver 595.99.02 | Trong lúc client xem, `nvidia-smi encodersessions` báo H.264 cho PID 231000 và H.265 cho PID 231254, đều ở 320×480. Đối chiếu `/proc/<pid>/cmdline` cho thấy đó là hai tiến trình `screen-rtsp serve --encoder nvidia` với codec tương ứng. |
| GUI trên X11 ảo | Mặc định H.264/CPU. Chọn H.265/CPU, H.265/NVENC rồi H.264/NVENC ngay trong cùng cửa sổ. FFprobe giải mã được cả bốn ở 320×240, 15 fps. Đổi cấu hình sau khi dừng, sao chép URL, phục hồi lỗi cổng bận và đóng cửa sổ đều đạt. |
| GUI trên Wayland ảo | Dùng Sway với hai màn hình, portal và PipeWire thật. FFprobe nhận HEVC ở cả chế độ CPU và NVENC. Đổi màu màn hình đã chọn rồi kết nối lại, FFmpeg nhận đúng màu mới. Đóng GUI giải phóng cổng. |
| Ubuntu 24.04.5, rootfs riêng không thấy GPU | Chạy chính AppImage qua GUI với GTK của Ubuntu 24.04 và plugin của gói. FFprobe giải mã đúng H.264 và H.265 bằng CPU. Với cả hai chuẩn, yêu cầu NVENC trả mã 1 và thông báo nguyên nhân trước khi mở cổng. |

Plugin NVENC trong AppImage dùng được với driver chỉ cung cấp các preset P1–P7. Đã thử tái sử dụng cùng cache GStreamer khi ẩn GPU, cho hiện lại rồi ẩn lần nữa. Với GStreamer 1.24.2 nguyên bản của Ubuntu 24.04, đã thử riêng hai bộ mã hóa CUDA H.264/H.265 trên cùng RTX A4000, mỗi bộ mã hóa hoàn thành pipeline RTP năm khung hình.

`cargo fmt --check`, Clippy với `-D warnings` và bốn bài kiểm thử CLI đều đạt. Bài portal riêng xác minh hủy chọn và thu hồi quyền. AppImage chạy bằng `--appimage-extract-and-run` vì môi trường thử chặn FUSE. Lần nghiệm thu này dùng màn hình ảo và GPU thật. Kết quả đối chiếu màn hình DP-6 với người dùng được ghi trong lần nghiệm thu X11 vật lý bên dưới.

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
