# Docbinder

[![CI](https://github.com/Orbytedev/docs/actions/workflows/ci.yml/badge.svg)](https://github.com/Orbytedev/docs/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

[English](README.md) | Tiếng Việt

Công cụ hợp nhất docs: compile nhiều định dạng nguồn về một định dạng chung rồi xem trên trình duyệt. CLI `docs` đọc Markdown, Doxygen và DITA, tạo package cho từng chương và ghép các
chương thành docs của từng sản phẩm.

> [!NOTE]
> Dự án đang phát triển, các bản `0.x` vẫn có thể phá tương thích. Hiện mọi thứ chạy trên máy: build, kiểm tra
> và xem docs. Publish lên server chưa làm, xem [Roadmap](#roadmap).

![Trang docs do docs serve hiển thị](docs/images/serve.png)

## Mục lục

- [Tính năng](#tính-năng)
- [Khái niệm](#khái-niệm)
- [Cài đặt](#cài-đặt)
- [Bắt đầu nhanh](#bắt-đầu-nhanh)
- [Cách dùng](#cách-dùng)
- [Roadmap](#roadmap)
- [Phát triển](#phát-triển)
- [Đóng góp](#đóng-góp)
- [License](#license)

## Tính năng

- Ba loại nguồn dùng chung một định dạng package: Markdown, [Doxygen](docs/doxygen.md) và
  [DITA](docs/dita.md).
- Một chương dùng được cho nhiều sản phẩm. Link tự mở đúng bản theo docs người đọc đang xem.
- `docs check` báo link hỏng, anchor và symbol sai mà không cần mạng.
- Build hai lần từ cùng nguồn cho ra package giống hệt nhau.
- Mỗi trang có bản JSON, HTML và Markdown.
- [`docs serve`](docs/serve.md) xem docs trên máy, có tabs và menu, đọc được cả khi tắt JavaScript.

## Khái niệm

| Khái niệm | Ý nghĩa | File |
| --- | --- | --- |
| Docleaf | Một chương độc lập, có ID và version riêng. Có thể nằm trong nhiều docspace. | `docleaf.yaml` |
| Docspace | Mục lục của một sản phẩm, có version. | `docspace.yaml` |
| Lock | Version và hash chính xác của các docleaf, cùng menu, trong một docspace đã publish. | `docspace.lock` |
| Docspace chính | Nơi docleaf có URL gốc, và là đích dự phòng của link. | `primary_docspace` |

## Cài đặt

Binary có ở trang [Releases](https://github.com/Orbytedev/docs/releases).

### Từ bản release

Có file nén cho `aarch64-apple-darwin`, `x86_64-apple-darwin`, `aarch64-unknown-linux-musl`,
`x86_64-unknown-linux-musl` (`.tar.xz`) và `x86_64-pc-windows-msvc` (`.zip`). Trên Linux hoặc macOS, đặt
version và target của máy rồi chạy:

```sh
VERSION=0.1.0
TARGET=x86_64-unknown-linux-musl
FILE=docbinder-cli-$TARGET.tar.xz
URL=https://github.com/Orbytedev/docs/releases/download/v$VERSION
curl -fLO "$URL/$FILE" -fLO "$URL/$FILE.sha256"
shasum -a 256 -c "$FILE.sha256" &&
  tar -xf "$FILE" &&
  mkdir -p ~/.local/bin &&
  cp "docbinder-cli-$TARGET/docs" ~/.local/bin/ &&
  docs --version
```

`shasum` có thể cảnh báo một dòng sai định dạng; dòng `OK` mới là kết quả. `~/.local/bin` phải có trên `PATH`. Nếu `docs --version` ra version khác, `which -a docs` liệt kê mọi bản
trên `PATH`. Trên Windows, tải file `.zip`, so `Get-FileHash` với file `.sha256`, giải
nén rồi đặt `docs.exe` vào một thư mục trên `PATH`. Binary chưa được ký, nên file tải bằng trình duyệt có
thể bị macOS hoặc Windows chặn.

### Từ mã nguồn

Cần:

- [rustup](https://rustup.rs). Phiên bản Rust nằm trong `rust-toolchain.toml` và được cài tự động.
- Git bản mới, vì repo này dùng object format SHA-256.

```sh
git clone https://github.com/Orbytedev/docs.git docbinder
cd docbinder
cargo install --locked --path crates/cli
```

Lệnh cài `docs` vào `~/.cargo/bin`.

Công cụ ngoài, chỉ cần khi dùng loại nguồn tương ứng. Lệnh phải có trên `PATH`:

| Nguồn | Cần | CI dùng |
| --- | --- | --- |
| `markdown` | Không cần gì thêm | |
| `doxygen` | [Doxygen](https://www.doxygen.nl/download.html) 1.9.8 trở lên. Bản 1.18.0 đang cho kết quả sai ([#53](https://github.com/Orbytedev/docs/issues/53)). | 1.17.0 |
| `dita` | [DITA-OT](https://www.dita-ot.org/download) 4.4 trở lên và Java 17 trở lên. Chưa thử trên Windows. | 4.4 |

## Bắt đầu nhanh

Xem một docleaf Markdown mẫu, không cần Doxygen hay DITA-OT. Chạy trong thư mục repo:

```sh
docs serve examples/docleafs/bootloader-guide
```

Mở `http://127.0.0.1:4000/`, dừng bằng Ctrl+C. Link sang docleaf khác được đánh dấu là hỏng, vì lệnh chỉ
đọc thư mục đã cho.

Khi đã có Doxygen và DITA-OT, xem cả hai docspace mẫu `sensor` và `gateway`:

```sh
docs serve examples
```

Lệnh này build cả `examples/broken`, nên sẽ in ra các lỗi cài sẵn ở đó. Xem
[examples/README.md](examples/README.md).

## Cách dùng

### Viết một docleaf

Tạo thư mục có `docleaf.yaml` và các file nguồn:

```text
my-guide/
├── docleaf.yaml
└── docs/
    └── 01-overview.md
```

```yaml
schema: 1
id: my-guide
version: "1.0"
title: My guide
owner: my-team
sources:
  - type: markdown
    path: docs/
```

Với nguồn `doxygen`, `path` là `Doxyfile`; với `dita`, `path` là file `.ditamap`. Mọi field được mô tả trong
[schemas/docleaf.schema.json](schemas/docleaf.schema.json).

### Ghép thành docspace

```yaml
schema: 1
id: sensor
version: 9.1.0
owner: team-sensor
uses:
  gateway: 12.0.0
nav:
  - title: Bootloading
    items:
      - leaf: bootloader-guide
        version: "0.2"
```

`nav` là menu. `uses` là các docspace khác mà link được phép mở. Xem
[schemas/docspace.schema.json](schemas/docspace.schema.json).

### Link nội bộ

| Dạng | Mở |
| --- | --- |
| `leaf://<docleaf>/<trang>#<anchor>` | Trang của một docleaf |
| `space://<docspace>@<version>/<docleaf>/<trang>` | Trang trong một docspace cụ thể |
| `sym://<docleaf>/<tên>?chip=<chip>` | Symbol trong docs API |

`leaf://` và `sym://` lấy nơi đầu tiên có docleaf đích, theo thứ tự: docleaf đang đọc, docspace đang đọc,
các docspace trong `uses`, rồi bản `latest` của docspace chính. Không có thì báo lỗi.

Trong Markdown, viết như link thường: `[Định dạng](leaf://bootloader-guide/02-format)`. Doxygen và DITA có
cú pháp riêng, xem [docs/doxygen.md](docs/doxygen.md) và [docs/dita.md](docs/dita.md).

### Lệnh

| Lệnh | Việc làm |
| --- | --- |
| `docs check [PATH] [--root DIR]` | Kiểm tra nội dung và link |
| `docs build <DOCLEAF> [--out DIR]` | Tạo package ở `DIR/<id>/<version>/`, mặc định `dist/` |
| `docs serve [ROOT] [--port PORT]` | Xem docs trên máy, mặc định cổng 4000. Xem [docs/serve.md](docs/serve.md) |

#### `docs check`

```sh
docs check examples/docleafs --root examples
```

Ví dụ này cần Doxygen và DITA-OT, vì link của các docleaf mẫu trỏ sang nhau. `--root` là nơi tìm docleaf
và docspace mà link có thể mở; mặc định là thư mục hiện tại. Bỏ `PATH` thì kiểm tra hết trong `--root`.
Lệnh không cần mạng hay git. Exit code: 0 khi không có lỗi, 1 khi có lỗi, 2 khi sai tham số.

#### `docs build`

```sh
docs build examples/docleafs/bootloader-guide
```

Docleaf phải nằm trong git và có remote `origin`, vì package ghi lại repo và commit.

Mỗi trang có ba bản: `pages/<id>.json`, `html/<id>.html` và `md/<id>.md`. Link nội bộ trong HTML ở dạng
`<a data-ref="leaf://…">` và ảnh ở dạng `<img data-asset="…">`, vì địa chỉ thật phụ thuộc docspace đang
đọc và nơi lưu package. `docbinder_render::fill_links` và `fill_assets` điền chúng khi đọc.

## Roadmap

| Giai đoạn | Nội dung | Trạng thái |
| --- | --- | --- |
| [Prototype](https://github.com/Orbytedev/docs/issues/3) | `docs build`, `check`, `serve`; ba loại nguồn; hai docspace mẫu dùng chung một docleaf | Xong |
| [MVP](https://github.com/Orbytedev/docs/issues/4): release công cụ | Version, changelog, build binary khi có tag | Đã phát hành `v0.1.0` |
| MVP: kiểm tra PR | GitHub Action chạy `docs check`, kể cả PR từ fork; link tới docs đã publish | Chưa làm |
| MVP: publish | API bằng Go, publish, duyệt nâng cấp bằng PR, rollback, website đọc docs đã publish | Chưa làm |
| Sau MVP | Tìm kiếm, PDF, chuyển docs thật, deploy AWS và CDN, trang quản trị, preview PR, `docs diff`, docs private, ký binary | Chưa lên lịch |

Thiết kế đầy đủ ở [docs/design.md](docs/design.md). Việc cụ thể nằm ở [issues](https://github.com/Orbytedev/docs/issues). Thay đổi giữa các version ở
[CHANGELOG.md](CHANGELOG.md).

## Phát triển

### Cấu trúc

| Thư mục | Nội dung | Trạng thái |
| --- | --- | --- |
| `crates/model` | Kiểu dữ liệu chung, là nguồn sinh ra `schemas/` | Có |
| `crates/link` | Đọc `leaf://`, `space://`, `sym://`, chọn đích và kiểm tra trang, anchor, symbol | Có |
| `crates/adapters` | Markdown, Doxygen, DITA | Có |
| `crates/render` | JSON sang HTML và Markdown | Có |
| `crates/web` | Web server, dùng cho `docs serve`, sau này cho website | Có |
| `crates/cli` | Lệnh `docs` | Có `build`, `check`, `serve` |
| `schemas/` | JSON Schema của `docleaf.yaml`, `docspace.yaml`, `docspace.lock` và các file JSON trong package | Có |
| `ui` | TypeScript chạy trong trang docs, xem [ui/README.md](ui/README.md) | Có tabs và menu, chưa có tìm kiếm |
| `services/api` | Go: API và worker | Chưa bắt đầu |
| `examples` | Hai docspace mẫu có chung một docleaf, và các link hỏng cài sẵn | Có |
| `tools/no-comments` | Báo lỗi khi code có comment ngoài các ngoại lệ trong `CLAUDE.md` | Có |
| `tools/release` | Chuẩn bị và kiểm tra bản release, xem [docs/release.md](docs/release.md) | Có |
| `tools/coverage` | Báo lỗi khi coverage dưới ngưỡng | Có |
| `tools/install-doc-tools.sh` | Cài Doxygen và DITA-OT trong CI | Có |
| `tools/offline.sh` | Chạy một lệnh khi đã chặn mạng (Linux) | Có |

### Build và test

Test cần Doxygen và DITA-OT trên `PATH`. Đặt `ANT_OPTS=-XX:TieredStopAtLevel=1` thì test DITA chạy nhanh
hơn.

```sh
cargo test --workspace --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo fmt --all
cargo run --locked -p no-comments
RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --locked
```

Khi phát triển, thay `docs` bằng `cargo run -p docbinder-cli --`.

CI chạy toàn bộ test Rust khi đã chặn mạng. Để làm giống CI trên Linux, build test trước rồi chạy:

```sh
cargo test --workspace --locked --no-run
sudo --preserve-env tools/offline.sh env "PATH=$PATH" cargo test --workspace --locked --offline
```

Test nghiệm thu Prototype nằm ở `crates/cli/tests/prototype.rs`.

Đừng sửa tay file trong `schemas/`. Sửa kiểu dữ liệu trong `crates/model`, rồi chạy:

```sh
UPDATE_SCHEMAS=1 cargo test -p docbinder-model --test schemas schemas_match
```

## Đóng góp

Xem [CONTRIBUTING.md](CONTRIBUTING.md). Lỗi bảo mật thì báo theo [SECURITY.md](SECURITY.md).

## License

[MIT](LICENSE). License của các thư viện bên thứ ba nằm ở
[THIRD-PARTY-LICENSES.md](THIRD-PARTY-LICENSES.md).
