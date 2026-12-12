use std::io::{Read, Seek, SeekFrom};
#[cfg(feature = "standalone-trailer")]
use std::{collections::BTreeMap, sync::OnceLock};

#[cfg(feature = "standalone-trailer")]
use anyhow::Context;
use anyhow::{Result, ensure};
use axum::body::Bytes;
use sha2::{Digest, Sha256};

#[cfg(feature = "standalone-trailer")]
static FILES: OnceLock<BTreeMap<String, Bytes>> = OnceLock::new();

#[cfg(feature = "standalone-trailer")]
pub(crate) fn load() -> Result<()> {
    #[cfg(target_os = "linux")]
    let path = std::path::PathBuf::from("/proc/self/exe");
    #[cfg(not(target_os = "linux"))]
    let path = std::env::current_exe()?;
    let bytes = read(&mut std::fs::File::open(path)?).context("read the standalone web bundle")?;
    let files = super::archive::decode(bytes, env!("CARGO_PKG_VERSION"))?;
    FILES
        .set(files)
        .map_err(|_| anyhow::anyhow!("duplicate server initialization"))
}

#[cfg(feature = "standalone-trailer")]
pub(super) fn files() -> Option<&'static BTreeMap<String, Bytes>> {
    FILES.get()
}

pub(super) fn read(input: &mut (impl Read + Seek)) -> Result<Bytes> {
    const FOOTER: usize = 48;
    let end = input.seek(SeekFrom::End(-(FOOTER as i64)))?;
    let mut footer = [0; FOOTER];
    input.read_exact(&mut footer)?;
    ensure!(&footer[..8] == b"FCWEBUI1", "unknown standalone web footer");
    let size = u64::from_le_bytes(footer[8..16].try_into()?);
    ensure!(
        size != 0 && size <= super::archive::MAX_ARCHIVE as u64 && size < end,
        "invalid standalone web bundle size"
    );
    input.seek(SeekFrom::Start(end - size))?;
    let mut bytes = vec![0; usize::try_from(size)?];
    input.read_exact(&mut bytes)?;
    ensure!(
        Sha256::digest(&bytes)[..] == footer[16..],
        "standalone web bundle checksum mismatch"
    );
    Ok(Bytes::from(bytes))
}
