use crate::{CHILD_ARG, Error, MAX_BYTES, MAX_CHARS, SUPPORTED};
use std::{path::Path, process::Stdio, time::Duration};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    process::Command,
    sync::{Semaphore, SemaphorePermit},
    time::timeout,
};

static SLOT: Semaphore = Semaphore::const_new(1);
pub type PdfPermit = SemaphorePermit<'static>;

pub fn reserve() -> Result<PdfPermit, Error> {
    if !SUPPORTED {
        return Err(Error::Unavailable);
    }
    SLOT.try_acquire().map_err(|_| Error::Busy)
}

/// The permit covers the entire input and child lifetime, including cancellation of the caller.
pub async fn extract(
    permit: PdfPermit,
    exe: &Path,
    input: Vec<u8>,
    chars: usize,
) -> Result<String, Error> {
    if input.len() > MAX_BYTES || !input.starts_with(b"%PDF-") {
        return Err(Error::Invalid);
    }
    if !(1..=MAX_CHARS).contains(&chars) {
        return Err(Error::Unavailable);
    }
    let mut child = Command::new(exe)
        .args([CHILD_ARG, &chars.to_string()])
        .env_clear()
        .current_dir("/")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true)
        .spawn()
        .map_err(|_| Error::Unavailable)?;
    let mut stdin = child.stdin.take().ok_or(Error::Unavailable)?;
    let stdout = child.stdout.take().ok_or(Error::Unavailable)?;
    // A disconnected request cannot free the slot while its child is still running.
    tokio::spawn(async move {
        let _permit = permit;
        let cap = chars * 4;
        let exchange = async {
            let write = async move {
                // A refusing child may close stdin before the parent finishes writing.
                let _ = stdin.write_all(&input).await;
                drop(stdin);
            };
            let read = async move {
                let mut out = Vec::new();
                stdout
                    .take(cap as u64 + 1)
                    .read_to_end(&mut out)
                    .await
                    .map_err(|_| Error::Invalid)?;
                if out.len() > cap {
                    return Err(Error::TooLarge);
                }
                Ok(out)
            };
            let ((), out) = tokio::join!(write, read);
            let out = out?;
            let status = child.wait().await.map_err(|_| Error::Unavailable)?;
            match status.code() {
                Some(0) => String::from_utf8(out).map_err(|_| Error::Invalid),
                Some(3) => Err(Error::NoText),
                Some(4) => Err(Error::TooLarge),
                Some(5) => Err(Error::Unavailable),
                _ => Err(Error::Invalid),
            }
        };
        let result = timeout(Duration::from_secs(5), exchange)
            .await
            .unwrap_or(Err(Error::Invalid));
        if child.id().is_some() {
            let _ = child.kill().await;
        }
        result
    })
    .await
    .map_err(|_| Error::Unavailable)?
}
