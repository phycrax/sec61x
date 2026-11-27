//! Error types.

use embedded_io_async::ReadExactError;
use rmodbus::ErrorKind;

/// Error type for controller operations.
///
/// `TX` and `RX` are the error types of the serial halves.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub enum Error<TX, RX> {
    /// Read error from the underlying serial interface.
    Read(RX),
    /// Write error from the underlying serial interface.
    Write(TX),
    /// The serial interface hit end-of-file before a full response arrived.
    UnexpectedEof,
    /// The response does not fit the receive buffer.
    Overflow,
    /// Malformed or corrupt response, or an exception reported by the controller.
    Modbus(ErrorKind),
}

impl<TX, RX> From<ErrorKind> for Error<TX, RX> {
    fn from(e: ErrorKind) -> Self {
        Self::Modbus(e)
    }
}

impl<TX, RX> From<ReadExactError<RX>> for Error<TX, RX> {
    fn from(e: ReadExactError<RX>) -> Self {
        match e {
            ReadExactError::UnexpectedEof => Self::UnexpectedEof,
            ReadExactError::Other(e) => Self::Read(e),
        }
    }
}
