pub mod serial;

/// Trait for emulated I/O devices.
/// Devices are memory-mapped: reads and writes to specific
/// address offsets trigger device behavior.
pub trait Device {
    fn read(&mut self, offset: u64, size: u32) -> u64;
    fn write(&mut self, offset: u64, size: u32, value: u64);
    fn name(&self) -> &str;
}
