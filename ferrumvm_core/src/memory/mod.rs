#[cfg(feature = "alloc")]
use alloc::vec;
#[cfg(feature = "alloc")]
use alloc::vec::Vec;

#[derive(Debug)]
pub enum MemoryError {
    OutOfBounds(u64),
}

/// Trait abstracting guest physical memory access.
/// All addresses are guest physical addresses.
pub trait GuestMemory {
    fn read_u8(&self, addr: u64) -> Result<u8, MemoryError>;
    fn read_u16(&self, addr: u64) -> Result<u16, MemoryError>;
    fn read_u32(&self, addr: u64) -> Result<u32, MemoryError>;
    fn read_u64(&self, addr: u64) -> Result<u64, MemoryError>;
    fn write_u8(&mut self, addr: u64, val: u8) -> Result<(), MemoryError>;
    fn write_u16(&mut self, addr: u64, val: u16) -> Result<(), MemoryError>;
    fn write_u32(&mut self, addr: u64, val: u32) -> Result<(), MemoryError>;
    fn write_u64(&mut self, addr: u64, val: u64) -> Result<(), MemoryError>;
    fn read_bytes(&self, addr: u64, buf: &mut [u8]) -> Result<(), MemoryError>;
    fn write_bytes(&mut self, addr: u64, data: &[u8]) -> Result<(), MemoryError>;
    fn size(&self) -> u64;
}

/// Flat, linear guest memory backed by a Vec<u8>.
#[cfg(feature = "alloc")]
pub struct LinearMemory {
    data: Vec<u8>,
    base_addr: u64,
}

#[cfg(feature = "alloc")]
impl LinearMemory {
    pub fn new(size: usize, base_addr: u64) -> Self {
        Self {
            data: vec![0u8; size],
            base_addr,
        }
    }

    pub fn load(&mut self, addr: u64, data: &[u8]) -> Result<(), MemoryError> {
        let start = self.offset(addr)?;
        if start + data.len() > self.data.len() {
            return Err(MemoryError::OutOfBounds(addr));
        }
        self.data[start..start + data.len()].copy_from_slice(data);
        Ok(())
    }

    fn offset(&self, addr: u64) -> Result<usize, MemoryError> {
        if addr < self.base_addr {
            return Err(MemoryError::OutOfBounds(addr));
        }
        let off = (addr - self.base_addr) as usize;
        if off >= self.data.len() {
            return Err(MemoryError::OutOfBounds(addr));
        }
        Ok(off)
    }
}

#[cfg(feature = "alloc")]
impl GuestMemory for LinearMemory {
    fn read_u8(&self, addr: u64) -> Result<u8, MemoryError> {
        let off = self.offset(addr)?;
        Ok(self.data[off])
    }

    fn read_u16(&self, addr: u64) -> Result<u16, MemoryError> {
        let off = self.offset(addr)?;
        if off + 2 > self.data.len() {
            return Err(MemoryError::OutOfBounds(addr));
        }
        Ok(u16::from_le_bytes([self.data[off], self.data[off + 1]]))
    }

    fn read_u32(&self, addr: u64) -> Result<u32, MemoryError> {
        let off = self.offset(addr)?;
        if off + 4 > self.data.len() {
            return Err(MemoryError::OutOfBounds(addr));
        }
        let bytes: [u8; 4] = self.data[off..off + 4].try_into().unwrap();
        Ok(u32::from_le_bytes(bytes))
    }

    fn read_u64(&self, addr: u64) -> Result<u64, MemoryError> {
        let off = self.offset(addr)?;
        if off + 8 > self.data.len() {
            return Err(MemoryError::OutOfBounds(addr));
        }
        let bytes: [u8; 8] = self.data[off..off + 8].try_into().unwrap();
        Ok(u64::from_le_bytes(bytes))
    }

    fn write_u8(&mut self, addr: u64, val: u8) -> Result<(), MemoryError> {
        let off = self.offset(addr)?;
        self.data[off] = val;
        Ok(())
    }

    fn write_u16(&mut self, addr: u64, val: u16) -> Result<(), MemoryError> {
        let off = self.offset(addr)?;
        if off + 2 > self.data.len() {
            return Err(MemoryError::OutOfBounds(addr));
        }
        let bytes = val.to_le_bytes();
        self.data[off..off + 2].copy_from_slice(&bytes);
        Ok(())
    }

    fn write_u32(&mut self, addr: u64, val: u32) -> Result<(), MemoryError> {
        let off = self.offset(addr)?;
        if off + 4 > self.data.len() {
            return Err(MemoryError::OutOfBounds(addr));
        }
        let bytes = val.to_le_bytes();
        self.data[off..off + 4].copy_from_slice(&bytes);
        Ok(())
    }

    fn write_u64(&mut self, addr: u64, val: u64) -> Result<(), MemoryError> {
        let off = self.offset(addr)?;
        if off + 8 > self.data.len() {
            return Err(MemoryError::OutOfBounds(addr));
        }
        let bytes = val.to_le_bytes();
        self.data[off..off + 8].copy_from_slice(&bytes);
        Ok(())
    }

    fn read_bytes(&self, addr: u64, buf: &mut [u8]) -> Result<(), MemoryError> {
        let off = self.offset(addr)?;
        if off + buf.len() > self.data.len() {
            return Err(MemoryError::OutOfBounds(addr));
        }
        buf.copy_from_slice(&self.data[off..off + buf.len()]);
        Ok(())
    }

    fn write_bytes(&mut self, addr: u64, data: &[u8]) -> Result<(), MemoryError> {
        let off = self.offset(addr)?;
        if off + data.len() > self.data.len() {
            return Err(MemoryError::OutOfBounds(addr));
        }
        self.data[off..off + data.len()].copy_from_slice(data);
        Ok(())
    }

    fn size(&self) -> u64 {
        self.data.len() as u64
    }
}
