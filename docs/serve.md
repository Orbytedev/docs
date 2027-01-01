# Xem docs trên máy (`docs serve`)

```sh
cargo run -p docbinder-cli -- serve examples
```

Mở địa chỉ `http://127.0.0.1:4000/` được in ra, dừng bằng Ctrl+C. Lệnh không cần mạng hay git. Nó build
mọi docleaf dưới thư mục đã cho (mặc định là thư mục hiện tại) và giữ kết quả trong bộ nhớ, nên sửa
file xong phải chạy lại.

- Chỉ nghe ở `127.0.0.1` và chỉ trả lời địa chỉ `127.0.0.1` hoặc `localhost`, để trang web khác trong
  trình duyệt không đọc được docs. Cổng 4000 đang bận thì chọn cổng khác bằng `--port`.
- Menu và `uses` dùng đúng version đang có trên máy. Lệch với `docspace.yaml` thì báo lỗi nhưng vẫn mở.
- Docleaf không thuộc docspace nào nằm ở `/d/<docleaf>/<version>/` và được liệt kê ở trang chủ. Khi chỉ
  có một docleaf và không có docspace, `/` chuyển thẳng tới đó.
- Lỗi trong nguồn được in ra khi khởi động. Link hỏng được in ra khi mở trang có nó, và được đánh dấu
  trên trang.
- Docleaf không build được, chẳng hạn vì máy chưa cài Doxygen hay DITA-OT, được ghi ở dòng
  `not shown:` và không có trong menu. Các docleaf khác vẫn mở.
- Exit code: 0 khi mọi docleaf đều mở được; 1 khi có docleaf không mở được, cổng đang bận hoặc không
  build được docleaf nào; 2 khi thư mục không có docleaf hay docspace; 130 khi bấm Ctrl+C lúc đang build.
