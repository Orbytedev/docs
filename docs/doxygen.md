# Nguồn Doxygen

`docs` chạy `doxygen` trong thư mục có `Doxyfile` và không ghi gì vào thư mục nguồn. Mỗi nội dung sau
là một trang:

| Trong code | ID trang |
| --- | --- |
| `@defgroup radio` | `radio` |
| File header có mô tả, hoặc có symbol có mô tả mà không thuộc group nào | Đường dẫn từ `Doxyfile`, như `include/radio.h` |
| `@page setup`, `@mainpage` | `setup`, `index` |

Anchor của symbol là tên symbol. Ảnh, công thức, biểu đồ, HTML viết tay và class C++ chưa được hỗ trợ
và là lỗi.

- Link: `@leaf{<docleaf>/<trang>#<anchor>,chữ}` và `@space{<docspace>@<version>/<docleaf>/<trang>,chữ}`
  dùng được mà không cần khai báo trong `Doxyfile`. Dấu phẩy trong chữ viết là `\,`.
- `@ref` tới docleaf API khác: chép file `assets/<Doxyfile>.tag` trong package của docleaf đó
  (`<Doxyfile>.<chip>.tag` khi docleaf có nhiều chip) vào thư mục docleaf của mình, rồi khai báo `TAGFILES = sensor-api.tag`. Link được lưu là `sym://` hoặc `leaf://`
  tới docleaf nguồn, nên phần sau dấu `=` của `TAGFILES` không được dùng. Tag file không do `docs build`
  tạo ra là lỗi. Tên có trong chính docleaf luôn được chọn trước tên trong tag file.
- Link viết như `[x](leaf:tên)` hay `[](leaf://tên)` bị Doxygen để nguyên thành chữ, nên là lỗi. Muốn
  viết đúng chuỗi đó thì đặt trong dấu backtick.
- Cảnh báo của Doxygen được báo lại kèm file và dòng. `@ref`, `@link`, `@copydoc` sai tên và file
  `@include` không tìm thấy là lỗi.
- `Doxyfile` không được chạy chương trình khác: `INPUT_FILTER`, `FILTER_PATTERNS`,
  `FILE_VERSION_FILTER` và `CITE_BIB_FILES` bị bỏ qua kèm cảnh báo.
- `INPUT`, `@INCLUDE`, `TAGFILES`, `EXAMPLE_PATH`, `IMAGE_PATH`, `INCLUDE_PATH` và mọi file được `@include` hay
  `#include` phải nằm trong thư mục docleaf. File có thật ở ngoài là lỗi.
