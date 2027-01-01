# UI

TypeScript chạy trong trang docs: tabs và menu. Tìm kiếm sẽ thêm sau.

Trang vẫn đọc được khi tắt JavaScript: mọi tab hiện kèm tiêu đề, menu và các nhóm trong menu vẫn đóng mở
được. Script chỉ thêm:

- Tabs theo mẫu ARIA, dùng phím mũi tên, Home và End. Các nhóm có cùng bộ tiêu đề dùng chung một lựa chọn,
  được nhớ trong trình duyệt. Link tới một mục nằm trong tab thì tab đó được mở.
- Menu nhớ nhóm người đọc đã đóng, theo từng docspace. Nhóm có trang đang đọc luôn mở. Trên màn hình nhỏ,
  Escape đóng menu.

## Lệnh

Cần Node 26 và Rust.

```sh
npm ci
npm run build        # ghi crates/web/assets/site.js
npm run typecheck
npm run lint
npx playwright install chromium
npm test             # tự chạy docs serve trên tests/fixtures, cổng 4173
```

`crates/web/assets/site.js` được commit và nhúng vào binary, nên `cargo build` không cần Node. Sửa file trong
`src/` thì chạy `npm run build` rồi commit cả file đó; CI báo lỗi khi hai bên lệch nhau.

Xem thử tabs và menu trên máy, từ thư mục gốc:

```sh
cargo run -p docbinder-cli -- serve ui/tests/fixtures
```
