//! Frame exchange with the controller over the serial halves.

use embedded_io_async::{Read, ReadReady, Write};

use crate::Error;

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
        Controller::new(Tx::default(), Rx { stale, reply })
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
}
