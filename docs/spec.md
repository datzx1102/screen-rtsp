# Đặc tả screen-rtsp

Người dùng Ubuntu Desktop chọn một màn hình và phát video H.264 hoặc H.265 (HEVC) trực tiếp cho RTSP client. Có thể thao tác bằng cửa sổ GTK hoặc bằng CLI.

## Hành vi

1. Trên X11, `list` liệt kê các màn hình hoạt động. `serve --monitor TÊN` chỉ phát màn hình đã chọn. Nếu chỉ có một màn hình, `serve` tự chọn màn hình đó. Khi có nhiều màn hình hoặc tên không tồn tại, CLI hướng dẫn người dùng chọn lại.
2. Trên Wayland, `serve` mở hộp thoại ScreenCast của desktop để người dùng chọn một màn hình. Tài nguyên của phiên chia sẻ được giữ trong thời gian phát. Hủy cấp quyền phải có thông báo và mã thoát khác 0.
3. Mặc định, server nghe tại `rtsp://127.0.0.1:8554/screen`. Người vận hành có thể chọn địa chỉ IP, cổng, tốc độ khung hình và bitrate. Nhiều client có thể xem đồng thời. Client vào muộn hoặc kết nối lại phải nhận đúng hình từ khung giải mã đầu tiên trong khi các client khác tiếp tục xem.
4. Ctrl+C hoặc SIGTERM kết thúc server và giải phóng cổng. Lỗi chọn màn hình, lỗi cấu hình và cổng đang được dùng phải báo rõ.
5. Chuẩn video và thiết bị mã hóa được chọn độc lập qua GUI hoặc hai cờ `--codec h264|h265`, `--encoder cpu|nvidia`. Khi bỏ qua cả hai, luồng là H.264 mã hóa trên CPU, kể cả trên máy có GPU NVIDIA.
6. Khi chọn NVIDIA, server phải dùng NVENC và báo lỗi trước khi công bố URL nếu không thể mở phiên mã hóa. CPU phải hoạt động trên máy thiếu GPU hoặc driver NVIDIA.

Trên X11, vùng pixel của màn hình được chọn theo bố trí RandR tại thời điểm bắt đầu. Người vận hành dừng phiên phát trước khi cắm, rút hoặc sắp xếp lại màn hình rồi chọn lại theo bố trí mới.

## Giao diện và bản phát hành

- Khi mở ứng dụng, cửa sổ cho phép chọn màn hình, IP lắng nghe, cổng, chuẩn video, bộ mã hóa, tốc độ khung hình và bitrate. Người dùng chủ động bắt đầu phát. Trên Wayland, desktop mở hộp thoại chọn màn hình sau thao tác bắt đầu.
- Khi server lắng nghe thành công, cửa sổ hiển thị địa chỉ để người xem kết nối. Nếu khởi động thất bại, người dùng đọc được nguyên nhân và có thể chỉnh cấu hình rồi thử lại trong cùng cửa sổ.
- Người dùng có thể dừng luồng hoặc đóng cửa sổ để kết thúc phiên phát. Sau khi dừng, có thể đổi màn hình hoặc cổng rồi phát tiếp.
- Script release tạo AppImage và SHA-256 cho Ubuntu Desktop x86_64. Nhấp đúp mở GUI. Các lệnh CLI vẫn dùng được qua chính tệp AppImage.

Tab Cài đặt và CLI cho phép giữ độ phân giải gốc, xuất 1920×1080 / 1280×720 hoặc nhập kích thước chẵn theo tỷ lệ bất kỳ. Tab Giám sát hiển thị kích thước thực, thời gian phiên, tổng gửi, CPU/NVENC, hàng đợi, độ trễ encoder và chi tiết TCP/UDP, trạng thái, IP, thời gian, báo cáo RTCP của từng client. GUI hiển thị mỗi giây số client đang PLAY, tốc độ khung và bitrate video thực đo, cùng số khung bị bỏ do hàng đợi quá tải từ đầu phiên. Dừng phát sẽ ẩn dòng thống kê.

## Điều kiện nghiệm thu

- Qua CLI, phân biệt được lựa chọn hợp lệ và lỗi chọn màn hình.
- Trên X11 ảo, giải mã bằng RTSP client và đối chiếu nội dung hình với màn hình đã chọn. Kiểm tra kết nối đồng thời, kết nối lại và dừng server.
- Giải mã đúng codec cho cả bốn tổ hợp H.264/H.265 trên CPU/NVIDIA. Trên máy có NVENC, đối chiếu phiên encode với PID của server và chuẩn video do driver báo.
- Trên desktop thật, người dùng chọn màn hình và xác nhận bản xem trước cập nhật khi nội dung thay đổi. Ghi riêng kết quả theo loại phiên.
- Mở GUI từ AppImage trên màn hình ảo, cấu hình và bắt đầu phát, xác minh bằng RTSP client, sau đó kiểm tra cổng được giải phóng khi dừng và khi đóng cửa sổ.
- Kiểm tra bản phát hành ở một môi trường Ubuntu tách khỏi thư viện và công cụ build. Ghi rõ phiên bản Ubuntu, kiến trúc và phần cứng/desktop được mô phỏng trong lần chạy này.
