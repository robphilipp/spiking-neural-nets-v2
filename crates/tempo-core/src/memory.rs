//! Fetching memory before it is needed.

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
