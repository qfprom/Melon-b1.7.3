//! Memory figures for the debug screen.
//!
//! Beta shows its Java heap, which Melon does not have. In its place stand the memory of the machine (the most
//! there is), what the process has reserved, and the part of that which is not in use.

/// Bytes, named as in Java's `Runtime`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Memory {
    pub max: i64,
    pub total: i64,
    pub free: i64,
}

impl Memory {
    fn new(machine: u64, reserved: u64, resident: u64) -> Self {
        let bytes = |v: u64| i64::try_from(v).unwrap_or(i64::MAX);
        let total = reserved.max(resident);
        Memory { max: bytes(machine), total: bytes(total), free: bytes(total - resident) }
    }
}

#[cfg(windows)]
pub fn read() -> Memory {
    /// `MEMORYSTATUSEX`
    #[repr(C)]
    #[derive(Default)]
    struct Machine {
        size: u32,
        load: u32,
        physical: u64,
        others: [u64; 6],
    }
    /// `PROCESS_MEMORY_COUNTERS`
    #[repr(C)]
    #[derive(Default)]
    struct Process {
        size: u32,
        faults: u32,
        peak_resident: usize,
        resident: usize,
        pools: [usize; 4],
        reserved: usize,
        peak_reserved: usize,
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn GlobalMemoryStatusEx(status: *mut Machine) -> i32;
        fn GetCurrentProcess() -> isize;
        fn K32GetProcessMemoryInfo(process: isize, counters: *mut Process, size: u32) -> i32;
    }
    let mut machine = Machine { size: std::mem::size_of::<Machine>() as u32, ..Machine::default() };
    let mut process = Process { size: std::mem::size_of::<Process>() as u32, ..Process::default() };
    // SAFETY: both structs have the layout of the Windows ones and say how large they are, and the calls only
    // write to them.
    let known = unsafe {
        GlobalMemoryStatusEx(&mut machine) != 0 && K32GetProcessMemoryInfo(GetCurrentProcess(), &mut process, process.size) != 0
    };
    if known { Memory::new(machine.physical, process.reserved as u64, process.resident as u64) } else { Memory::default() }
}

#[cfg(not(windows))]
pub fn read() -> Memory {
    // Lines such as `VmRSS:     1234 kB`.
    let value = |file: &str, name: &str| {
        let text = std::fs::read_to_string(file).ok()?;
        let line = text.lines().find_map(|l| l.strip_prefix(name))?;
        line.split_whitespace().nth(1)?.parse::<u64>().ok().map(|kb| kb * 1024)
    };
    let own = |name| value("/proc/self/status", name);
    match (value("/proc/meminfo", "MemTotal"), own("VmData"), own("VmRSS")) {
        (Some(machine), Some(reserved), Some(resident)) => Memory::new(machine, reserved, resident),
        _ => Memory::default(),
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn figures_are_known_and_fit_together() {
        let m = super::read();
        assert!(m.max > 0 && m.total > 0 && m.free >= 0 && m.free < m.total, "{m:?}");
    }
}
