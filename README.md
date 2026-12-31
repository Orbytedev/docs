# SUDS v2

Hệ thống publish docs mới. CLI `docs` đọc Markdown, Doxygen XML và DITA,
tạo package theo docleaf, rồi publish theo docspace.

Thiết kế đầy đủ: [SUDS v2: thiết kế bản 1.0](https://claude.ai/artifact/XgHRUCPi2eioM9TXXc583v).

## Cấu trúc

| Thư mục | Nội dung | Trạng thái |
| --- | --- | --- |
| `schemas/` | JSON Schema của `docleaf.yaml`, `docspace.yaml`, `docspace.lock` và các file JSON trong package | Có |
| `crates/model` | Kiểu dữ liệu chung, là nguồn sinh ra `schemas/` | Có |
| `crates/link` | Đọc `leaf://`, `space://`, `sym://`, chọn đích và kiểm tra trang, anchor, symbol | Có |
| `crates/adapters` | Markdown, Doxygen, DITA | Có |
| `crates/render` | JSON sang HTML và Markdown | Có |
| `crates/web` | Web server, dùng chung cho website và `docs serve` | Có |
| `crates/cli` | Lệnh `docs` | Có `docs build`, `docs check`, `docs serve`, và test nghiệm thu Prototype |
| `tools/no-comments` | Báo lỗi khi code có comment ngoài các ngoại lệ trong `CLAUDE.md` | Có |
| `tools/release` | Chuẩn bị bản release, kiểm tra version, changelog, tag và file đã phát hành; xem [docs/release.md](docs/release.md) | Có |
| `tools/offline.sh` | Chạy một lệnh khi đã chặn mạng (Linux) | Có |
| `services/api` | Go: API và worker | Chưa bắt đầu |
| `ui` | TypeScript: tabs, tìm kiếm, menu | Có tabs và menu; xem [ui/README.md](ui/README.md) |
| `examples` | Hai docspace mẫu có chung một docleaf, và các link hỏng cài sẵn | Có |

**Prototype đã xong:** chạy trên máy với hai docspace mẫu có chung một docleaf, link đúng theo docspace
đang đọc. API, cloud và việc build, đăng bản phát hành thuộc MVP, chưa làm.

Test nghiệm thu nằm ở `crates/cli/tests/prototype.rs`. CI chạy toàn bộ test Rust khi đã chặn mạng.
Để làm giống CI trên Linux, build test trước rồi chạy:

```sh
cargo test --workspace --locked --no-run
sudo --preserve-env tools/offline.sh env "PATH=$PATH" cargo test --workspace --locked --offline
```

## Chạy trên máy

Cần [rustup](https://rustup.rs). Phiên bản Rust nằm trong `rust-toolchain.toml` và được cài tự động.
Cần thêm [Doxygen](https://www.doxygen.nl/download.html) trên `PATH` để chạy test và đọc docleaf có
nguồn `doxygen`. Cần bản 1.9.8 trở lên; CI dùng bản 1.17.0.
Tương tự với nguồn `dita`: cần lệnh `dita` của [DITA-OT](https://www.dita-ot.org/download) 4.4 trở lên
trên `PATH`, và Java 17 trở lên. CI dùng bản 4.4. Đặt `ANT_OPTS=-XX:TieredStopAtLevel=1` thì test DITA
chạy nhanh hơn. Chưa thử DITA-OT trên Windows.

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

Mỗi trang có ba bản: `pages/<id>.json`, `html/<id>.html` và `md/<id>.md`. Link nội bộ trong HTML ở dạng
`<a data-ref="leaf://…">` và ảnh ở dạng `<img data-asset="…">`, vì địa chỉ thật phụ thuộc docspace đang
đọc và nơi lưu package. `suds_render::fill_links` và `fill_assets` điền chúng khi đọc.

Docleaf phải nằm trong git và có remote `origin`, vì package ghi lại repo và commit.

Kiểm tra nội dung và link của mọi docleaf trong một thư mục, không cần mạng hay git:

```sh
cargo run -p suds-cli -- check examples/docleafs/bootloader-guide --root examples
```

`--root` là nơi tìm docleaf và docspace mà link có thể mở; mặc định là thư mục hiện tại. Bỏ đường
dẫn thì kiểm tra hết trong `--root`. Exit code: 0 khi không có lỗi, 1 khi có lỗi, 2 khi sai tham số.

### Xem docs trên máy

```sh
cargo run -p suds-cli -- serve examples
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

### Nguồn DITA

`docs` chạy DITA-OT trong một thư mục tạm và không ghi gì vào thư mục nguồn. Mỗi file topic có trong map
là một trang. ID trang là đường dẫn từ thư mục có map, bỏ đuôi file; topic nằm ngoài thư mục đó thì tính
từ thư mục docleaf. Menu lấy theo cây `topicref`, kể cả map lồng nhau.

- Hỗ trợ topic, concept, task và reference với DTD chuẩn của OASIS. File phải là UTF-8.
- Anchor là `id` của topic và của section có tiêu đề; section không có `id` thì lấy theo tiêu đề. Link tới
  phần tử khác, như `table` hay `li`, mở tiêu đề gần nhất phía trên nó.
- Link sang docleaf khác: `href="leaf://…"` với `scope="external"` và `format="html"`, viết trong `xref`
  hoặc trong `keydef`. `xref` để trống chữ thì hiện `linktext` của key, không có thì hiện tiêu đề của đích.
- Phần tử chưa hỗ trợ là lỗi, như `fn`, `lq`, `glossentry`, `hazardstatement`, `required-cleanup`,
  `syntaxdiagram`, `svg` và `mathml`. `draft-comment`, `indexterm` và `prolog` bị bỏ qua, vì chúng không
  dành cho người đọc.
- Menu chỉ chứa được trang. `topichead` bị bỏ kèm cảnh báo và các topic bên trong lên một cấp; `topicref`
  tới URL ngoài hay file không phải DITA là lỗi, trừ khi có `toc="no"`.
- Hàng trong bảng thiếu ô là cảnh báo, vì DITA-OT làm mất `colname` và ô có thể lệch cột.
- Hai topic chỉ khác nhau ở đuôi file, như `a.dita` và `a.xml`, trùng ID trang và là lỗi.
- Mọi file mà DITA-OT đọc, kể cả qua `conref` và `coderef`, phải nằm trong thư mục docleaf. Entity đọc
  file khác và DTD riêng là lỗi.

Đừng sửa tay file trong `schemas/`. Sửa kiểu dữ liệu trong `crates/model`, rồi chạy:

```sh
UPDATE_SCHEMAS=1 cargo test -p suds-model --test schemas schemas_match
```

## License

[MIT](LICENSE).
