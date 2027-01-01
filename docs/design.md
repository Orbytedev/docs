# Docbinder: thiết kế bản 1.0

Docbinder là một hệ thống publish docs: CLI đọc Markdown, Doxygen XML và DITA, tạo package theo docleaf,
rồi publish theo docspace. Tài liệu này mô tả đích của bản 1.0. Phần đã làm được ghi ở
[README](../README.vi.md#roadmap).

## Phạm vi

| Có trong 1.0 | Để sau |
| --- | --- |
| Ba nguồn: Markdown, Doxygen XML, DITA | Nguồn khác qua adapter ngoài |
| Docleaf dùng chung nhiều docspace, có lock | `docs diff` |
| Link nội bộ và link sang docspace khác | Preview online cho PR |
| Kiểm tra PR bằng GitHub Actions, không cần secret | Docs private và phân quyền người đọc |
| Duyệt nâng cấp theo từng team | Hỏi đáp AI |
| Xem offline, website, tìm kiếm, PDF | |

## Khái niệm

| Tên | Nghĩa |
| --- | --- |
| Docspace | Mục lục của một sản phẩm, có version, ví dụ Sensor 9.1.0 |
| Docleaf | Một chương độc lập, có ID và version riêng, gồm một hoặc nhiều trang |
| Trang | Một file nội dung trong docleaf |
| Symbol | Hàm, struct, enum hoặc macro trong API reference |
| Lock | Version và hash chính xác của các docleaf, cùng menu, trong một docspace đã publish |
| Docspace chính | Nơi docleaf có URL gốc, dùng cho canonical và làm đích dự phòng của link |

## File cấu hình

Mỗi docleaf và docspace có một file YAML nằm cùng nguồn trong git.

```yaml
# docleaf.yaml
schema: 1
id: bootloader-guide
version: "0.2"
title: Bootloader User Guide
owner: team-bootloader
primary_docspace: core-platform
sources:
  - type: markdown        # hoặc doxygen, dita
    path: docs/
```

```yaml
# docspace.yaml
schema: 1
id: sensor
version: 9.1.0
owner: team-sensor
uses:                     # version của docspace khác mà bản này đi cùng
  core-platform: 6.1.0
  beacon: 11.1.0
nav:
  - title: Bootloading
    items:
      - leaf: bootloader-guide
        version: "0.2"
```

Tên và version trong ví dụ chỉ để minh hoạ. `docspace.lock` do CLI sinh khi publish, không sửa tay. File
này chép cả menu từ `docspace.yaml`, nên rollback cũng đưa menu cũ về.

Mỗi nguồn trong `docleaf.yaml` có thể ghi `chip`. Khi một docleaf có từ hai chip khác nhau trở lên, ID
trang của nguồn có `chip` được thêm chip ở đầu, ví dụ `ex100/network`, để các trang cùng tên không trùng
nhau. Docleaf chỉ có một chip thì ID trang giữ nguyên.

## Cú pháp link

**Cả ba nguồn dùng chung một dạng địa chỉ.** Adapter đưa chúng về cùng một kiểu dữ liệu.

| Muốn link tới | Địa chỉ |
| --- | --- |
| Trang khác trong cùng docleaf | Đường dẫn tương đối: `./02-format.md#header` |
| Docleaf khác, giữ người đọc ở docspace hiện tại nếu được | `leaf://<docleaf>/<trang>#<anchor>` |
| Trang chủ của docspace khác | `space://<docspace>` |
| Docleaf trong một docspace cụ thể | `space://<docspace>/<docleaf>/<trang>#<anchor>` |
| Đúng một version của docspace đó | `space://<docspace>@<version>/<docleaf>/<trang>` |
| Hàm hoặc struct trong API reference | `sym://<docleaf>/<tên>` |
| Hàm của một chip cụ thể | `sym://<docleaf>/<tên>?chip=<chip>` |

Trang và anchor không bắt buộc. Dùng `leaf://` cho hầu hết trường hợp; chỉ dùng `space://` khi thật sự
muốn đưa người đọc sang sản phẩm khác.

### Viết trong từng nguồn

| Nguồn | Cách viết |
| --- | --- |
| Markdown | `[Định dạng file](leaf://bootloader-guide/02-format#header)` |
| Markdown, lấy tiêu đề của trang đích | `[](leaf://bootloader-guide/02-format)` |
| Doxygen, cách thường dùng | `[Định dạng file](leaf://bootloader-guide/02-format#header)` |
| Doxygen, dạng lệnh ngắn | `@leaf{bootloader-guide/02-format,Định dạng file}` |
| Doxygen, symbol trong cùng docleaf | `@ref sensor_init` |
| Doxygen, symbol ở docleaf khác | `@ref clock_enable` khi có tag file, hoặc `sym://` |
| DITA, link trực tiếp | `<xref href="leaf://bootloader-guide/02-format" scope="external" format="html">…</xref>` |
| DITA, qua key | Khai báo `<keydef>` với `href="leaf://…"`, rồi dùng `<xref keyref="boot"/>` |

Lệnh `@leaf` và `@space` là alias của Doxygen, CLI tự thêm vào cấu hình khi chạy Doxygen. Mỗi docleaf API
cũng kèm một [tag file](https://doxygen.nl/manual/external.html), để `@ref` tìm được symbol ở docleaf khác.

### Chọn đích đến

Với `leaf://` và `sym://`, hệ thống thử theo thứ tự và dừng ở nơi đầu tiên có docleaf đích:

1. Chính docleaf đang đọc.
2. Docspace đang đọc, theo version trong lock.
3. Các docspace trong `uses`, theo thứ tự khai báo.
4. Docspace chính của docleaf đích, bản `latest`.
5. Không thấy ở đâu thì báo lỗi.

Với `space://`, version lấy từ địa chỉ, rồi tới `uses`, cuối cùng là `latest`.
[Antora](https://docs.antora.org/antora/3.2/page/resource-id-coordinates/) cũng lấy bản mới nhất khi link
sang component khác mà không ghi version. `uses` giúp docs của Sensor 9.1.0 trỏ đúng bản Beacon phát hành
cùng đợt, thay vì bản mới hơn.

Ví dụ, cùng một link `leaf://bootloader-guide` trong một docleaf dùng chung:

| Người đọc đang ở | Link mở ra |
| --- | --- |
| Sensor 9.1.0, có bootloader-guide | `/sensor/9.1.0/bootloader-guide/` |
| Gateway 12.0.0, có bootloader-guide | `/gateway/12.0.0/bootloader-guide/` |
| Docspace không có, `uses` cũng không có | `/core-platform/latest/bootloader-guide/` |

### Kiểm tra link

| Tình huống | Xử lý |
| --- | --- |
| Trang, anchor hoặc symbol không tồn tại | Lỗi, kèm file, dòng và tên gần giống |
| Đích chưa publish | Docleaf vẫn publish được; docspace bị chặn cho tới khi mọi link có đích |
| Không có mạng | Cảnh báo “chưa kiểm tra được”; trong CI là lỗi |
| Đổi tên trang hoặc anchor | Khai báo tên cũ trong `aliases` để link cũ vẫn chạy |
| Xoá trang đang được nơi khác link tới | Cảnh báo kèm danh sách nơi link tới |
| Symbol trùng tên | Lỗi, liệt kê các lựa chọn |

Để kiểm tra link ra ngoài, CLI tải `xref.json` công khai của docleaf đích, nên PR từ fork không cần secret.

### Kết quả chạy thử

Cú pháp trên đã chạy thử với Doxygen 1.9.8, Doxygen 1.17.0 và DITA-OT 4.4. Địa chỉ được giữ nguyên trong
kết quả của cả ba. Bốn điểm adapter phải xử lý:

- **Bắt buộc có `//`.** Doxygen bỏ qua `leaf:tên` khi địa chỉ không có dấu `/` hoặc `#`, và để nguyên thành
  chữ thường mà không báo lỗi. Dạng `leaf://` chạy đúng ở mọi vị trí đã thử, gồm `@see`, `@note`,
  `@return`, danh sách và bảng.
- **`@ref` sai tên** chỉ tạo cảnh báo, còn XML mất hẳn link. `docs check` phải đọc cảnh báo của Doxygen và
  coi là lỗi.
- **DITA `keyref` sai tên** cho ra `<xref>` không có `href`, và lệnh vẫn kết thúc thành công. `docs check`
  coi mọi `<xref>` không có `href` là lỗi.
- **Peer map của DITA không dùng được.** DITA-OT làm mất đích của link kiểu này, nên link sang tài liệu khác
  phải dùng `keydef` với `leaf://`.

Doxygen cũng không nhận link có phần chữ để trống, nên cách lấy tiêu đề tự động chỉ dùng trong Markdown và
DITA.

## Package

Mỗi docleaf version là một package bất biến, đặt tên theo hash. Link được lưu ở dạng chưa giải quyết, vì
đích phụ thuộc docspace đang đọc.

```text
manifest.json    schema, id, version, chip, git commit, phiên bản tool, hash từng file
nav.json         mục lục bên trong docleaf
pages/<id>.json  metadata và nội dung dạng cây
html/<id>.html   nội dung đã render, link để ở dạng đánh dấu
md/<id>.md       bản Markdown cho AI
symbols.json     tên, loại, chữ ký, trang và anchor của symbol
xref.json        mọi trang, anchor và alias mà nơi khác được link tới
links.json       mọi link đi ra, dùng để tra ngược
assets/          ảnh và file tải về
```

Một link trong `pages/<id>.json` và trong HTML đã render:

```text
{ "type": "link",
  "ref": { "kind": "leaf", "leaf": "bootloader-guide",
           "page": "02-format", "anchor": "header" },
  "children": [{ "type": "text", "value": "Định dạng file" }],
  "source": { "file": "docs/01-overview.md", "line": 42 } }

<a data-ref="leaf://bootloader-guide/02-format#header">Định dạng file</a>
```

Các loại khối trong 1.0: tiêu đề, đoạn văn, danh sách, bảng, code, ảnh, ghi chú, tabs, link, symbol API và
HTML đã làm sạch. Gặp khối lạ thì build báo lỗi, không bỏ qua.

## Publish và duyệt

1. CI của docleaf chạy `docs publish`. API chỉ nhận những file có hash chưa có.
2. Docleaf version mới không ảnh hưởng docspace nào đã publish.
3. Docspace đang dùng docleaf đó nhận một đề xuất nâng cấp: một workflow trong repo của docspace mở PR đổi
   version trong `docspace.yaml`, kèm danh sách trang thay đổi và link sẽ hỏng.
4. Merge PR là duyệt: CI publish docspace, API kiểm tra lại link, tạo lock mới và xoá cache. Đóng PR là từ
   chối. Git vì thế luôn khớp với website, và API không có endpoint duyệt.
5. Mỗi lock là một release, đánh số tăng dần theo docspace. Rollback là revert PR, không build lại. Khi khẩn
   cấp thì kích hoạt lại release cũ theo số, rồi revert trong git.
6. Release còn thiếu docspace trong `uses` thì chờ. Khi đủ đích thì cả nhóm được kích hoạt cùng lúc.
7. `latest` phải ghi rõ bằng `--latest`. Riêng version đầu tiên của docspace tự là `latest`.
8. Quy tắc link chỉ nằm trong Rust: worker Go gọi `docs lock check`.

| API | Việc |
| --- | --- |
| `POST /v1/docleafs/{id}/versions` | Khai báo version, nhận danh sách file cần upload |
| `POST /v1/docleafs/{id}/versions/{version}/complete` | Kiểm tra hash và chốt version |
| `GET /v1/docleafs/{id}/usages` | Docspace nào đang dùng docleaf này |
| `GET /v1/docleafs/{id}/backlinks` | Trang nào đang link tới docleaf này |
| `POST /v1/docspaces/{id}/releases` | Tạo release với lock mới |
| `POST /v1/docspaces/{id}/releases/{release}/activate` | Kích hoạt hoặc rollback |
| `GET /v1/upgrades` | Docleaf nào của docspace có version mới hơn |

CI đăng nhập bằng OIDC của GitHub Actions, không lưu mật khẩu dài hạn trong repo.

CLI và GitHub Action được phát hành ngay trong repo public này, để PR từ fork tải được mà không cần secret.

## Website

| URL | Nội dung |
| --- | --- |
| `/<docspace>/<version>/<docleaf>/<trang>` | Trang docs |
| `/<docspace>/latest/…` | Bản mới nhất |
| `/d/<docleaf>/<version>/…` | Docleaf không có docspace chính |
| Thêm `/index.md` vào URL trang | Bản Markdown |
| `/<docspace>/llms.txt` | Danh sách trang cho AI |

Web server đọc lock, lấy HTML của docleaf, điền `href` cho các link đã đánh dấu và ghép menu. CDN cache kết
quả, gắn tag theo docspace và docleaf. Trang `latest` và trang version cũ có canonical trỏ về bản `latest`
trong docspace chính.

## Các mốc

1. **Prototype (đã xong):** chạy trên máy với hai docspace mẫu có chung một docleaf, link đúng theo docspace
   đang đọc, build hai lần cho kết quả giống hệt nhau, và `docs check` phát hiện mọi link hỏng cài sẵn.
2. **GitHub Actions:** PR từ fork được kiểm tra mà không cần secret.
3. **API và publish:** publish, duyệt nâng cấp và rollback một docspace mẫu.
4. **Một docspace thật:** tìm kiếm, PDF, redirect và benchmark. Đạt LCP 2,5 giây, INP 200 ms, CLS 0,1.

## Đang tạm giả định

| Điểm cần xác nhận | Đang giả định | Nếu khác |
| --- | --- | --- |
| Kỹ năng của team bảo trì | Làm được Rust | Khung trang chuyển sang Astro |
| Cloud | AWS, dùng S3 và CloudFront | Chọn dịch vụ tương đương |
| Docs private hoặc theo NDA | Chưa có trong 1.0 | Thêm phân quyền vào web server và cache |
| DTD riêng trong bộ DITA | Không có | Cài thêm plugin DITA-OT |
