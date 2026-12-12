use crate::{Error, MAX_BYTES, MAX_CHARS, MAX_PAGES, MAX_STREAM};
use lopdf::{Document, LoadOptions};
use std::process::ExitCode;

fn text(input: &[u8], max_chars: usize) -> Result<String, Error> {
    if !input.starts_with(b"%PDF-") || input.len() > MAX_BYTES {
        return Err(Error::Invalid);
    }
    let options = LoadOptions {
        strict: true,
        max_decompressed_size: Some(MAX_STREAM),
        ..Default::default()
    };
    let doc = Document::load_mem_with_options(input, options).map_err(|_| Error::Invalid)?;
    if doc.is_encrypted() || doc.encryption_state.is_some() || doc.trailer.has(b"Encrypt") {
        return Err(Error::Invalid);
    }
    let pages = doc.page_iter().take(MAX_PAGES + 1).count();
    if pages > MAX_PAGES {
        return Err(Error::TooLarge);
    }
    let mut output = String::new();
    let mut total = 0usize;
    for page in 1..=pages {
        let content = doc
            .extract_text_with_limit(&[page as u32], MAX_STREAM)
            .map_err(|_| Error::Invalid)?;
        let content = content.trim();
        if content.is_empty() {
            continue;
        }
        let separator = usize::from(!output.is_empty());
        total = total
            .saturating_add(content.chars().count())
            .saturating_add(separator);
        if total > max_chars {
            return Err(Error::TooLarge);
        }
        if separator > 0 {
            output.push('\n');
        }
        output.push_str(content);
    }
    if output.chars().all(|c| c.is_whitespace() || c.is_control()) {
        Err(Error::NoText)
    } else {
        Ok(output)
    }
}

/// Called by main before Tokio or the logger starts. Only small numeric exit codes cross the pipe.
pub fn run_child(max_chars: Option<usize>) -> ExitCode {
    let Some(max_chars) = max_chars.filter(|n| (1..=MAX_CHARS).contains(n)) else {
        return ExitCode::from(5);
    };
    #[cfg(all(
        target_os = "linux",
        any(
            target_arch = "x86_64",
            target_arch = "aarch64",
            target_arch = "riscv64"
        )
    ))]
    let ready = crate::sandbox::install().is_ok();
    #[cfg(not(all(
        target_os = "linux",
        any(
            target_arch = "x86_64",
            target_arch = "aarch64",
            target_arch = "riscv64"
        )
    )))]
    let ready = false;
    if !ready {
        return ExitCode::from(5);
    }
    let result = match read_input().and_then(|bytes| text(&bytes, max_chars)) {
        Ok(text) if write_output(&text) => 0,
        Err(Error::NoText) => 3,
        Err(Error::TooLarge) => 4,
        _ => 2,
    };
    #[cfg(target_os = "linux")]
    exit(result);
    #[cfg(not(target_os = "linux"))]
    ExitCode::from(result as u8)
}

#[cfg(target_os = "linux")]
fn write_output(text: &str) -> bool {
    let mut bytes = text.as_bytes();
    while !bytes.is_empty() {
        match rustix::io::write(rustix::stdio::stdout(), bytes) {
            Ok(0) | Err(_) => return false,
            Ok(n) => bytes = &bytes[n..],
        }
    }
    true
}
#[cfg(not(target_os = "linux"))]
fn write_output(_: &str) -> bool {
    false
}

#[cfg(target_os = "linux")]
fn read_input() -> Result<Vec<u8>, Error> {
    let mut input = Vec::new();
    let mut chunk = [0u8; 8192];
    loop {
        let n =
            rustix::io::read(rustix::stdio::stdin(), &mut chunk[..]).map_err(|_| Error::Invalid)?;
        if n == 0 {
            return Ok(input);
        }
        if input.len() + n > MAX_BYTES {
            return Err(Error::TooLarge);
        }
        input.extend_from_slice(&chunk[..n]);
    }
}
#[cfg(not(target_os = "linux"))]
fn read_input() -> Result<Vec<u8>, Error> {
    Err(Error::Unavailable)
}

#[cfg(target_os = "linux")]
#[allow(unsafe_code)]
pub(crate) fn exit(code: i32) -> ! {
    // SAFETY: _exit accepts any status and never returns. All IPC was written before this call.
    unsafe { libc::_exit(code) }
}
