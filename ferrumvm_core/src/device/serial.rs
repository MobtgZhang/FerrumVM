use super::Device;

#[cfg(feature = "alloc")]
use alloc::collections::VecDeque;
#[cfg(feature = "alloc")]
use alloc::vec::Vec;

const DATA_REG: u64 = 0;
const IER_REG: u64 = 1;
const LCR_REG: u64 = 3;
const MCR_REG: u64 = 4;
const LSR_REG: u64 = 5;
const MSR_REG: u64 = 6;

const LSR_DATA_READY: u8 = 0x01;
const LSR_THR_EMPTY: u8 = 0x20;
const LSR_IDLE: u8 = 0x40;

/// Emulated 16550 UART serial port.
/// Supports basic TX/RX with DLAB for baud rate configuration.
#[cfg(feature = "alloc")]
pub struct Serial16550 {
    input_buffer: VecDeque<u8>,
    output_buffer: Vec<u8>,
    ier: u8,
    lcr: u8,
    mcr: u8,
    divisor: u16,
}

#[cfg(feature = "alloc")]
impl Serial16550 {
    pub fn new() -> Self {
        Self {
            input_buffer: VecDeque::new(),
            output_buffer: Vec::new(),
            ier: 0,
            lcr: 0,
            mcr: 0,
            divisor: 12,
        }
    }

    pub fn push_input(&mut self, byte: u8) {
        self.input_buffer.push_back(byte);
    }

    pub fn take_output(&mut self) -> Vec<u8> {
        core::mem::take(&mut self.output_buffer)
    }

    fn dlab(&self) -> bool {
        self.lcr & 0x80 != 0
    }
}

#[cfg(feature = "alloc")]
impl Default for Serial16550 {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(feature = "alloc")]
impl Device for Serial16550 {
    fn read(&mut self, offset: u64, _size: u32) -> u64 {
        match offset {
            DATA_REG => {
                if self.dlab() {
                    (self.divisor & 0xFF) as u64
                } else {
                    self.input_buffer.pop_front().unwrap_or(0) as u64
                }
            }
            IER_REG => {
                if self.dlab() {
                    ((self.divisor >> 8) & 0xFF) as u64
                } else {
                    self.ier as u64
                }
            }
            LCR_REG => self.lcr as u64,
            MCR_REG => self.mcr as u64,
            LSR_REG => {
                let mut lsr = LSR_THR_EMPTY | LSR_IDLE;
                if !self.input_buffer.is_empty() {
                    lsr |= LSR_DATA_READY;
                }
                lsr as u64
            }
            MSR_REG => 0xB0,
            _ => 0,
        }
    }

    fn write(&mut self, offset: u64, _size: u32, value: u64) {
        let val = value as u8;
        match offset {
            DATA_REG => {
                if self.dlab() {
                    self.divisor = (self.divisor & 0xFF00) | val as u16;
                } else {
                    self.output_buffer.push(val);
                }
            }
            IER_REG => {
                if self.dlab() {
                    self.divisor = (self.divisor & 0x00FF) | ((val as u16) << 8);
                } else {
                    self.ier = val;
                }
            }
            LCR_REG => self.lcr = val,
            MCR_REG => self.mcr = val,
            _ => {}
        }
    }

    fn name(&self) -> &str {
        "16550 UART"
    }
}
