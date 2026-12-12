//! Windows scheduling for the game process (Ultra-Engine stage 3):
//! - priority: a game the player looks at runs "above normal", so background programs
//!   (browser, updaters, virus scan) can't steal its time slices and cause stutters. Not
//!   "high": with C2ME's many worker threads that could starve mouse input, audio or Windows
//!   itself. A game waiting hidden (Schnellstart) runs "below normal" so it never slows the PC.
//! - P-cores: on hybrid Intel CPUs (12th gen and newer with E-cores) Windows may put the
//!   render thread on a slow efficiency core. We tell Windows to prefer the fast cores
//!   (SetProcessDefaultCpuSets = a preference, not a hard lock, so Windows can still move
//!   threads if the fast cores are busy). CPUs with one kind of core are left alone.

/// Which cores to prefer, from the raw buffer of GetSystemCpuSetInformation.
/// Returns None when all cores are the same kind (nothing to prefer).
pub fn performance_cpu_sets(buf: &[u8]) -> Option<Vec<u32>> {
    // SYSTEM_CPU_SET_INFORMATION: Size u32 @0, Type u32 @4, Id u32 @8, EfficiencyClass u8 @18.
    let mut sets = Vec::new();
    let mut off = 0usize;
    while off + 24 <= buf.len() {
        let size = u32::from_le_bytes(buf[off..off + 4].try_into().ok()?) as usize;
        if size < 24 || off + size > buf.len() {
            break;
        }
        let kind = u32::from_le_bytes(buf[off + 4..off + 8].try_into().ok()?);
        if kind == 0 {
            let id = u32::from_le_bytes(buf[off + 8..off + 12].try_into().ok()?);
            sets.push((id, buf[off + 18]));
        }
        off += size;
    }
    let max = sets.iter().map(|s| s.1).max()?;
    let min = sets.iter().map(|s| s.1).min()?;
    if max == min {
        return None;
    }
    Some(sets.into_iter().filter(|s| s.1 == max).map(|s| s.0).collect())
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode {
    /// Waiting hidden for Schnellstart: stay out of the way.
    Background,
    /// The player is playing.
    Playing,
}

/// Applies priority and core preference to a running process. Returns a short summary for
/// the log, e.g. "Priorität erhöht, 6 P-Kerne bevorzugt". Errors are only logged: the game
/// runs fine without this.
#[cfg(windows)]
pub fn apply(pid: u32, mode: Mode) -> String {
    use std::ffi::c_void;
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn OpenProcess(access: u32, inherit: i32, pid: u32) -> *mut c_void;
        fn CloseHandle(h: *mut c_void) -> i32;
        fn SetPriorityClass(h: *mut c_void, class: u32) -> i32;
        fn GetSystemCpuSetInformation(info: *mut u8, len: u32, returned: *mut u32, process: *mut c_void, flags: u32) -> i32;
        fn SetProcessDefaultCpuSets(h: *mut c_void, ids: *const u32, count: u32) -> i32;
    }
    const PROCESS_SET_INFORMATION: u32 = 0x0200;
    const PROCESS_SET_LIMITED_INFORMATION: u32 = 0x2000;
    const PROCESS_QUERY_LIMITED_INFORMATION: u32 = 0x1000;
    const ABOVE_NORMAL: u32 = 0x8000;
    const BELOW_NORMAL: u32 = 0x4000;
    if pid == 0 {
        return String::new();
    }
    let mut out = Vec::new();
    // SAFETY: plain Win32 calls; the handle is checked for null and closed at the end, and
    // the buffers passed to Windows are sized by the length we give with them.
    unsafe {
        let h = OpenProcess(PROCESS_SET_INFORMATION | PROCESS_SET_LIMITED_INFORMATION | PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if h.is_null() {
            return "Priorität nicht änderbar".into();
        }
        let class = if mode == Mode::Playing { ABOVE_NORMAL } else { BELOW_NORMAL };
        out.push(match (SetPriorityClass(h, class) != 0, mode) {
            (true, Mode::Playing) => "Priorität erhöht",
            (true, Mode::Background) => "Priorität niedrig (wartet versteckt)",
            (false, _) => "Priorität nicht änderbar",
        }.to_string());

        let mut len = 0u32;
        GetSystemCpuSetInformation(std::ptr::null_mut(), 0, &mut len, std::ptr::null_mut(), 0);
        if len > 0 {
            let mut buf = vec![0u8; len as usize];
            if GetSystemCpuSetInformation(buf.as_mut_ptr(), len, &mut len, std::ptr::null_mut(), 0) != 0 {
                match performance_cpu_sets(&buf[..len as usize]) {
                    Some(ids) => {
                        // Hidden game: no preference (count 0 = any core), it should use the
                        // E-cores and leave the fast ones to whatever the player is doing.
                        let ok = if mode == Mode::Playing {
                            SetProcessDefaultCpuSets(h, ids.as_ptr(), ids.len() as u32)
                        } else {
                            SetProcessDefaultCpuSets(h, std::ptr::null(), 0)
                        } != 0;
                        if ok && mode == Mode::Playing {
                            out.push(format!("{} P-Kerne bevorzugt", ids.len()));
                        }
                    }
                    None => out.push("alle Kerne gleich schnell".into()),
                }
            }
        }
        CloseHandle(h);
    }
    out.join(", ")
}

#[cfg(not(windows))]
pub fn apply(_pid: u32, _mode: Mode) -> String {
    String::new()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(id: u32, class: u8) -> Vec<u8> {
        let mut e = vec![0u8; 32];
        e[0..4].copy_from_slice(&32u32.to_le_bytes());
        e[8..12].copy_from_slice(&id.to_le_bytes());
        e[18] = class;
        e
    }

    #[test]
    fn hybrid_cpu_prefers_the_fast_cores() {
        let buf: Vec<u8> = [entry(256, 1), entry(257, 1), entry(258, 0), entry(259, 0)].concat();
        assert_eq!(performance_cpu_sets(&buf), Some(vec![256, 257]));
    }

    #[test]
    fn same_cores_means_no_preference() {
        let buf: Vec<u8> = [entry(256, 0), entry(257, 0)].concat();
        assert_eq!(performance_cpu_sets(&buf), None);
        assert_eq!(performance_cpu_sets(&[]), None);
        assert_eq!(performance_cpu_sets(&[1, 2, 3]), None);
    }
}
