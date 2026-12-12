//! A reference PDF is read by a confined child of the server, through anonymous pipes.

mod child;
mod error;
mod limits;
mod process;
#[cfg(all(
    target_os = "linux",
    any(
        target_arch = "x86_64",
        target_arch = "aarch64",
        target_arch = "riscv64"
    )
))]
mod sandbox;

pub use child::run_child;
pub use process::{PdfPermit, extract, reserve};

pub use error::Error;
pub use limits::{CHILD_ARG, MAX_BYTES, MAX_CHARS, MAX_PAGES, MAX_STREAM, SUPPORTED};
