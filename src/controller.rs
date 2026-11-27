//! Frame exchange with the controller over the serial halves.

use embedded_io_async::{Read, ReadReady, Write};

/// SEC61x superheat controller.
pub struct Controller<TX, RX> {
    tx: TX,
    rx: RX,
}

impl<TX: Write, RX: Read + ReadReady> Controller<TX, RX> {
    /// Create a controller from separate halves of the serial interface.
    pub const fn new(tx: TX, rx: RX) -> Self {
        Self { tx, rx }
    }

    /// Give back the serial halves.
    pub fn release(self) -> (TX, RX) {
        (self.tx, self.rx)
    }
}
