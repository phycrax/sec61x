//! Registers of the manual's communication table.
//!
//! Measurements come in the units the controller is set to display, metric
//! or imperial.

use embedded_io_async::{Read, ReadReady, Write};

use crate::{Alarms, Controller, Error, Status};

/// Wire address of the holding register the manual lists as `addr`.
///
/// The manual numbers holding registers from 40001.
const fn holding(addr: u16) -> u16 {
    addr - 40001
}

const OPERATION_STATUS: u16 = holding(40102);
const ALARM_STATUS: u16 = holding(40110);
const SUPERHEAT: u16 = holding(40111);
const SATURATION_TEMPERATURE: u16 = holding(40112);
const PRESSURE: u16 = holding(40113);
const TEMPERATURE: u16 = holding(40114);
const OPENING: u16 = holding(40116);

impl<TX: Write, RX: Read + ReadReady> Controller<TX, RX> {
    /// Read the operation status.
    pub async fn read_status(&mut self) -> Result<Status, Error<TX::Error, RX::Error>> {
        Ok(Status::from_bits(self.read_holding(OPERATION_STATUS).await?))
    }

    /// Read the active alarms, or `None` if there are none.
    pub async fn read_alarms(&mut self) -> Result<Option<Alarms>, Error<TX::Error, RX::Error>> {
        Ok(Alarms::from_bits(self.read_holding(ALARM_STATUS).await?))
    }

    /// Read the present superheat, in 0.1 K (0.1 °F).
    pub async fn read_superheat(&mut self) -> Result<i16, Error<TX::Error, RX::Error>> {
        Ok(self.read_holding(SUPERHEAT).await?.cast_signed())
    }

    /// Read the present saturation temperature, in 0.1 °C (0.1 °F).
    pub async fn read_saturation_temperature(&mut self) -> Result<i16, Error<TX::Error, RX::Error>> {
        Ok(self.read_holding(SATURATION_TEMPERATURE).await?.cast_signed())
    }

    /// Read the present evaporator outlet pressure, in 0.1 bar (0.1 psi) gauge.
    pub async fn read_pressure(&mut self) -> Result<i16, Error<TX::Error, RX::Error>> {
        Ok(self.read_holding(PRESSURE).await?.cast_signed())
    }

    /// Read the present evaporator outlet temperature, in 0.1 °C (0.1 °F).
    pub async fn read_temperature(&mut self) -> Result<i16, Error<TX::Error, RX::Error>> {
        Ok(self.read_holding(TEMPERATURE).await?.cast_signed())
    }

    /// Read the present EEV opening, in 0.1 %.
    pub async fn read_opening(&mut self) -> Result<u16, Error<TX::Error, RX::Error>> {
        self.read_holding(OPENING).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mock::{Rx, Tx, block_on, controller, with_crc};

    /// Run `op` against a controller that answers a read of wire address
    /// `reg` with `value`, and check that it asked for that register only.
    fn read<T>(reg: u16, value: u16, op: impl AsyncFnOnce(&mut Controller<Tx, Rx<'_>>) -> T) -> T {
        let [hi, lo] = value.to_be_bytes();
        let reply = with_crc(&[0x01, 0x03, 0x02, hi, lo]);
        let mut ctl = controller(&[], &reply);

        let out = block_on(op(&mut ctl));

        let [hi, lo] = reg.to_be_bytes();
        let (tx, _) = ctl.release();
        assert_eq!(tx.buf[..tx.len], with_crc(&[0x01, 0x03, hi, lo, 0x00, 0x01])[..]);
        out
    }

    #[test]
    fn reads_operation_status() {
        let status = read(0x65, 0x8105, async |c| c.read_status().await);
        assert_eq!(status, Ok(Status::from_bits(0x8105)));
    }

    #[test]
    fn reads_alarm_status() {
        let alarms = read(0x6D, 0x0101, async |c| c.read_alarms().await);
        assert_eq!(alarms, Ok(Alarms::from_bits(0x0101)));
    }

    #[test]
    fn reads_measurements() {
        assert_eq!(read(0x6E, 0xFFF6, async |c| c.read_superheat().await), Ok(-10));
        assert_eq!(
            read(0x6F, 0xFE0C, async |c| c.read_saturation_temperature().await),
            Ok(-500)
        );
        assert_eq!(read(0x70, 0x0023, async |c| c.read_pressure().await), Ok(35));
        assert_eq!(read(0x71, 0x0064, async |c| c.read_temperature().await), Ok(100));
        assert_eq!(read(0x73, 0x03E8, async |c| c.read_opening().await), Ok(1000));
    }
}
