//! In-memory serial halves for tests.

use core::convert::Infallible;
use core::pin::pin;
use core::task::{Context, Poll, Waker};

use embedded_io_async::{ErrorType, Read, ReadReady, Write};
use heapless::Vec;

use crate::Controller;

/// Records the bytes written to it.
#[derive(Default)]
pub(crate) struct Tx {
    pub(crate) buf: [u8; 32],
    pub(crate) len: usize,
    pub(crate) flushed: bool,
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
pub(crate) struct Rx<'a> {
    pub(crate) stale: &'a [u8],
    pub(crate) reply: &'a [u8],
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

/// Controller at ID 1 on mock halves.
pub(crate) fn controller<'a>(stale: &'a [u8], reply: &'a [u8]) -> Controller<Tx, Rx<'a>> {
    Controller::new(Tx::default(), Rx { stale, reply }, 1)
}

/// `bytes` followed by their Modbus CRC.
pub(crate) fn with_crc(bytes: &[u8]) -> Vec<u8, 32> {
    let mut crc: u16 = 0xFFFF;
    for b in bytes {
        crc ^= u16::from(*b);
        for _ in 0..8 {
            crc = if crc & 1 != 0 { (crc >> 1) ^ 0xA001 } else { crc >> 1 };
        }
    }

    let mut frame = Vec::from_slice(bytes).unwrap();
    frame.extend_from_slice(&crc.to_le_bytes()).unwrap();
    frame
}

/// Mocks never block, so a single poll completes the future.
pub(crate) fn block_on<F: Future>(fut: F) -> F::Output {
    let mut cx = Context::from_waker(Waker::noop());
    match pin!(fut).poll(&mut cx) {
        Poll::Ready(out) => out,
        Poll::Pending => panic!("mock serial blocked"),
    }
}
