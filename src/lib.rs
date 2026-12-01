//! Async driver for Sanhua SEC61x superheat controllers.
//!
//! The controller is a Modbus RTU slave on a half-duplex RS485 bus. The driver
//! talks to it over separate TX and RX halves of an [`embedded_io_async`]
//! serial interface.
#![no_std]
#![warn(missing_docs)]

mod controller;
mod error;
#[cfg(test)]
mod mock;
mod registers;
mod status;

pub use controller::{Controller, MAX_READ, MAX_WRITE};
pub use error::Error;
pub use rmodbus::ErrorKind;
pub use status::{Alarms, Measurements, Status};
