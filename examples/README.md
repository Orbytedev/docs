# Examples

Nội dung ở đây là giả, chỉ để test.

| Docleaf | Nguồn | Nằm trong docspace |
| --- | --- | --- |
| `bootloader-guide` | Markdown | `sensor`, `gateway` |
| `sensor-api` | Doxygen | `sensor` |
| `network-guide` | DITA | `gateway` |

## Link hỏng cài sẵn

`docs check` phải báo tất cả các mục sau trong `broken/`:

| Nguồn | Link | Cần báo |
| --- | --- | --- |
| Markdown | `./missing.md` | Không có trang |
| Markdown | `leaf://bootloader-guide/02-format#heeder` | Không có anchor, gợi ý `header` |
| Markdown | `leaf://bootloader-gide` | Không có docleaf, gợi ý `bootloader-guide` |
| Markdown | `space://sensr` | Không có docspace, gợi ý `sensor` |
| Markdown | `space://sensor@1.0.0/bootloader-guide` | Không có version |
| Markdown | `sym://sensor-api/example_network_strat` | Không có symbol, gợi ý `example_network_start` |
| Markdown | `leaf:bootloader-guide` | Thiếu `//` |
| Doxygen | `@ref example_missing` | Doxygen chỉ cảnh báo, XML mất link |
| Doxygen | `leaf://bootloader-guide/09-missing` | Không có trang |
| DITA | `keyref="missing-key"` | Không có key; DITA-OT cho ra `<xref/>` và vẫn thành công |
| DITA | `leaf://bootloader-guide/09-missing` | Không có trang |
