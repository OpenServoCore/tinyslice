//! Shared start code for the probe programs. Nothing here runs: the probes
//! are only linked and disassembled.

#![no_std]

core::arch::global_asm!(
    ".section .text.start, \"ax\"",
    ".globl _start",
    "_start:",
    "j _start",
);

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {
        core::hint::spin_loop();
    }
}

/// A function address held only so the linker keeps the function.
pub struct Keep(pub *const ());

// SAFETY: the address is never dereferenced.
unsafe impl Sync for Keep {}

/// Keeps the listed functions in the program without calling them.
#[macro_export]
macro_rules! keep {
    ($($f:ident),* $(,)?) => {
        #[link_section = ".probes"]
        #[used]
        static PROBES: [$crate::Keep; [$(stringify!($f)),*].len()] = [$($crate::Keep($f as *const ())),*];
    };
}
