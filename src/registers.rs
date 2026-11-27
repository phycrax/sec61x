//! Registers of the manual's communication table.

use embedded_io_async::{Read, ReadReady, Write};

use crate::{Controller, Error, Status};

/// Wire address of the holding register the manual lists as `addr`.
///
/// The manual numbers holding registers from 40001.
const fn holding(addr: u16) -> u16 {
    addr - 40001
}

const OPERATION_STATUS: u16 = holding(40102);

impl<TX: Write, RX: Read + ReadReady> Controller<TX, RX> {
    /// Read the operation status.
    pub async fn read_status(&mut self) -> Result<Status, Error<TX::Error, RX::Error>> {
        Ok(Status::from_bits(self.read_holding(OPERATION_STATUS).await?))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mock::{block_on, controller, with_crc};

    #[test]
    fn reads_operation_status() {
        let reply = with_crc(&[0x01, 0x03, 0x02, 0x81, 0x05]);
        let mut ctl = controller(&[], &reply);

        let status = block_on(ctl.read_status()).unwrap();

        assert_eq!(status, Status::from_bits(0x8105));
        let (tx, _) = ctl.release();
        assert_eq!(tx.buf[..tx.len], with_crc(&[0x01, 0x03, 0x00, 0x65, 0x00, 0x01])[..]);
    }
}
