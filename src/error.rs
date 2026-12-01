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

impl<TX, RX> core::fmt::Display for Error<TX, RX> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str(match self {
            Self::Read(_) => "serial read failed",
            Self::Write(_) => "serial write failed",
            Self::UnexpectedEof => "serial input ended before a full response",
            Self::Overflow => "response does not fit the receive buffer",
            Self::Modbus(_) => "modbus request failed",
        })
    }
}

impl<TX, RX> core::error::Error for Error<TX, RX>
where
    TX: core::error::Error + 'static,
    RX: core::error::Error + 'static,
{
    fn source(&self) -> Option<&(dyn core::error::Error + 'static)> {
        match self {
            Self::Read(e) => Some(e),
            Self::Write(e) => Some(e),
            Self::UnexpectedEof | Self::Overflow => None,
            Self::Modbus(e) => Some(e),
        }
    }
}
