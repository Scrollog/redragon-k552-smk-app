//! Simulated keyboard. It follows `app.c` of the firmware: same packets, temporary
//! memory (RAM) and saved memory (flash). It can also fail on purpose.

use crate::defaults;
use crate::protocol::*;
use crate::transport::{Packet, Transport, TransportError};
use std::collections::VecDeque;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

const FIRMWARE_WRITE_MAX: usize = 25;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fault {
    /// The request never arrives.
    DropRequest,
    /// The request runs, but its reply is lost.
    DropReply,
    /// The reply comes with another sequence number.
    WrongSeq,
    /// The reply only arrives after the next request was sent.
    LateReply,
    /// A WRITE stores a wrong byte and still replies ok.
    CorruptWrite,
    /// The cable is pulled before the request arrives.
    Unplug,
}

pub struct State {
    pub info: [u8; READ_MAX],
    pub ram: [Vec<u8>; 4],
    pub flash: [Option<Vec<u8>>; 4],
    /// Times each flash region was really written.
    pub flash_writes: [usize; 4],
    /// Every request that arrived.
    pub log: Vec<Packet>,
    /// `(command, fault)`: the fault hits the next request with that command.
    pub faults: VecDeque<(u8, Fault)>,
    pub restarts: usize,
    pub number_writes: usize,
    pub pc_colors: bool,
    pub win_locked: bool,
    plugged: bool,
    /// Connections opened before an unplug stay dead.
    generation: u32,
    replies: VecDeque<Packet>,
    late: Option<Packet>,
}

/// The keyboard itself. Clones share the same keyboard.
#[derive(Clone)]
pub struct SimKeyboard(Arc<Mutex<State>>);

/// One open connection to it.
pub struct SimTransport {
    keyboard: SimKeyboard,
    generation: u32,
}

fn defaults_of(region: Region, layers: usize) -> Vec<u8> {
    match region {
        Region::Settings => defaults::SETTINGS.to_vec(),
        Region::Keymap => defaults::keymap_bytes(layers),
        Region::Colors => vec![255; CELLS * 3],
        Region::Macros => vec![0; 480],
    }
}

impl Default for SimKeyboard {
    fn default() -> Self {
        Self::new()
    }
}

impl SimKeyboard {
    /// With protocol 1.
    pub fn new() -> Self {
        Self::build([1, 1, 0, ROWS as u8, COLS as u8, 2, 16, 5])
    }

    pub fn v2() -> Self {
        let keyboard = Self::build([2, 2, 0, ROWS as u8, COLS as u8, 4, 16, 8]);
        keyboard.state().info[16..20].copy_from_slice(MODEL);
        keyboard
    }

    fn build(start: [u8; 8]) -> Self {
        let mut info = [0; READ_MAX];
        info[..8].copy_from_slice(&start);
        let ram = Region::ALL.map(|r| defaults_of(r, start[5] as usize));
        for (i, data) in ram.iter().enumerate() {
            info[8 + i * 2..10 + i * 2].copy_from_slice(&(data.len() as u16).to_le_bytes());
        }
        SimKeyboard(Arc::new(Mutex::new(State {
            info,
            ram,
            flash: Default::default(),
            flash_writes: [0; 4],
            log: Vec::new(),
            faults: VecDeque::new(),
            restarts: 0,
            number_writes: 0,
            pc_colors: false,
            win_locked: false,
            plugged: true,
            generation: 0,
            replies: VecDeque::new(),
            late: None,
        })))
    }

    pub fn state(&self) -> MutexGuard<'_, State> {
        self.0.lock().expect("simulator lock")
    }

    pub fn open(&self) -> SimTransport {
        let generation = self.state().generation;
        SimTransport { keyboard: self.clone(), generation }
    }

    pub fn fault(&self, cmd: u8, fault: Fault) {
        self.state().faults.push_back((cmd, fault));
    }

    pub fn unplug(&self) {
        self.state().unplug();
    }

    /// Plugs the cable: the saved memory is loaded, the rest is lost.
    pub fn plug(&self) {
        self.state().power_up();
    }

    /// Plugs the cable while holding Backspace.
    pub fn plug_holding_backspace(&self) {
        let mut s = self.state();
        s.flash = Default::default();
        s.power_up();
    }

    /// A light key on the Fn layer: changes one byte and saves it. Protocol 1 saves all the
    /// settings.
    pub fn press_fn_light(&self, byte: usize, value: u8) {
        let mut s = self.state();
        s.ram[0][byte] = value;
        if s.info[0] == 1 {
            return s.save(Region::Settings);
        }
        let mut saved = s.saved(Region::Settings);
        saved[byte] = value;
        s.flash[0] = Some(saved);
        s.flash_writes[0] += 1;
    }
}

impl State {
    pub fn is_plugged(&self) -> bool {
        self.plugged
    }

    fn unplug(&mut self) {
        self.plugged = false;
        self.generation += 1;
        self.replies.clear();
        self.late = None;
    }

    fn power_up(&mut self) {
        for region in Region::ALL {
            self.ram[region as usize] = self.saved(region);
        }
        self.plugged = true;
    }

    fn defaults(&self, region: Region) -> Vec<u8> {
        defaults_of(region, self.info[5] as usize)
    }

    /// What a power cycle brings back.
    fn saved(&self, region: Region) -> Vec<u8> {
        self.flash[region as usize].clone().unwrap_or_else(|| self.defaults(region))
    }

