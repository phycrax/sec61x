# sec61x

[![CI](https://github.com/phycrax/sec61x/actions/workflows/ci.yml/badge.svg)](https://github.com/phycrax/sec61x/actions/workflows/ci.yml)
[![crates.io](https://img.shields.io/crates/v/sec61x)](https://crates.io/crates/sec61x)
[![docs.rs](https://img.shields.io/docsrs/sec61x)](https://docs.rs/sec61x)
[![License](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue)](#license)
![MSRV](https://img.shields.io/badge/rustc-1.88+-blue)

Async `no_std` Modbus RTU driver for Sanhua SEC61x superheat controllers.

Tested on hardware with a Sanhua SEC611-R7.

## Usage

```toml
[dependencies]
sec61x = "0.1"
```

Set up your RS485 UART to match the controller. Out of the box it runs at 9600 baud, 8 data bits, no parity,
1 stop bit, and answers to Modbus ID 1 (registers 40079 and 40078).
Pass the UART's two halves to the driver. `tx` must implement `embedded_io_async::Write`,
and `rx` must implement `embedded_io_async::Read + ReadReady`.
The transceiver must be back in receive mode by the time `tx.flush()` returns.

```rust
use sec61x::Controller;

let mut controller = Controller::new(tx, rx, 1);

// Start regulating. Needs the run/stop method (register 40077) set to communication.
controller.set_run(true).await?;

let measurements = controller.read_measurements().await?;
if let Some(alarms) = measurements.alarms {
    // Handle the alarms.
}
let superheat = measurements.superheat; // in 0.1 K
```

Measurements come in the units the controller is set to display, metric or imperial.

A call waits until the controller answers. Wrap it in a timeout if the controller might not answer.
Leftovers of a timed-out exchange are dropped before the next request.

Turn on the `defmt` feature to log the types with `defmt`.

## License

sec61x is licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](https://github.com/phycrax/sec61x/blob/main/LICENSE-APACHE) or
  <http://www.apache.org/licenses/LICENSE-2.0>)
- MIT license ([LICENSE-MIT](https://github.com/phycrax/sec61x/blob/main/LICENSE-MIT) or <http://opensource.org/licenses/MIT>)

at your option.

## Contribution

Unless you explicitly state otherwise, any contribution intentionally submitted
for inclusion in the work by you, as defined in the Apache-2.0 license, shall be
dual licensed as above, without any additional terms or conditions.
