# Làm việc trong screen-rtsp

Trao đổi và viết tài liệu vận hành bằng tiếng Việt. Giữ `Cargo.lock` trong Git.

- Khi đổi hành vi chọn màn hình, phát luồng hoặc thoát chương trình, đối chiếu với [đặc tả](docs/spec.md) và cập nhật lệnh tương ứng trong README.
- Kiểm thử qua CLI và RTSP client. Chạy `cargo fmt --check`, `cargo clippy --locked --all-targets -- -D warnings` và `cargo test --locked`. Khi sửa capture hoặc pipeline, chạy thêm `scripts/acceptance.py` theo README.
- Khi sửa cửa sổ hoặc cách đóng gói, chạy `scripts/gui-acceptance.py` trên chính AppImage vừa tạo. Kiểm tra cả bắt đầu, dừng và đóng cửa sổ trong lúc phát.
- Khi thay plugin GStreamer, cập nhật danh sách trong `packaging/build-appdir.py` và nghiệm thu trên môi trường tách khỏi các plugin của máy build.
- Dùng X11 ảo cho các bài tự động. Khi nghiệm thu trên desktop thật, ghi lại màn hình đã chọn, loại phiên, transport và kết quả quan sát.
- Cập nhật `PROJECT_CONTEXT.md` khi kiến trúc hoặc điều kiện vận hành thay đổi. Ghi kết quả nghiệm thu và hạng mục còn mở vào `WORKLOG.md`.
