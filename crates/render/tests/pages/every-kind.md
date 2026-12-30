# Clock & "timer"

Call \<start> *before* **any** other `clock_*()` function.\
Press <kbd>Reset</kbd> ![icon](../../assets/docs/icon.svg) to stop.

See [the header](leaf://guide/02-format#header), [](leaf://guide), [Gateway](space://gateway@12.0.0/gateway), [`clock_start()`](sym://api/clock_start?chip=ex100) and [a site](https://a.example/?b=1&c=2).

## Lists

- One

  1. First
  2. Second
- Two

| Name | Use |
| --- | --- |
| `A\|B` |  |

<table>
<tr>
<th colspan="2">

Wide

</th>
</tr>
<tr>
<td>

a

b

</td>
<td>

[c](leaf://guide)

</td>
</tr>
</table>

```c
#include <clock.h>

// Starts the clock.
int start(const char *name) {
  return name[0] == 'a' && 1 < 2;
}
```

```
a < b
```

![A "clock"](../../assets/docs/clock.png)

> [!NOTE]
> Text of the note.

> [!TIP]
> Text of the note.

> [!IMPORTANT]
> Text of the note.

> [!WARNING]
> Text of the note.

> [!CAUTION]
> Text of the note.

::::tabs
:::tab Version 2
Two
:::
:::tab Version 3
```python
x = "3"
```
:::
::::

### clock_start

Chip: ex100

```c
int clock_start(int channel)
```

Starts the clock.

<details><summary>More</summary>text</details>
