# Network

Starts and stops the network.

Read the [bootloader guide](leaf://bootloader-guide/01-overview) first, then the [image header](leaf://bootloader-guide/02-format#header). Gateway networks are in the [Gateway docs](space://gateway/network-guide/networks).

## Enumerations

### example_status_t

```c
enum example_status_t
```

Result of a network call.

**Values**

| Name | Description |
| --- | --- |
| `EXAMPLE_OK` | Success. |
| `EXAMPLE_BUSY` | The network is already running. |

## Functions

### example_network_start

```c
example_status_t example_network_start(int channel)
```

Starts the network.

**Parameters**

| Name | Direction | Description |
| --- | --- | --- |
| `channel` | in | Radio channel, 11 to 26. |

**Returns**

EXAMPLE_OK, or EXAMPLE_BUSY if it is running.

**See also**

[example_network_stop](leaf://sensor-api/network#example_network_stop), [stop](sym://sensor-api/example_network_stop)

### example_network_stop

```c
void example_network_stop(void)
```

Stops the network started by [example_network_start](leaf://sensor-api/network#example_network_start).
