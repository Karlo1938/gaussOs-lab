mod serial;
#[cfg(target_arch = "x86_64")]
mod x86_64;
pub use serial::Serial;
#[cfg(target_arch = "x86_64")]
pub use x86_64::{disable_interrupts, halt, log};
