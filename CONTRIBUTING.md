# Đóng góp cho Docbinder

Issues and pull requests in English are welcome too.

Báo lỗi hoặc đề xuất bằng [GitHub issue](https://github.com/Orbytedev/docs/issues). Lỗi bảo mật thì báo theo
[SECURITY.md](SECURITY.md), không mở issue.

## Chuẩn bị

Cần [rustup](https://rustup.rs), Doxygen và DITA-OT, xem [phần Cài đặt](README.vi.md#cài-đặt). Sửa `ui/` thì
cần thêm Node 26, xem [ui/README.md](ui/README.md). Khi phát triển, thay `docs` bằng
`cargo run -p docbinder-cli --`.

## Trước khi push

```sh
cargo fmt --all
cargo run --locked -p no-comments
cargo clippy --workspace --all-targets --locked -- -D warnings
RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --locked
cargo test --workspace --locked
```

Đặt `ANT_OPTS=-XX:TieredStopAtLevel=1` thì test DITA chạy nhanh hơn. CI chạy test khi đã chặn mạng; để làm
giống CI trên Linux, build test trước rồi chạy:

```sh
cargo test --workspace --locked --no-run
sudo --preserve-env tools/offline.sh env "PATH=$PATH" cargo test --workspace --locked --offline
```

Đừng sửa tay file trong `schemas/`. Sửa kiểu dữ liệu trong `crates/model`, rồi chạy:

```sh
UPDATE_SCHEMAS=1 cargo test -p docbinder-model --test schemas schemas_match
```

Đổi dependency thì chạy thêm `cargo deny` và `cargo about`, xem [docs/release.md](docs/release.md).

## Quy ước

- Viết test trước.
- Không thêm comment vào code, trừ các ngoại lệ trong [CLAUDE.md](CLAUDE.md#không-viết-comment).
- PR title và description viết bằng tiếng Việt; người đóng góp bên ngoài được viết bằng tiếng Anh. Thông báo, lỗi và help của CLI, tên trong
  code và doc comment viết bằng tiếng Anh.
- PR đổi hành vi thì thêm một dòng vào mục `Unreleased` của [CHANGELOG.md](CHANGELOG.md).
- Đổi `README.md` thì đổi cả `README.vi.md`.
