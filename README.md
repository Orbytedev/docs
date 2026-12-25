# SUDS v2

Hệ thống publish docs mới cho docs.silabs.com. CLI `docs` đọc Markdown, Doxygen XML và DITA,
tạo package theo docleaf, rồi publish theo docspace.

Thiết kế đầy đủ: [SUDS v2: thiết kế bản 1.0](https://claude.ai/artifact/XgHRUCPi2eioM9TXXc583v).

## Cấu trúc

| Thư mục | Nội dung | Trạng thái |
| --- | --- | --- |
| `schemas/` | JSON Schema của `docleaf.yaml`, `docspace.yaml`, `docspace.lock` và các file JSON trong package | Có |
| `crates/model` | Kiểu dữ liệu chung, là nguồn sinh ra `schemas/` | Có |
| `crates/link` | Đọc `leaf://`, `space://`, `sym://`, chọn đích và kiểm tra trang, anchor, symbol | Có |
| `crates/adapters` | Markdown, Doxygen, DITA | Có Markdown, Doxygen |
| `crates/render` | JSON sang HTML và Markdown | Khung |
| `crates/web` | Web server, dùng chung cho website và `docs serve` | Khung |
| `crates/cli` | Lệnh `docs` | Có `docs build`, `docs check` |
| `tools/no-comments` | Báo lỗi khi code có comment ngoài các ngoại lệ trong `CLAUDE.md` | Có |
| `services/api` | Go: API và worker | Chưa bắt đầu |
| `ui` | TypeScript: tabs, tìm kiếm, menu | Chưa bắt đầu |
| `examples` | Hai docspace mẫu có chung một docleaf, và các link hỏng cài sẵn | Có |

## Chạy trên máy

Cần [rustup](https://rustup.rs). Phiên bản Rust nằm trong `rust-toolchain.toml` và được cài tự động.
Cần thêm [Doxygen](https://www.doxygen.nl/download.html) trên `PATH` để chạy test và đọc docleaf có
nguồn `doxygen`. Cần bản 1.9.8 trở lên; CI dùng bản 1.17.0.

```sh
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all
cargo run -p no-comments
```

Build thử một docleaf mẫu, package nằm ở `dist/bootloader-guide/0.2/`:

```sh
cargo run -p suds-cli -- build examples/docleafs/bootloader-guide
```

Docleaf phải nằm trong git và có remote `origin`, vì package ghi lại repo và commit.

Kiểm tra nội dung và link của mọi docleaf trong một thư mục, không cần mạng hay git:

```sh
cargo run -p suds-cli -- check examples/docleafs/bootloader-guide --root examples
```

`--root` là nơi tìm docleaf và docspace mà link có thể mở; mặc định là thư mục hiện tại. Bỏ đường
dẫn thì kiểm tra hết trong `--root`. Lệnh trên còn báo lỗi ở các link tới `mesh-guide` cho tới khi có
adapter DITA. Exit code: 0 khi không có lỗi, 1 khi có lỗi, 2 khi sai tham số.

### Nguồn Doxygen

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
  (`<Doxyfile>.<chip>.tag` khi docleaf có nhiều chip) vào thư mục docleaf của mình, rồi khai báo `TAGFILES = zigbee-api.tag`. Link được lưu là `sym://` hoặc `leaf://`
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

Đừng sửa tay file trong `schemas/`. Sửa kiểu dữ liệu trong `crates/model`, rồi chạy:

```sh
UPDATE_SCHEMAS=1 cargo test -p suds-model --test schemas schemas_match
```
