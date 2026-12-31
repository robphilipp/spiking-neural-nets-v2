//! Fetching memory before it is needed, and returning it when it no longer is.

/// Has the processor fetch `item` from memory while it goes on: for data that is needed soon, in no order the processor
/// could foresee.
#[inline(always)]
pub fn fetch_ahead<T: ?Sized>(item: &T) {
    let start = std::ptr::from_ref(item).cast::<i8>();
    fetch_line(start);
    // (What is larger than its alignment may begin in the middle of a line and end in another.)
    let size = size_of_val(item);
    if size > align_of_val(item) {
        fetch_line(start.wrapping_add(size - 1));
        let mut line = LINE;
        while line < size - 1 {
            fetch_line(start.wrapping_add(line));
            line += LINE;
        }
    }
}

/// Memory is fetched in pieces of this many bytes (at least).
const LINE: usize = 64;

#[inline(always)]
#[allow(unsafe_code)]
fn fetch_line(start: *const i8) {
    // SAFETY: fetching ahead reads nothing, and any address is allowed.
    #[cfg(target_arch = "x86_64")]
    unsafe {
        use std::arch::x86_64::{_MM_HINT_T0, _mm_prefetch};
        _mm_prefetch::<_MM_HINT_T0>(start);
    }
    // SAFETY: as above.
    #[cfg(target_arch = "aarch64")]
    unsafe {
        std::arch::asm!("prfm pldl1keep, [{}]", in(reg) start, options(nomem, nostack, preserves_flags));
    }
    #[cfg(not(any(target_arch = "x86_64", target_arch = "aarch64")))]
    let _ = start;
}

/// Returns memory to the system that was freed. An allocator keeps it for what comes next: after something large was put
/// together from many small pieces, that can be a third of all it has. For then, as it takes some milliseconds.
///
/// On Linux (with glibc) and macOS. Elsewhere it does nothing.
#[allow(unsafe_code)]
pub fn return_unused_memory() {
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    {
        unsafe extern "C" {
            fn malloc_trim(pad: usize) -> std::ffi::c_int;
        }
        // SAFETY: it can be called at any time, by any thread, and changes nothing that is in use.
        unsafe { malloc_trim(0) };
    }
    #[cfg(target_os = "macos")]
    {
        unsafe extern "C" {
            fn malloc_zone_pressure_relief(zone: *mut std::ffi::c_void, goal: usize) -> usize;
        }
        // SAFETY: as above. No zone means all, and a goal of 0 as much as possible.
        unsafe { malloc_zone_pressure_relief(std::ptr::null_mut(), 0) };
    }
}
