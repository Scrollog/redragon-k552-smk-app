//! Sends one request at a time and waits for its reply.

use crate::error::{Error, Result};
use crate::protocol::*;
use crate::transport::{Packet, Transport};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const TIMEOUT: Duration = Duration::from_secs(2);
const RETRIES: usize = 2;
/// Enough to empty any queue of old replies without looping forever.
const DRAIN_MAX: usize = 128;

pub struct Client<T: Transport> {
    transport: T,
    seq: u8,
}

impl<T: Transport> Client<T> {
    pub fn new(transport: T) -> Self {
        // any start works; a varying one avoids matching replies left by an earlier run
        let seq = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.subsec_micros() as u8).unwrap_or(0);
        Client { transport, seq }
    }

    fn send(&mut self, cmd: u8, args: &[u8]) -> Result<()> {
        let mut packet: Packet = [0; 32];
        self.seq = self.seq.wrapping_add(1);
        packet[0] = REPORT_ID;
        packet[1] = cmd;
        packet[2] = self.seq;
        packet[3..3 + args.len()].copy_from_slice(args);
        Ok(self.transport.send(&packet)?)
    }

    /// One try, no retry.
    fn request(&mut self, cmd: u8, args: &[u8]) -> Result<[u8; READ_MAX]> {
        for _ in 0..DRAIN_MAX {
            if self.transport.recv(Duration::ZERO)?.is_none() {
                break;
            }
        }
        self.send(cmd, args)?;

        let deadline = Instant::now() + TIMEOUT;
        loop {
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Err(Error::Timeout);
            }
            let Some(reply) = self.transport.recv(left)? else {
                return Err(Error::Timeout);
            };
            if reply[0] != REPORT_ID || reply[1] != cmd || reply[2] != self.seq {
                continue; // not ours
            }
            return match reply[3] {
                STATUS_OK => Ok(reply[4..].try_into().expect("28 bytes")),
                STATUS_UNKNOWN_COMMAND => Err(Error::UnknownCommand),
                STATUS_BAD_ARGUMENT => Err(Error::BadArgument),
                other => Err(Error::UnexpectedStatus(other)),
            };
        }
    }

    /// For requests that change nothing.
    fn request_retry(&mut self, cmd: u8, args: &[u8]) -> Result<[u8; READ_MAX]> {
        for _ in 0..RETRIES {
            match self.request(cmd, args) {
                Err(Error::Timeout) => {}
                other => return other,
            }
        }
        self.request(cmd, args)
    }

    /// Notices an unplugged cable without sending anything.
    pub fn alive(&mut self) -> Result<()> {
        self.transport.recv(Duration::ZERO)?;
        Ok(())
    }

    pub fn info(&mut self) -> Result<Info> {
        let info = Info::parse(&self.request_retry(CMD_INFO, &[])?);
        info.check()?;
        Ok(info)
    }

    pub fn read(&mut self, region: Region, offset: usize, len: usize) -> Result<Vec<u8>> {
        let mut out = Vec::with_capacity(len);
        while out.len() < len {
            let n = (len - out.len()).min(READ_MAX);
            let [lo, hi] = ((offset + out.len()) as u16).to_le_bytes();
            let data = self.request_retry(CMD_READ, &[region.id(), lo, hi, n as u8])?;
            out.extend_from_slice(&data[..n]);
        }
        Ok(out)
    }

    fn write_chunk(&mut self, region: Region, offset: usize, data: &[u8]) -> Result<()> {
        debug_assert!(data.len() <= WRITE_MAX);
        let [lo, hi] = (offset as u16).to_le_bytes();
        let mut args = vec![region.id(), lo, hi, data.len() as u8];
        args.extend_from_slice(data);
        match self.request(CMD_WRITE, &args) {
            Err(Error::Timeout) => {
                // the request or only its reply may be lost
                if self.read(region, offset, data.len())? != data {
                    self.request(CMD_WRITE, &args)?;
                }
                Ok(())
            }
            other => other.map(|_| ()),
        }
    }

    /// Writes the chunks in the given order, then reads them back.
    pub fn write(&mut self, region: Region, chunks: &[(usize, &[u8])]) -> Result<()> {
        for (offset, data) in chunks {
            self.write_chunk(region, *offset, data)?;
        }
        self.verify(region, chunks)
    }

    fn verify(&mut self, region: Region, chunks: &[(usize, &[u8])]) -> Result<()> {
        for (offset, data) in chunks {
            if self.read(region, *offset, data.len())? != *data {
                return Err(Error::VerifyMismatch(region));
            }
        }
        Ok(())
    }

    /// Stores regions permanently. `expected` is checked against the keyboard first.
    pub fn save(&mut self, expected: &[(Region, &[u8])]) -> Result<()> {
        let mask = expected.iter().fold(0, |m, (r, _)| m | r.mask());
        self.verify_all(expected)?;
        match self.request(CMD_SAVE, &[mask]) {
            Err(Error::Timeout) => {
                // saving the same data twice does not wear the flash
                self.verify_all(expected)?;
                self.request(CMD_SAVE, &[mask]).map(|_| ())
            }
            other => other.map(|_| ()),
        }
    }

    fn verify_all(&mut self, expected: &[(Region, &[u8])]) -> Result<()> {
        expected.iter().try_for_each(|(region, data)| self.verify(*region, &[(0, data)]))
    }

    /// Never repeated by itself: after a timeout the caller reads everything again.
    pub fn reset(&mut self, mask: u8) -> Result<()> {
        self.request(CMD_RESET, &[RESET_GUARD, mask]).map(|_| ())
    }

    /// Protocol 2 only.
    pub fn status(&mut self) -> Result<Status> {
        Ok(Status::parse(&self.request_retry(CMD_STATUS, &[])?))
    }

    /// Permanent, and protocol 2 only. Checked by asking the keyboard again.
    pub fn set_number(&mut self, number: Number) -> Result<Info> {
        let [a, b, c, d] = number;
        match self.request(CMD_NUMBER, &[b'I', b'D', a, b, c, d]) {
            // the request or only its reply may be lost: INFO tells
            Ok(_) | Err(Error::Timeout) => {}
            Err(error) => return Err(error),
        }
        let info = self.info()?;
        if info.number == Some(number) { Ok(info) } else { Err(Error::Timeout) }
    }

    /// The keyboard restarts without a reply.
    pub fn restart(&mut self) -> Result<()> {
        self.send(CMD_RESTART, b"RST")
    }
}
