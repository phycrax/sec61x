//! Frame exchange with the controller over the serial halves.

use embedded_io_async::{Read, ReadReady, Write};
use heapless::Vec;
use rmodbus::client::ModbusRequest;
use rmodbus::{ErrorKind, ModbusProto, guess_response_frame_len};

use crate::Error;

/// Most registers the controller returns in one read.
pub const MAX_READ: usize = 32;

/// Most registers the controller accepts in one write.
pub const MAX_WRITE: usize = 100;

/// SEC61x superheat controller.
pub struct Controller<TX, RX> {
    tx: TX,
    rx: RX,
    id: u8,
}

impl<TX: Write, RX: Read + ReadReady> Controller<TX, RX> {
    /// Create a controller from separate halves of the serial interface,
    /// addressing Modbus ID `id`.
    ///
    /// The controller answers to its configured ID (register 40078) and to 255.
    pub const fn new(tx: TX, rx: RX, id: u8) -> Self {
        Self { tx, rx, id }
    }

    /// Give back the serial halves.
    pub fn release(self) -> (TX, RX) {
        (self.tx, self.rx)
    }

    /// Send `request`, then read its response frame into `response`.
    ///
    /// Stale input is discarded before sending, so leftovers of an earlier
    /// exchange can't end up in the response.
    ///
    /// `frame_len` is called with the bytes received so far and returns the
    /// total frame length, as far as it can tell from them. Reading continues
    /// until that many bytes are in, and stops once it returns a length not
    /// greater than what has been received. Return `0` up front for requests
    /// that get no response.
    ///
    /// Returns the received frame.
    pub async fn transfer<'r>(
        &mut self,
        request: &[u8],
        response: &'r mut [u8],
        mut frame_len: impl FnMut(&[u8]) -> usize,
    ) -> Result<&'r [u8], Error<TX::Error, RX::Error>> {
        let mut sink = [0u8; 16];
        while self.rx.read_ready().map_err(Error::Read)? {
            self.rx.read(&mut sink).await.map_err(Error::Read)?;
        }

        self.tx.write_all(request).await.map_err(Error::Write)?;
        self.tx.flush().await.map_err(Error::Write)?;

        let mut len = 0;
        loop {
            let need = frame_len(&response[..len]);
            if need <= len {
                break;
            }
            let buf = response.get_mut(len..need).ok_or(Error::Overflow)?;
            self.rx.read_exact(buf).await?;
            len = need;
        }

        Ok(&response[..len])
    }

    /// Read holding register `reg`.
    pub async fn read_holding(&mut self, reg: u16) -> Result<u16, Error<TX::Error, RX::Error>> {
        let mut value = [0];
        self.read_holdings(reg, &mut value).await?;

        Ok(value[0])
    }

    /// Read consecutive holding registers, starting at `reg`, into `values`.
    ///
    /// At most [`MAX_READ`] registers can be read at once.
    pub async fn read_holdings(&mut self, reg: u16, values: &mut [u16]) -> Result<(), Error<TX::Error, RX::Error>> {
        if values.len() > MAX_READ {
            return Err(ErrorKind::OOB.into());
        }

        let mut mreq = ModbusRequest::new(self.id, ModbusProto::Rtu);
        let mut req: Vec<u8, 8> = Vec::new();
        mreq.generate_get_holdings(reg, values.len() as u16, &mut req)?;

        let mut buf = [0u8; 5 + 2 * MAX_READ];
        let resp = self.transfer(&req, &mut buf, frame_len).await?;

        let data = mreq.parse_slice(resp)?;
        if data.len() != 2 * values.len() {
            return Err(ErrorKind::FrameBroken.into());
        }
        let (words, _) = data.as_chunks::<2>();
        for (value, word) in values.iter_mut().zip(words) {
            *value = u16::from_be_bytes(*word);
        }

        Ok(())
    }

    /// Write `value` to holding register `reg`.
    pub async fn write_holding(&mut self, reg: u16, value: u16) -> Result<(), Error<TX::Error, RX::Error>> {
        let mut mreq = ModbusRequest::new(self.id, ModbusProto::Rtu);
        let mut req: Vec<u8, 8> = Vec::new();
        mreq.generate_set_holding(reg, value, &mut req)?;

        self.write(&mreq, &req).await
    }

    /// Write `values` to consecutive holding registers, starting at `reg`.
    ///
    /// At most [`MAX_WRITE`] registers can be written at once.
    pub async fn write_holdings(&mut self, reg: u16, values: &[u16]) -> Result<(), Error<TX::Error, RX::Error>> {
        if values.len() > MAX_WRITE {
            return Err(ErrorKind::OOB.into());
        }

        let mut mreq = ModbusRequest::new(self.id, ModbusProto::Rtu);
        let mut req: Vec<u8, { 9 + 2 * MAX_WRITE }> = Vec::new();
        mreq.generate_set_holdings_bulk(reg, values, &mut req)?;

        self.write(&mreq, &req).await
    }

    /// Send a write request and check that it was acknowledged.
    async fn write(&mut self, mreq: &ModbusRequest, req: &[u8]) -> Result<(), Error<TX::Error, RX::Error>> {
        let mut buf = [0u8; 8];
        let resp = self.transfer(req, &mut buf, frame_len).await?;

        Ok(mreq.parse_ok(resp)?)
    }
}

