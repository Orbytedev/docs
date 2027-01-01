# Docbinder

Hệ thống publish docs mới. CLI `docs` (Rust) đọc Markdown, Doxygen XML và
DITA, tạo package theo docleaf, rồi publish theo docspace.

- Thiết kế: `docs/design.md`. Nếu code và thiết kế khác nhau, hỏi
  lại thay vì tự chọn.
- Cấu trúc thư mục và phần nào đã làm: `README.vi.md`.

## Lệnh

```sh
cargo test --workspace --locked
cargo test -p docbinder-link --test resolve        # một file test
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo fmt --all
RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --locked
cargo deny --all-features --locked check       # advisory, license, source; cần cài cargo-deny
cargo about generate --frozen -m crates/cli/Cargo.toml -o THIRD-PARTY-LICENSES.md about.hbs   # sau khi đổi dependency
cargo run --locked -p no-comments              # tìm comment không được phép
cargo run --locked -p docbinder-release -- check    # version và CHANGELOG.md khớp nhau
UPDATE_SCHEMAS=1 cargo test -p docbinder-model --test schemas schemas_match   # sinh lại schemas/
```

CI chạy `fmt --check`, `no-comments`, `clippy`, `doc`, `test` và `cargo deny`. Chạy `fmt --check`,
`no-comments`, `clippy`, `doc` và `test` trước khi push; đổi dependency thì chạy thêm `cargo deny` và `cargo about`
(sau `cargo fetch --locked`).

Riêng bước test, ở local chỉ cần `cargo test --workspace --locked`. Chạy test khi đã chặn mạng là bước
riêng của CI, cách chạy giống CI ở `CONTRIBUTING.md`.

PR đổi hành vi thì thêm một dòng vào mục `Unreleased` của `CHANGELOG.md`. Version và cách ra bản mới ở
`docs/release.md`.

## Khái niệm

- **Docspace:** mục lục của một sản phẩm, có version (`docspace.yaml`).
- **Docleaf:** một chương độc lập, có ID và version riêng (`docleaf.yaml`). Một docleaf có thể nằm
  trong nhiều docspace.
- **Lock:** version và hash chính xác của các docleaf, cùng menu, trong một docspace đã publish. CLI
  sinh ra, không sửa tay.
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
- Doxygen bỏ mất struct của docleaf khi tag file có struct cùng tên. Chạy một lần không có tag file để
  lấy tên của docleaf, rồi bỏ các tên đó khỏi tag file.
- DITA-OT cho ra `<xref>` không có `href` khi `keyref` sai tên, và vẫn kết thúc thành công. Coi mọi
  `<xref>` không có `href` là lỗi.
- Peer map của DITA làm mất đích của link. Dùng `keydef` với `href="leaf://…"`, `scope="external"`,
  `format="html"`.

## Cách viết code

- Kiểu dữ liệu trong `crates/model` là nguồn của `schemas/`. Không sửa tay `schemas/`; sửa kiểu rồi
  sinh lại. API (Go) và UI (TypeScript) dựa vào các schema này, nên đổi schema là đổi hợp đồng chung.
- Kiểu đọc từ file dùng `deny_unknown_fields`. ID, version và tên trang dùng `Id`, `Version`,
  `PageId`, không dùng `String`.
- Viết test trước. Quy tắc link mới thì thêm dòng vào bảng trong `crates/link/tests/`.
- Nội dung trong `examples/` là giả. Link trong `examples/docleafs` phải luôn đúng; link hỏng để
  trong `examples/broken` và ghi vào bảng trong `examples/README.md`.

## Không viết comment

Mặc định là không comment. Muốn giải thích thì đặt tên rõ hơn, tách hàm, viết test hoặc ghi vào PR
description. Chỉ giữ sáu loại sau; nếu không chắc thì xoá:

1. License header ở đầu file: `// Copyright …` hoặc `// SPDX-License-Identifier: …`.
2. Hành vi lạ do thư viện hoặc nền tảng bên ngoài mà ta không sửa được:
   `// EXTERNAL(doxygen): drops the link without an error.`
3. Link tới issue hoặc RFC giải thích một ràng buộc mà code không nói được. Comment phải có URL
   `https://`.
4. Doc comment (`///`, `//!`) cho public API. Trong đó có mô tả field đi vào `schemas/` và chữ
   `--help` của clap. Không dùng cho item private hay trong file test. Ngôn ngữ khác phải viết ở dòng
   ngay trên:
   - Go: `//` trên tên exported, hoặc `// Package <tên>` trên `package`.
   - TypeScript, JavaScript: `/** */` trên `export`.
5. `// prettier-ignore`, chỉ trong `ui/`.
6. Chỉ thị `//go:` của Go, như `//go:embed`, `//go:build`, `//go:generate`.

File Go sinh tự động, có dòng `// Code generated … DO NOT EDIT.` trước `package`, không bị kiểm tra.

`tools/no-comments` kiểm tra việc này cho Rust, Go, TypeScript, JavaScript và CSS, trừ `examples/`.
Không thêm ngoại lệ mới nếu chưa được đồng ý.

## Ngôn ngữ

- **Tiếng Việt:** PR title và description, GitHub issue và tài liệu của dự án. Giữ thuật ngữ
  tiếng Anh. Người đóng góp bên ngoài được viết issue và PR bằng tiếng Anh.
- **README:** `README.md` viết tiếng Anh, `README.vi.md` viết tiếng Việt. Đổi một file thì đổi cả hai.
- **Tiếng Anh:** mọi thứ hiển thị trong app và CLI (thông báo, lỗi, help), tên trong code, doc comment.

## Đang giả định, chưa được xác nhận

Team bảo trì được Rust; dùng AWS (S3, CloudFront); bản 1.0 không có docs private; bộ DITA không có
DTD riêng. Chưa làm API hay cloud trước khi bản chạy trên máy hoàn thành.
