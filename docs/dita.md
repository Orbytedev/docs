# Nguồn DITA

`docs` chạy DITA-OT trong một thư mục tạm và không ghi gì vào thư mục nguồn. Mỗi file topic có trong map
là một trang. ID trang là đường dẫn từ thư mục có map, bỏ đuôi file; topic nằm ngoài thư mục đó thì tính
từ thư mục docleaf. Menu lấy theo cây `topicref`, kể cả map lồng nhau.

- Hỗ trợ topic, concept, task và reference với DTD chuẩn của OASIS. File phải là UTF-8.
- Anchor là `id` của topic và của section có tiêu đề; section không có `id` thì lấy theo tiêu đề. Link tới
  phần tử khác, như `table` hay `li`, mở tiêu đề gần nhất phía trên nó.
- Link sang docleaf khác: `href="leaf://…"` với `scope="external"` và `format="html"`, viết trong `xref`
  hoặc trong `keydef`. `xref` để trống chữ thì hiện `linktext` của key, không có thì hiện tiêu đề của đích.
- Phần tử chưa hỗ trợ là lỗi, như `fn`, `lq`, `glossentry`, `hazardstatement`, `required-cleanup`,
  `syntaxdiagram`, `svg` và `mathml`. `draft-comment`, `indexterm` và `prolog` bị bỏ qua, vì chúng không
  dành cho người đọc.
- Menu chỉ chứa được trang. `topichead` bị bỏ kèm cảnh báo và các topic bên trong lên một cấp; `topicref`
  tới URL ngoài hay file không phải DITA là lỗi, trừ khi có `toc="no"`.
- Hàng trong bảng thiếu ô là cảnh báo, vì DITA-OT làm mất `colname` và ô có thể lệch cột.
- Hai topic chỉ khác nhau ở đuôi file, như `a.dita` và `a.xml`, trùng ID trang và là lỗi.
- Mọi file mà DITA-OT đọc, kể cả qua `conref` và `coderef`, phải nằm trong thư mục docleaf. Entity đọc
  file khác và DTD riêng là lỗi.