/// Length of the response frame, as far as the first bytes tell.
///
/// The first 3 bytes are enough to know the rest. Unknown function codes end
/// the read, and the response is then rejected as malformed.
fn frame_len(frame: &[u8]) -> usize {
    if frame.len() < 3 {
        return 3;
    }
    guess_response_frame_len(frame, ModbusProto::Rtu).map_or(frame.len(), usize::from)
}

#[cfg(test)]
mod tests {
    use core::convert::Infallible;
    use core::pin::pin;
    use core::task::{Context, Poll, Waker};

    use embedded_io_async::ErrorType;

    use super::*;

    /// Records the bytes written to it.
    #[derive(Default)]
    struct Tx {
        buf: [u8; 32],
        len: usize,
        flushed: bool,
    }

    impl ErrorType for Tx {
        type Error = Infallible;
    }

    impl Write for Tx {
        async fn write(&mut self, buf: &[u8]) -> Result<usize, Infallible> {
            self.buf[self.len..self.len + buf.len()].copy_from_slice(buf);
            self.len += buf.len();
            self.flushed = false;
            Ok(buf.len())
        }

        async fn flush(&mut self) -> Result<(), Infallible> {
            self.flushed = true;
            Ok(())
        }
    }

    /// Holds `stale` bytes as already buffered, then yields `reply` as if it
    /// arrived after the request, a few bytes per read.
    struct Rx<'a> {
        stale: &'a [u8],
        reply: &'a [u8],
    }

    impl ErrorType for Rx<'_> {
        type Error = Infallible;
    }

    impl ReadReady for Rx<'_> {
        fn read_ready(&mut self) -> Result<bool, Infallible> {
            Ok(!self.stale.is_empty())
        }
    }

    impl Read for Rx<'_> {
        async fn read(&mut self, buf: &mut [u8]) -> Result<usize, Infallible> {
            let src = if self.stale.is_empty() {
                &mut self.reply
            } else {
                &mut self.stale
            };
            let n = buf.len().min(src.len()).min(2);
            buf[..n].copy_from_slice(&src[..n]);
            *src = &src[n..];
            Ok(n)
        }
    }

    fn controller<'a>(stale: &'a [u8], reply: &'a [u8]) -> Controller<Tx, Rx<'a>> {
        Controller::new(Tx::default(), Rx { stale, reply }, 1)
    }

    /// Mocks never block, so a single poll completes the future.
    fn block_on<F: Future>(fut: F) -> F::Output {
        let mut cx = Context::from_waker(Waker::noop());
        match pin!(fut).poll(&mut cx) {
            Poll::Ready(out) => out,
            Poll::Pending => panic!("mock serial blocked"),
        }
    }

    /// 3-byte header whose last byte is the payload length, then a 2-byte trailer.
    fn frame_len(frame: &[u8]) -> usize {
        match frame {
            [_, _, n, ..] => 3 + *n as usize + 2,
            _ => 3,
        }
    }

    /// Read 2 holding registers from 0x006E at ID 1.
    const REQUEST: [u8; 8] = [0x01, 0x03, 0x00, 0x6E, 0x00, 0x02, 0xA5, 0xD6];
    /// Its response, carrying 0x0032 and 0x012C.
    const REPLY: [u8; 9] = [0x01, 0x03, 0x04, 0x00, 0x32, 0x01, 0x2C, 0x5B, 0xB1];

    #[test]
    fn sends_request_and_reads_response_frame() {
        let mut ctl = controller(&[], &REPLY);
        let mut buf = [0u8; 32];

        let resp = block_on(ctl.transfer(&REQUEST, &mut buf, frame_len)).unwrap();

        assert_eq!(resp, REPLY);
        let (tx, _) = ctl.release();
        assert_eq!(tx.buf[..tx.len], REQUEST);
        assert!(tx.flushed);
    }

    #[test]
    fn discards_stale_input() {
        let stale = [0xEE; 21];
        let mut ctl = controller(&stale, &REPLY);
        let mut buf = [0u8; 32];

        let resp = block_on(ctl.transfer(&REQUEST, &mut buf, frame_len)).unwrap();

        assert_eq!(resp, REPLY);
    }

    #[test]
    fn stops_at_frame_end() {
        let mut reply = [0xEE; REPLY.len() + 4];
        reply[..REPLY.len()].copy_from_slice(&REPLY);
        let mut ctl = controller(&[], &reply);
        let mut buf = [0u8; 32];

        let resp = block_on(ctl.transfer(&REQUEST, &mut buf, frame_len)).unwrap();

        assert_eq!(resp, REPLY);
        let (_, rx) = ctl.release();
        assert_eq!(rx.reply, [0xEE; 4]);
    }

    #[test]
    fn skips_read_when_no_response_expected() {
        let mut ctl = controller(&[], &REPLY);
        let mut buf = [0u8; 32];

        let resp = block_on(ctl.transfer(&REQUEST, &mut buf, |_| 0)).unwrap();

        assert!(resp.is_empty());
        let (tx, rx) = ctl.release();
        assert_eq!(tx.buf[..tx.len], REQUEST);
        assert_eq!(rx.reply, REPLY);
    }

    #[test]
    fn reports_truncated_response() {
        let mut ctl = controller(&[], &REPLY[..6]);
        let mut buf = [0u8; 32];

        let err = block_on(ctl.transfer(&REQUEST, &mut buf, frame_len)).unwrap_err();

        assert_eq!(err, Error::UnexpectedEof);
    }

    #[test]
    fn reports_response_longer_than_buffer() {
        let mut ctl = controller(&[], &REPLY);
        let mut buf = [0u8; 8];

        let err = block_on(ctl.transfer(&REQUEST, &mut buf, frame_len)).unwrap_err();

        assert_eq!(err, Error::Overflow);
    }

    #[test]
    fn reads_holding_registers() {
        let mut ctl = controller(&[], &REPLY);
        let mut values = [0u16; 2];

        block_on(ctl.read_holdings(0x6E, &mut values)).unwrap();

        assert_eq!(values, [0x0032, 0x012C]);
        let (tx, _) = ctl.release();
        assert_eq!(tx.buf[..tx.len], REQUEST);
    }

    #[test]
    fn reads_holding_register() {
        let request = [0x01, 0x03, 0x00, 0x6E, 0x00, 0x01, 0xE5, 0xD7];
        let reply = [0x01, 0x03, 0x02, 0x00, 0x32, 0x39, 0x91];
        let mut ctl = controller(&[], &reply);

        let value = block_on(ctl.read_holding(0x6E)).unwrap();

        assert_eq!(value, 0x0032);
        let (tx, _) = ctl.release();
        assert_eq!(tx.buf[..tx.len], request);
    }

    #[test]
    fn reports_exception() {
        let reply = [0x01, 0x83, 0x02, 0xC0, 0xF1];
        let mut ctl = controller(&[], &reply);

        let err = block_on(ctl.read_holdings(0x6E, &mut [0; 2])).unwrap_err();

        assert_eq!(err, Error::Modbus(ErrorKind::IllegalDataAddress));
    }

    #[test]
    fn rejects_corrupt_response() {
        let mut reply = REPLY;
        reply[4] ^= 0x01;
        let mut ctl = controller(&[], &reply);

        let err = block_on(ctl.read_holdings(0x6E, &mut [0; 2])).unwrap_err();

        assert_eq!(err, Error::Modbus(ErrorKind::FrameCRCError));
    }

    #[test]
    fn rejects_wrong_register_count() {
        let reply = [0x01, 0x03, 0x00, 0x20, 0xF0];
        let mut ctl = controller(&[], &reply);

        let err = block_on(ctl.read_holdings(0x6E, &mut [0; 2])).unwrap_err();

        assert_eq!(err, Error::Modbus(ErrorKind::FrameBroken));
    }

    #[test]
    fn rejects_oversized_read() {
        let mut ctl = controller(&[], &REPLY);

        let err = block_on(ctl.read_holdings(0x6E, &mut [0; MAX_READ + 1])).unwrap_err();

        assert_eq!(err, Error::Modbus(ErrorKind::OOB));
        let (tx, _) = ctl.release();
        assert_eq!(tx.len, 0);
    }

    #[test]
    fn writes_holding_register() {
        let frame = [0x01, 0x06, 0x00, 0x48, 0x00, 0x01, 0xC8, 0x1C];
        let mut ctl = controller(&[], &frame);

        block_on(ctl.write_holding(0x48, 0x0001)).unwrap();

        let (tx, _) = ctl.release();
        assert_eq!(tx.buf[..tx.len], frame);
    }

    #[test]
    fn writes_holding_registers() {
        let request = [
            0x01, 0x10, 0x00, 0x48, 0x00, 0x03, 0x06, 0x00, 0x01, 0x00, 0x02, 0x00, 0x03, 0xB9, 0xBF,
        ];
        let reply = [0x01, 0x10, 0x00, 0x48, 0x00, 0x03, 0x00, 0x1E];
        let mut ctl = controller(&[], &reply);

        block_on(ctl.write_holdings(0x48, &[1, 2, 3])).unwrap();

        let (tx, _) = ctl.release();
        assert_eq!(tx.buf[..tx.len], request);
    }

    #[test]
    fn reports_write_exception() {
        let reply = [0x01, 0x86, 0x03, 0x02, 0x61];
        let mut ctl = controller(&[], &reply);

        let err = block_on(ctl.write_holding(0x48, 0xFFFF)).unwrap_err();

        assert_eq!(err, Error::Modbus(ErrorKind::IllegalDataValue));
    }

    #[test]
    fn rejects_oversized_write() {
        let mut ctl = controller(&[], &[]);

        let err = block_on(ctl.write_holdings(0x48, &[0; MAX_WRITE + 1])).unwrap_err();

        assert_eq!(err, Error::Modbus(ErrorKind::OOB));
        let (tx, _) = ctl.release();
        assert_eq!(tx.len, 0);
    }
}
