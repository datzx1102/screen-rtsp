# Đặc tả screen-rtsp

Người dùng Ubuntu Desktop chọn một màn hình và phát hình ảnh trực tiếp cho RTSP client. Giao diện điều khiển là CLI. Luồng gồm video H.264.

## Hành vi

1. Trên X11, `list` liệt kê các màn hình hoạt động. `serve --monitor TÊN` chỉ phát màn hình đã chọn. Nếu chỉ có một màn hình, `serve` tự chọn màn hình đó. Khi có nhiều màn hình hoặc tên không tồn tại, CLI hướng dẫn người dùng chọn lại.
2. Trên Wayland, `serve` mở hộp thoại ScreenCast của desktop để người dùng chọn một màn hình. Tài nguyên của phiên chia sẻ được giữ trong thời gian phát. Hủy cấp quyền phải có thông báo và mã thoát khác 0.
3. Mặc định, server nghe tại `rtsp://127.0.0.1:8554/screen`. Người vận hành có thể chọn địa chỉ IP, cổng, tốc độ khung hình và bitrate. Nhiều client có thể xem đồng thời.
4. Ctrl+C hoặc SIGTERM kết thúc server và giải phóng cổng. Lỗi chọn màn hình, lỗi cấu hình và cổng đang được dùng phải báo rõ.

Trên X11, vùng pixel của màn hình được chọn theo bố trí RandR tại thời điểm bắt đầu. Người vận hành dừng phiên phát trước khi cắm, rút hoặc sắp xếp lại màn hình rồi chọn lại theo bố trí mới.

## Điều kiện nghiệm thu

- Qua CLI, phân biệt được lựa chọn hợp lệ và lỗi chọn màn hình.
- Trên X11 ảo, giải mã bằng RTSP client và đối chiếu nội dung hình với màn hình đã chọn. Kiểm tra kết nối đồng thời, kết nối lại và dừng server.
- Trên desktop thật, người dùng chọn màn hình và xác nhận bản xem trước cập nhật khi nội dung thay đổi. Ghi riêng kết quả theo loại phiên.
