# Làm việc trong screen-rtsp

Trao đổi và viết tài liệu vận hành bằng tiếng Việt. Giữ `Cargo.lock` trong Git.

- Khi đổi hành vi chọn màn hình, phát luồng hoặc thoát chương trình, đối chiếu với [đặc tả](https://github.com/datzx1102/screen-rtsp/wiki/Dac-ta). README hướng dẫn tải và sử dụng qua liên kết Releases mới nhất và tên AppImage độc lập với phiên bản.
- Chạy `scripts/lint.sh`, `cargo test --locked` và `python3 -m unittest discover -s scripts`. Khi sửa capture hoặc pipeline, kiểm tra qua CLI và RTSP client bằng `scripts/acceptance.py`. [Lệnh nghiệm thu và ma trận kiểm thử](https://github.com/datzx1102/screen-rtsp/wiki/Kiem-thu)
- Khi sửa cửa sổ hoặc đóng gói, chạy `scripts/gui-acceptance.py` trên AppImage vừa tạo. Kiểm tra bắt đầu, dừng và đóng cửa sổ trong lúc phát.
- Khi thay plugin GStreamer, cập nhật danh sách trong `packaging/build-appdir.py` và nghiệm thu trong môi trường tách khỏi các plugin của máy build.
- Dùng X11 ảo cho bài tự động. Khi nghiệm thu trên desktop thật, ghi lại màn hình, loại phiên, transport và kết quả quan sát trong [nhật ký nghiệm thu](https://github.com/datzx1102/screen-rtsp/wiki/Nhat-ky-nghiem-thu).
- Cập nhật Wiki khi kiến trúc hoặc điều kiện vận hành thay đổi. [Kiến trúc](https://github.com/datzx1102/screen-rtsp/wiki/Kien-truc) · [Cấu hình luồng](https://github.com/datzx1102/screen-rtsp/wiki/Cau-hinh-luong)
