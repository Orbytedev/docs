/**
 * @defgroup network Network
 * @brief Starts and stops the network.
 *
 * Read the [bootloader guide](leaf://bootloader-guide/01-overview) first, then
 * the @leaf{bootloader-guide/02-format#header,image header}. Mesh networks are
 * in the @space{btmesh/mesh-guide/networks,Bluetooth Mesh docs}.
 * @{
 */

/** Result of a network call. */
typedef enum {
  EXAMPLE_OK,    /**< Success. */
  EXAMPLE_BUSY,  /**< The network is already running. */
} example_status_t;

/**
 * Starts the network.
 *
 * @param[in] channel Radio channel, 11 to 26.
 * @return EXAMPLE_OK, or EXAMPLE_BUSY if it is running.
 * @see example_network_stop, [stop](sym://zigbee-api/example_network_stop)
 */
example_status_t example_network_start(int channel);

/** Stops the network started by @ref example_network_start. */
void example_network_stop(void);

/** @} */
