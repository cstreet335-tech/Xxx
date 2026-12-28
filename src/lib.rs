#![cfg(any(target_os = "android", target_os = "linux"))]

use std::{io, mem};

/// Restricts the calling thread to the given zero-based CPU indices.
///
/// Call this from each thread whose affinity should be changed. The kernel
/// rejects CPUs that are offline or unavailable to the calling process.
pub fn set_current_thread_affinity(cpus: &[usize]) -> io::Result<()> {
    set_thread_affinity(unsafe { libc::gettid() }, cpus)
}

/// Restricts a thread identified by its Linux/Android TID to the given CPUs.
pub fn set_thread_affinity(tid: libc::pid_t, cpus: &[usize]) -> io::Result<()> {
    if tid <= 0 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "thread ID must be positive",
        ));
    }
    if cpus.is_empty() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "CPU affinity set must not be empty",
        ));
    }

    let mut mask: libc::cpu_set_t = unsafe { mem::zeroed() };
    for &cpu in cpus {
        if cpu >= libc::CPU_SETSIZE as usize {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                format!("CPU index {cpu} exceeds CPU_SETSIZE"),
            ));
        }
        unsafe { libc::CPU_SET(cpu, &mut mask) };
    }

    let result = unsafe {
        libc::sched_setaffinity(
            tid,
            mem::size_of::<libc::cpu_set_t>(),
            &mask as *const libc::cpu_set_t,
        )
    };
    if result == -1 {
        Err(io::Error::last_os_error())
    } else {
        Ok(())
    }
}

/// Sets the calling thread's nice value, from -20 (most favorable) to
/// 19 (lowest priority).
///
/// Raising priority with a negative nice value may require elevated
/// privileges. This changes scheduler priority only; it does not alter
/// firmware, thermal, or hardware limits.
pub fn set_current_thread_nice(nice: i32) -> io::Result<()> {
    set_thread_nice(unsafe { libc::gettid() }, nice)
}

/// Sets the nice value for a thread identified by its Linux/Android TID.
pub fn set_thread_nice(tid: libc::pid_t, nice: i32) -> io::Result<()> {
    if tid <= 0 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "thread ID must be positive",
        ));
    }
    if !(-20..=19).contains(&nice) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "nice value must be between -20 and 19",
        ));
    }

    let result = unsafe { libc::setpriority(libc::PRIO_PROCESS, tid as libc::id_t, nice) };
    if result == -1 {
        Err(io::Error::last_os_error())
    } else {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_empty_cpu_set() {
        assert_eq!(
            set_current_thread_affinity(&[]).unwrap_err().kind(),
            io::ErrorKind::InvalidInput
        );
    }

    #[test]
    fn rejects_cpu_index_outside_mask() {
        assert_eq!(
            set_current_thread_affinity(&[libc::CPU_SETSIZE as usize])
                .unwrap_err()
                .kind(),
            io::ErrorKind::InvalidInput
        );
    }

    #[test]
    fn rejects_nice_outside_supported_range() {
        for nice in [-21, 20] {
            assert_eq!(
                set_current_thread_nice(nice).unwrap_err().kind(),
                io::ErrorKind::InvalidInput
            );
        }
    }

    #[test]
    fn rejects_nonpositive_thread_ids() {
        assert_eq!(
            set_thread_affinity(0, &[0]).unwrap_err().kind(),
            io::ErrorKind::InvalidInput
        );
        assert_eq!(
            set_thread_nice(-1, 0).unwrap_err().kind(),
            io::ErrorKind::InvalidInput
        );
    }
}
