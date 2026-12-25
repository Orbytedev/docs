# Release công cụ SUDS

Một version dùng chung cho CLI, API và web, ghi ở `workspace.package.version` trong `Cargo.toml`. Crate
mới phải dùng `version.workspace = true`. UI được nhúng vào binary nên không có version riêng. `0.0.0`
nghĩa là chưa phát hành bản nào.

## Chọn số version

Theo [SemVer](https://semver.org/), dạng `X.Y.Z`. Bản thử là `X.Y.Z-rc.N`.

| Thay đổi | Khi còn `0.x` | Từ `1.0.0` |
| --- | --- | --- |
| Phá tương thích | Tăng Y | Tăng X |
| Thêm tính năng | Tăng Z | Tăng Y |
| Sửa lỗi | Tăng Z | Tăng Z |

Đổi không tương thích trong `schemas/` cũng là phá tương thích. Xem schema đã đổi gì từ bản trước bằng
`git diff vX.Y.Z -- schemas/`.

## Changelog

PR nào đổi hành vi thì thêm một dòng tiếng Việt vào mục `Unreleased` của `CHANGELOG.md` ngay trong PR đó,
dưới một trong các nhóm `Added`, `Changed`, `Deprecated`, `Removed`, `Fixed`, `Security`. Mỗi dòng bắt
đầu bằng `- `. Thay đổi phá tương thích, kể cả của `schemas/`, ghi rõ **Phá tương thích** ở đầu dòng.

## Các bước

1. Tạo nhánh từ `main` mới nhất:

   ```sh
   git fetch origin
   git switch -c release-vX.Y.Z origin/main
   ```

2. Đọc lại mục `Unreleased` và bổ sung dòng còn thiếu.
3. Chuẩn bị bản release:

   ```sh
   cargo run --locked -p suds-release -- prepare X.Y.Z
   ```

   Lệnh đổi version trong `Cargo.toml` và `Cargo.lock`, rồi chuyển các dòng trong `Unreleased` sang mục
   `[X.Y.Z]` có ngày hôm nay. Lệnh không commit, không tạo tag và không publish lên crates.io. Với bản
   thử `X.Y.Z-rc.N`, `CHANGELOG.md` giữ nguyên: ghi chú vẫn nằm ở `Unreleased` tới bản chính thức.

4. Xem `git diff`, chạy `cargo test --workspace --locked`, rồi mở PR tên `Release vX.Y.Z` như bình thường.
5. Sau khi merge, tạo tag trên đúng commit đã merge vào `main`:

   ```sh
   git fetch origin
   git tag -a vX.Y.Z -m vX.Y.Z <commit>
   git push origin vX.Y.Z
   ```

   Tag là bước duy nhất kích hoạt build. Workflow `Tag` báo lỗi khi tag không khớp version trong
   `Cargo.toml` hoặc `CHANGELOG.md` không có mục tương ứng.

Việc build và đăng binary chưa có ([#21](https://github.com/Orbytedev/docs/issues/21)). Cách xử lý khi
release bị lỗi sẽ bổ sung ở [#22](https://github.com/Orbytedev/docs/issues/22).

## Kiểm tra bằng tay

```sh
cargo run --locked -p suds-release -- check
cargo run --locked -p suds-release -- check --tag vX.Y.Z
cargo run --locked -p suds-cli -- --version
```

`cargo test` cũng chạy `check`, nên PR làm lệch version và changelog không qua được CI.

## Vì sao không dùng cargo-release

Repo này dùng git object format SHA-256, và `cargo-release` 1.1.7 không mở được repo như vậy
(`unknown object format 'sha256'`). `tools/release` làm phần việc đó.
