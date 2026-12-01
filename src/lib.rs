//! Async driver for Sanhua SEC61x superheat controllers.
//!
//! Tested on a SEC611-R7.
//!
//! The controller is a Modbus RTU slave on a half-duplex RS485 bus. The driver
//! talks to it over separate TX and RX halves of an [`embedded_io_async`]
//! serial interface.
//!
//! ```no_run
//! use embedded_io_async::{Read, ReadReady, Write};
//! use sec61x::{Controller, Error};
//!
//! async fn run<TX: Write, RX: Read + ReadReady>(tx: TX, rx: RX) -> Result<(), Error<TX::Error, RX::Error>> {
//!     // Modbus ID 1, the factory default.
//!     let mut controller = Controller::new(tx, rx, 1);
//!
//!     // Start regulating. Needs the run/stop method (register 40077) set to communication.
//!     controller.set_run(true).await?;
//!
//!     let measurements = controller.read_measurements().await?;
//!     if let Some(alarms) = measurements.alarms {
//!         // Handle the alarms.
//!     }
//!     let superheat = measurements.superheat; // in 0.1 K
//!     Ok(())
//! }
//! ```
//!
//! A call waits until the controller answers. Wrap it in a timeout if the
//! controller might not answer.
#![no_std]
#![warn(missing_docs)]

mod controller;
mod error;
#[cfg(test)]
mod mock;
mod registers;
mod status;

pub use controller::Controller;
pub use error::Error;
pub use rmodbus::ErrorKind;
pub use status::{Alarms, Measurements, Status};
