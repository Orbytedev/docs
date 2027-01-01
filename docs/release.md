# Release công cụ Docbinder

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

PR nào đổi hành vi thì thêm một dòng tiếng Anh vào mục `Unreleased` của `CHANGELOG.md` ngay trong PR đó,
dưới một trong các nhóm `Added`, `Changed`, `Deprecated`, `Removed`, `Fixed`, `Security`. Mỗi dòng bắt
đầu bằng `- `. Thay đổi phá tương thích, kể cả của `schemas/`, ghi rõ **Breaking** ở đầu dòng.

## Các bước

1. Tạo nhánh từ `main` mới nhất:

   ```sh
   git fetch origin
   git switch -c release-vX.Y.Z origin/main
   ```

2. Đọc lại mục `Unreleased` và bổ sung dòng còn thiếu.
3. Chuẩn bị bản release:

   ```sh
   cargo run --locked -p docbinder-release -- prepare X.Y.Z
   ```

   Lệnh đổi version trong `Cargo.toml` và `Cargo.lock`, rồi chuyển các dòng trong `Unreleased` sang mục
   `[X.Y.Z]` có ngày hôm nay. Lệnh không commit, không tạo tag và không publish lên crates.io. Với bản
   thử `X.Y.Z-rc.N`, `CHANGELOG.md` giữ nguyên: ghi chú vẫn nằm ở `Unreleased` tới bản chính thức.

4. Xem `git diff`, chạy `cargo test --workspace --locked`, rồi mở PR tên `Release vX.Y.Z` như bình thường.
5. Merge PR. Phần còn lại tự chạy, không phải đẩy tag bằng tay.

Cách xử lý khi release bị lỗi sẽ bổ sung ở [#22](https://github.com/Orbytedev/docs/issues/22).

## Tag được tạo thế nào

Khi CI của một lần push lên `main` xanh, workflow `Tag release` so version trong `Cargo.toml` với commit
ngay trước. Version tăng thì workflow tạo tag `vX.Y.Z` trên đúng commit đó rồi gọi workflow `Release` trên
tag. Phải gọi trực tiếp vì tag do `GITHUB_TOKEN` tạo không tự kích hoạt workflow khác
([GitHub Docs](https://docs.github.com/en/actions/concepts/security/github_token)). Không cần secret nào.

- Merge PR release bằng squash hoặc merge commit. Với rebase merge, commit đổi version phải là commit cuối.
- CI trên `main` lỗi thì chưa có tag. Nếu chỉ lỗi tạm thời, chạy lại job lỗi. CI xanh thì tag được tạo.
- Nếu phải sửa code thì commit sửa không đổi version, nên không được tag tự động. Tạo tag bằng tay trên
  commit đã sửa:

  ```sh
  git fetch origin
  git tag -a vX.Y.Z -m vX.Y.Z <commit>
  git push origin vX.Y.Z
  ```

## Workflow Release làm gì

1. Dừng trước khi build nếu workflow không chạy trên một tag, commit của tag không nằm trên `main`, tag không khớp version trong
   `Cargo.toml`, `CHANGELOG.md` không có mục tương ứng, hoặc CI chạy lại trên commit đó bị lỗi.
2. Build bằng [dist](https://github.com/axodotdev/cargo-dist) cho macOS (ARM64, x86-64), Linux (ARM64,
   x86-64, link tĩnh với musl) và Windows (x86-64). Mỗi file có checksum SHA-256.
3. Chỉ khi mọi bản build xong mới tạo GitHub Release, ghi chú lấy từ `CHANGELOG.md`. Release ở dạng nháp
   cho tới khi upload hết file. Tag `-rc.N` tạo prerelease.
4. Trên từng nền tảng, tải lại file đã phát hành rồi chạy `docs --version` và `docs check`
   (`tools/release/verify-release.sh`). Bước này lỗi thì release đã công khai trong repo, cần xử lý bằng
   tay.

Release được tạo ngay trong repo này. Repo đang public nên ai cũng tải được binary.

File nén kèm `LICENSE` của dự án và `THIRD-PARTY-LICENSES.md`, thông báo license của các thư viện trong
binary. File sau do [cargo-about](https://github.com/EmbarkStudios/cargo-about) sinh từ `about.toml` và
`about.hbs`, không sửa tay; CI báo lỗi khi nó cũ. Đổi dependency thì sinh lại:

```sh
cargo fetch --locked
cargo about generate --frozen -m crates/cli/Cargo.toml -o THIRD-PARTY-LICENSES.md about.hbs
```

Binary chưa được ký. File tải bằng trình duyệt có thể bị macOS (Gatekeeper) hoặc Windows (SmartScreen)
cảnh báo hay chặn.

## Sửa cấu hình dist

Cấu hình ở `dist-workspace.toml`. `.github/workflows/release.yml` do dist sinh ra rồi **sửa tay** ở bốn
chỗ, vì dist không cấu hình được: quyền mặc định chỉ đọc và chỉ job `host` được ghi; job `host` chỉ chạy
khi cổng kiểm tra và mọi bản build thành công; dist được cài bằng `tools/release/install-dist.sh`, có kiểm
SHA-256, thay cho `curl | sh`; workflow có thêm trigger `workflow_dispatch` để `Tag release` gọi được. Vì vậy `allow-dirty = ["ci"]` được bật và
`dist generate` không ghi đè file này. Khi nâng version dist: bỏ dòng `allow-dirty`, chạy `dist generate`,
thêm lại bốn chỗ sửa, đổi version và checksum trong `tools/release/install-dist.sh`, rồi chạy `cargo test -p docbinder-release`.

## Cấu hình trên GitHub

Các mục này chỉ chủ repo bật được trong Settings, không nằm trong code.

**Khóa `main`**: Settings → Rules → Rulesets → New ruleset → New branch ruleset.

- Ruleset name `main`, Enforcement status `Active`, Bypass list để trống.
- Target branches: Add target → Include default branch.
- Bật `Restrict deletions`, `Block force pushes`, `Require a pull request before merging` (Required
  approvals 0, vì không ai tự approve được PR của mình) và `Require status checks to pass` với check
  `ci-ok`.

**Khóa tag release**: New ruleset → New tag ruleset.

- Ruleset name `release-tags`, Enforcement status `Active`, Bypass list để trống.
- Target tags: Add target → Include by pattern → `v*`.
- Bật `Restrict updates`, `Restrict deletions`, `Block force pushes`. Không bật `Restrict creations`, nếu
  bật thì workflow `Tag release` không tạo được tag.

**Khóa release**: Settings → General → Releases → `Enable release immutability`. Chỉ áp dụng cho release
tạo sau khi bật: không sửa được file đính kèm và tag của release đó.

## Kiểm tra bằng tay

```sh
cargo run --locked -p docbinder-release -- check
cargo run --locked -p docbinder-release -- check --tag vX.Y.Z
cargo run --locked -p docbinder-cli -- --version
```

`cargo test` cũng chạy `check`, nên PR làm lệch version và changelog không qua được CI.

## Vì sao không dùng cargo-release

Repo này dùng git object format SHA-256, và `cargo-release` 1.1.7 không mở được repo như vậy
(`unknown object format 'sha256'`). `tools/release` làm phần việc đó.
