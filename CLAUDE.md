# SUDS v2

Hệ thống publish docs mới, thay cho docs.silabs.com. CLI `docs` (Rust) đọc Markdown, Doxygen XML và
DITA, tạo package theo docleaf, rồi publish theo docspace.

- Thiết kế: https://claude.ai/artifact/XgHRUCPi2eioM9TXXc583v. Nếu code và thiết kế khác nhau, hỏi
  lại thay vì tự chọn.
- Cấu trúc thư mục và phần nào đã làm: `README.md`.

## Lệnh

```sh
cargo test --workspace --locked
cargo test -p suds-link --test resolve        # một file test
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo fmt --all
UPDATE_SCHEMAS=1 cargo test -p suds-model --test schemas schemas_match   # sinh lại schemas/
```

CI chạy `fmt --check`, `clippy` và `test`. Chạy cả ba trước khi push.

## Khái niệm

- **Docspace:** mục lục của một sản phẩm, có version (`docspace.yaml`).
- **Docleaf:** một chương độc lập, có ID và version riêng (`docleaf.yaml`). Một docleaf có thể nằm
  trong nhiều docspace.
- **Lock:** version và hash chính xác của các docleaf trong một docspace đã publish. CLI sinh ra,
  không sửa tay.
- **Docspace chính** (`primary_docspace`): nơi docleaf có URL gốc, và là đích dự phòng của link.

## Quy tắc phải giữ

- Docleaf version mới không được làm thay đổi docspace đã publish. Team sở hữu docspace phải duyệt
  trước.
- Package là bất biến, và build hai lần phải cho kết quả giống hệt nhau. Không ghi thời gian build
  hay đường dẫn tuyệt đối vào package, và luôn sắp xếp danh sách file.
- Link trong package lưu ở dạng chưa giải quyết (`Ref`), vì đích phụ thuộc docspace đang đọc.
- Gặp khối nội dung lạ hoặc link hỏng thì báo lỗi, không bỏ qua. Lệnh chưa làm xong phải trả về
  exit code khác 0.
- Kiểm tra docs trong PR từ fork không được cần secret.

## Link nội bộ

Cả ba nguồn dùng chung `leaf://<docleaf>/<trang>#<anchor>`,
`space://<docspace>@<version>/<docleaf>/<trang>` và `sym://<docleaf>/<tên>?chip=<chip>`.

`leaf://` và `sym://` lấy nơi đầu tiên có docleaf đích:

1. Chính docleaf đang đọc.
2. Docspace đang đọc.
3. Các docspace trong `uses`, theo thứ tự đã ghi.
4. Docspace chính của docleaf đích, bản `latest`.
5. Không có thì báo lỗi.

Đọc địa chỉ và chọn đích chỉ làm trong `crates/link`; nơi khác gọi crate này, không viết lại.

## Bẫy của tool ngoài

- Doxygen để nguyên `[x](leaf:tên)` thành chữ thường mà không báo lỗi, nên bắt buộc có `//`.
- Doxygen chỉ cảnh báo khi `@ref` sai tên, và XML mất link. Phải đọc cảnh báo và coi là lỗi.
- DITA-OT cho ra `<xref>` không có `href` khi `keyref` sai tên, và vẫn kết thúc thành công. Coi mọi
  `<xref>` không có `href` là lỗi.
- Peer map của DITA làm mất đích của link. Dùng `keydef` với `href="leaf://…"`, `scope="external"`,
  `format="html"`.

## Cách viết code

- Kiểu dữ liệu trong `crates/model` là nguồn của `schemas/`. Không sửa tay `schemas/`; sửa kiểu rồi
  sinh lại. API (Go) và UI (TypeScript) dựa vào các schema này, nên đổi schema là đổi hợp đồng chung.
- Kiểu đọc từ file dùng `deny_unknown_fields`. ID, version và tên trang dùng `Id`, `Version`,
  `PageId`, không dùng `String`.
- Code, comment và thông báo lỗi viết bằng tiếng Anh. README và tài liệu viết bằng tiếng Việt, giữ
  thuật ngữ tiếng Anh.
- Viết test trước. Quy tắc link mới thì thêm dòng vào bảng trong `crates/link/tests/`.
- Nội dung trong `examples/` là giả. Link trong `examples/docleafs` phải luôn đúng; link hỏng để
  trong `examples/broken` và ghi vào bảng trong `examples/README.md`.

## Đang giả định, chưa được xác nhận

Team bảo trì được Rust; dùng AWS (S3, CloudFront); bản 1.0 không có docs private; bộ DITA không có
DTD riêng. Chưa làm API hay cloud trước khi bản chạy trên máy hoàn thành.
