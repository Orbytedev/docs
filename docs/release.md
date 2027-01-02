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

Trước khi bắt đầu, kiểm tra:

- CI của commit mới nhất trên `main` đang xanh.
- Không còn PR nào phải vào bản này mà chưa merge.
- Hai ruleset và release immutability ở mục [Cấu hình trên GitHub](#cấu-hình-trên-github) đang bật.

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

Trong khi chạy, theo dõi lần lượt `CI` trên `main`, `Tag release` rồi `Release` ở tab
[Actions](https://github.com/Orbytedev/docs/actions). Có job lỗi thì xem [Khi release bị lỗi](#khi-release-bị-lỗi).

Sau khi workflow `Release` xanh, kiểm tra:

- Trang [Releases](https://github.com/Orbytedev/docs/releases) có bản mới với 5 file nén, file `.sha256` của
  từng file và `sha256.sum`.
- Ghi chú đúng với `CHANGELOG.md`. Bản `-rc.N` là prerelease, bản chính thức mới nhất được đánh dấu Latest.
- Cài được trên một máy theo mục [Installation của README](../README.md#installation).
- Đóng issue hoặc milestone của bản đó.

Với bản chính thức, mở thêm một PR đưa package do binary vừa release tạo ra vào test tương thích. Build ba
docleaf mẫu từ đúng tag đó, bằng `docs` tải từ trang Releases, với Doxygen và DITA-OT của CI
(`tools/install-doc-tools.sh`):

```sh
git switch --detach vX.Y.Z
for docleaf in examples/docleafs/*; do /path/to/docs build "$docleaf" --out /tmp/packages; done
git switch -
cp -r /tmp/packages crates/web/tests/packages/vX.Y.Z
for docspace in sensor gateway; do
  git show "vX.Y.Z:examples/docspaces/$docspace/docspace.yaml" > "crates/web/tests/packages/vX.Y.Z/$docspace.yaml"
done
```

Không sửa hay xoá package của bản cũ để test xanh. Nếu cố ý đổi format thì tăng `schema` và ghi vào
`CHANGELOG.md`.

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

## Khi release bị lỗi

Hai nguyên tắc:

- Không di chuyển tag và không thay file của một release. Ruleset và release immutability cũng chặn việc này.
- Tên tag đã có release thì không dùng lại được, kể cả sau khi xóa release
  ([GitHub Docs](https://docs.github.com/en/code-security/concepts/supply-chain-security/immutable-releases)).

### Lỗi trước khi có release

Workflow chỉ tạo GitHub Release khi cổng kiểm tra và mọi bản build đều thành công.

| Tình huống | Xử lý |
| --- | --- |
| Lỗi tạm thời: mạng, runner, dịch vụ ngoài | Chạy lại job lỗi: **Re-run failed jobs**. GitHub chỉ cho chạy lại trong 30 ngày. |
| `Tag release` đã tạo tag nhưng `Release` không chạy | Chạy lại job lỗi, hoặc `gh workflow run release.yml --ref vX.Y.Z`. |
| Đã có tag mà phải sửa code, workflow hay cấu hình dist | Chạy lại không có tác dụng vì workflow luôn lấy file ở commit của tag. Ra số version mới. |
| CI trên `main` lỗi nên chưa có tag | Giữ số version, làm theo [Tag được tạo thế nào](#tag-được-tạo-thế-nào). |
| Tag đặt nhầm commit, ví dụ đẩy tay trước khi PR release được merge | Chủ repo tạm tắt ruleset `release-tags`, xóa tag, bật lại ruleset rồi tạo tag đúng. Chỉ làm khi tag đó chưa từng có release. |
| Job `host` bị hủy giữa chừng, còn lại release nháp | Xóa bản nháp rồi chạy lại job lỗi. |

Ra số version mới như sau:

1. Mở PR sửa lỗi, thêm một dòng `Fixed` vào `Unreleased`.
2. Sau khi merge, làm lại [Các bước](#các-bước) với số kế tiếp: `rc.N` thành `rc.N+1`, `X.Y.Z` thành
   `X.Y.Z+1`.
3. Nếu bản bị bỏ là bản chính thức, chuyển các dòng trong mục `[X.Y.Z]` của nó sang mục của số mới và xóa
   tiêu đề cũ trong PR release, vì bản đó chưa bao giờ được phát hành.

### Bản đã phát hành bị lỗi

Gồm cả trường hợp job `Release verify` lỗi. Nếu chỉ là lỗi tải file thì chạy lại job. Nếu binary hay file
nén sai thật:

1. Thêm cảnh báo vào đầu ghi chú của bản lỗi, nói rõ lỗi gì và nên dùng bản nào. Vẫn sửa được ghi chú của
   release đã khóa:

   ```sh
   gh release view vX.Y.Z --json body --jq .body > notes.md
   gh release edit vX.Y.Z --notes-file notes.md
   ```

   Sửa `notes.md` giữa hai lệnh.

2. Nếu bản lỗi đang là Latest, chọn lại bản tốt gần nhất: `gh release edit vA.B.C --latest`.
3. Ra bản vá bằng số version mới theo [Các bước](#các-bước). Nếu bản lỗi là bản chính thức, thêm `[YANKED]`
   vào sau ngày ở tiêu đề của nó trong `CHANGELOG.md`.
4. Lỗi bảo mật thì làm thêm theo [SECURITY.md](../SECURITY.md).

Không xóa release lỗi, để người đã tải còn đọc được cảnh báo. Ngoại lệ là khi chính file đính kèm gây hại,
ví dụ lộ secret: xóa release và thu hồi secret.

### Vá bản cũ khi `main` đã đi xa hơn

Khi còn `0.x`, chỉ bản mới nhất được sửa, đúng như [SECURITY.md](../SECURITY.md): sửa trên `main` rồi phát
hành từ `main`. Bản vá vì vậy mang theo mọi thay đổi đang có ở `Unreleased`, và số version chọn theo
[toàn bộ thay đổi đó](#chọn-số-version).

Không phát hành được từ nhánh khác, vì workflow `Release` dừng khi commit của tag không nằm trên `main`.
Trước `1.0.0` cần xem lại; nếu muốn có nhánh bảo trì thì phải đổi cổng kiểm tra và workflow `Tag release`.

## Ai tạo tag

Bình thường workflow `Tag release` tạo tag. Người có quyền ghi vào repo vẫn tạo tay được tag `v*` trong các
trường hợp nói ở trên: repo không giới hạn việc tạo, chỉ chặn sửa và xóa. Tag trỏ vào commit ngoài `main` bị
workflow `Release` từ chối.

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

Cấu hình ở `dist-workspace.toml`. `.github/workflows/release.yml` do dist sinh ra rồi **sửa tay** ở năm
chỗ, vì dist không cấu hình được: quyền mặc định chỉ đọc và chỉ job `host` được ghi; job `host` chỉ chạy
khi cổng kiểm tra và mọi bản build thành công; dist được cài bằng `tools/release/install-dist.sh`, có kiểm
SHA-256, thay cho `curl | sh`; workflow có thêm trigger `workflow_dispatch` để `Tag release` gọi được; mọi bước upload artifact có `overwrite: true` để chạy lại job được. Vì vậy `allow-dirty = ["ci"]` được bật và
`dist generate` không ghi đè file này. Khi nâng version dist: bỏ dòng `allow-dirty`, chạy `dist generate`,
thêm lại năm chỗ sửa, đổi version và checksum trong `tools/release/install-dist.sh`, rồi chạy `cargo test -p docbinder-release`.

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
