# Changelog

Các thay đổi đáng chú ý của công cụ Docbinder. Định dạng theo
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), version theo
[SemVer](https://semver.org/). Một version dùng chung cho CLI, API và web; cách ra bản mới ở
[docs/release.md](docs/release.md).

## [Unreleased]

### Added

- Lệnh `docs build`: tạo package của một docleaf từ Markdown, Doxygen hoặc DITA.
- Lệnh `docs check`: kiểm tra nội dung và link của docleaf và docspace mà không cần mạng.
- Lệnh `docs serve`: xem docs trên máy, có tabs và menu.
- Link nội bộ `leaf://`, `space://` và `sym://`, chọn đích theo docspace đang đọc.
- JSON Schema của `docleaf.yaml`, `docspace.yaml`, `docspace.lock` và các file JSON trong package.
- Binary `docs` cho macOS, Linux và Windows kèm checksum SHA-256, đăng tự động khi đẩy tag `vX.Y.Z`.
- File release kèm thông báo license của các thư viện bên thứ ba (`THIRD-PARTY-LICENSES.md`).

### Changed

- Đổi tên dự án thành Docbinder. Tên file release là `docbinder-cli-<target>`.

### Removed

- Cảnh báo cho URL viết cứng của một website docs bên ngoài. Tên trong `examples/` đổi sang tên giả trung tính.