    fn save(&mut self, region: Region) {
        let i = region as usize;
        if self.flash[i].as_ref() != Some(&self.ram[i]) {
            self.flash[i] = Some(self.ram[i].clone());
            self.flash_writes[i] += 1;
        }
    }

    /// Returns where the request points to, or `None` if it is invalid.
    fn range(&self, p: &Packet, max: usize) -> Option<(usize, std::ops::Range<usize>)> {
        let size = self.ram.get(p[3] as usize)?.len();
        let offset = u16::from_le_bytes([p[4], p[5]]) as usize;
        let len = p[6] as usize;
        (len != 0 && len <= max && offset < size && len <= size - offset).then(|| (p[3] as usize, offset..offset + len))
    }

    fn handle(&mut self, p: &Packet, corrupt: bool) -> Option<Packet> {
        let mut reply: Packet = [0; 32];
        reply[0] = REPORT_ID;
        reply[1] = p[1];
        reply[2] = p[2];
        reply[3] = STATUS_BAD_ARGUMENT;
        match p[1] {
            CMD_INFO => {
                reply[4..].copy_from_slice(&self.info);
                reply[3] = STATUS_OK;
            }
            CMD_READ => {
                if let Some((region, range)) = self.range(p, READ_MAX) {
                    reply[4..4 + range.len()].copy_from_slice(&self.ram[region][range]);
                    reply[3] = STATUS_OK;
                }
            }
            CMD_WRITE => {
                if let Some((region, range)) = self.range(p, FIRMWARE_WRITE_MAX) {
                    let start = range.start;
                    let len = range.len();
                    self.ram[region][range].copy_from_slice(&p[7..7 + len]);
                    if corrupt {
                        self.ram[region][start] ^= 1;
                    }
                    if region == 0 {
                        clamp_settings(&mut self.ram[0], self.info[7]);
                    }
                    reply[3] = STATUS_OK;
                }
            }
            CMD_SAVE => {
                for region in Region::ALL {
                    if p[3] & region.mask() != 0 {
                        self.save(region);
                    }
                }
                reply[3] = STATUS_OK;
            }
            CMD_RESET => {
                if p[3] == RESET_GUARD {
                    for region in Region::ALL {
                        if p[4] & region.mask() != 0 {
                            self.ram[region as usize] = self.defaults(region);
                            self.flash[region as usize] = None;
                        }
                    }
                    reply[3] = STATUS_OK;
                }
            }
            CMD_RESTART => {
                if &p[3..6] == b"RST" {
                    self.restarts += 1;
                    self.unplug();
                    self.power_up();
                    return None;
                }
            }
            CMD_STATUS if self.info[0] >= 2 => {
                let unsaved = Region::ALL.iter().filter(|r| self.ram[**r as usize] != self.saved(**r));
                reply[4] = unsaved.fold(0, |m, r| m | r.mask());
                reply[5] = self.pc_colors as u8 | (self.win_locked as u8) << 1;
                reply[3] = STATUS_OK;
            }
            CMD_NUMBER if self.info[0] >= 2 => {
                if &p[3..5] == b"ID" && p[5..9] != [0; 4] {
                    self.info[20..24].copy_from_slice(&p[5..9]);
                    self.number_writes += 1;
                    reply[3] = STATUS_OK;
                }
            }
            _ => reply[3] = STATUS_UNKNOWN_COMMAND,
        }
        Some(reply)
    }
}

fn clamp_settings(s: &mut [u8], effects: u8) {
    if s[0] >= effects {
        s[0] = 0;
    }
    s[2] = s[2].clamp(1, 16);
    s[3] = s[3].min(effects);
    s[5] = s[5].clamp(1, 16);
    s[6] = s[6].min(1);
}

impl SimTransport {
    fn alive(&self) -> Result<MutexGuard<'_, State>, TransportError> {
        let s = self.keyboard.state();
        if s.plugged && s.generation == self.generation { Ok(s) } else { Err(TransportError::Disconnected) }
    }
}

impl Transport for SimTransport {
    fn send(&mut self, packet: &Packet) -> Result<(), TransportError> {
        let mut s = self.alive()?;
        let hit = s.faults.front().is_some_and(|(cmd, _)| *cmd == packet[1]);
        let fault = if hit { s.faults.pop_front().map(|f| f.1) } else { None };
        match fault {
            Some(Fault::Unplug) => {
                s.unplug();
                return Err(TransportError::Disconnected);
            }
            Some(Fault::DropRequest) => return Ok(()),
            _ => {}
        }
        if packet[0] != REPORT_ID {
            return Ok(());
        }
        s.log.push(*packet);
        let late = s.late.take();
        s.replies.extend(late);
        if let Some(mut reply) = s.handle(packet, fault == Some(Fault::CorruptWrite)) {
            match fault {
                Some(Fault::DropReply) => {}
                Some(Fault::LateReply) => s.late = Some(reply),
                Some(Fault::WrongSeq) => {
                    reply[2] = reply[2].wrapping_add(100);
                    s.replies.push_back(reply);
                }
                _ => s.replies.push_back(reply),
            }
        }
        Ok(())
    }

    /// Never really waits: with nothing to deliver, the timeout passes at once.
    fn recv(&mut self, _timeout: Duration) -> Result<Option<Packet>, TransportError> {
        Ok(self.alive()?.replies.pop_front())
    }
}
