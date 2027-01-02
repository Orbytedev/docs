# File format

An upgrade image is a header followed by the application.

## Header

```c
struct example_image_header {
  uint32_t magic;
  uint32_t length;
};
```

Back to the [overview](leaf://bootloader-guide/01-overview).
