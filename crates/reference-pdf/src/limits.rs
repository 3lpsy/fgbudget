pub const CHILD_ARG: &str = "__reference_pdf_text";
pub const MAX_BYTES: usize = 4 * 1024 * 1024;
pub const MAX_PAGES: usize = 32;
pub const MAX_STREAM: usize = 1024 * 1024;
pub const MAX_CHARS: usize = 1_000_000;
pub const SUPPORTED: bool = cfg!(all(
    target_os = "linux",
    any(
        target_arch = "x86_64",
        target_arch = "aarch64",
        target_arch = "riscv64"
    )
));
