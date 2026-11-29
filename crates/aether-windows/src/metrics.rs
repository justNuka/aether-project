//! Read-only aggregate Windows resource counters.

use windows_sys::Win32::{
    Foundation::FILETIME,
    System::{
        SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX},
        Threading::GetSystemTimes,
    },
};

#[derive(Debug, Clone, Copy)]
struct CpuTimes {
    idle: u64,
    kernel: u64,
    user: u64,
}

fn ticks(value: FILETIME) -> u64 {
    (u64::from(value.dwHighDateTime) << 32) | u64::from(value.dwLowDateTime)
}

fn cpu_times() -> Option<CpuTimes> {
    // SAFETY: all three pointers refer to writable initialized FILETIME values.
    unsafe {
        let mut idle = std::mem::zeroed();
        let mut kernel = std::mem::zeroed();
        let mut user = std::mem::zeroed();
        if GetSystemTimes(&mut idle, &mut kernel, &mut user) == 0 {
            return None;
        }
        Some(CpuTimes {
            idle: ticks(idle),
            kernel: ticks(kernel),
            user: ticks(user),
        })
    }
}

fn utilization(previous: CpuTimes, current: CpuTimes) -> Option<f64> {
    // GetSystemTimes includes idle time in kernel time.
    let idle = current.idle.checked_sub(previous.idle)?;
    let kernel = current.kernel.checked_sub(previous.kernel)?;
    let user = current.user.checked_sub(previous.user)?;
    let total = kernel.checked_add(user)?;
    if total == 0 || idle > total {
        return None;
    }
    Some((total - idle) as f64 * 100.0 / total as f64)
}

#[derive(Debug, Clone, Copy, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MemorySample {
    pub total: u64,
    pub available: u64,
}

fn memory() -> Option<MemorySample> {
    // SAFETY: initialized writable structure with the required size field.
    unsafe {
        let mut status: MEMORYSTATUSEX = std::mem::zeroed();
        status.dwLength = std::mem::size_of::<MEMORYSTATUSEX>() as u32;
        if GlobalMemoryStatusEx(&mut status) == 0 || status.ullTotalPhys == 0 {
            return None;
        }
        Some(MemorySample {
            total: status.ullTotalPhys,
            available: status.ullAvailPhys.min(status.ullTotalPhys),
        })
    }
}

#[derive(Debug, Clone, Copy, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SystemSample {
    pub cpu: Option<f64>,
    pub memory: Option<MemorySample>,
}

#[derive(Default)]
pub struct SystemSampler {
    previous: Option<CpuTimes>,
}

impl SystemSampler {
    pub fn sample(&mut self) -> SystemSample {
        let current = cpu_times();
        let cpu = self
            .previous
            .zip(current)
            .and_then(|(previous, current)| utilization(previous, current));
        self.previous = current;
        SystemSample {
            cpu,
            memory: memory(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn subtracts_idle_from_kernel_and_user_delta() {
        let old = CpuTimes {
            idle: 100,
            kernel: 200,
            user: 50,
        };
        let new = CpuTimes {
            idle: 160,
            kernel: 280,
            user: 70,
        };
        assert_eq!(utilization(old, new), Some(40.0));
        assert_eq!(utilization(new, old), None);
        assert_eq!(utilization(old, old), None);
    }
}
