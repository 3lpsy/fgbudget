use std::collections::HashMap;
use std::sync::{LazyLock, OnceLock};

use axum::body::Bytes;
use axum::http::HeaderMap;
use axum::response::Response;
#[cfg(not(feature = "standalone-trailer"))]
use include_dir::{Dir, DirEntry, include_dir};

use super::encoding::{Encoding, accepted, encode};
use super::file::{Sent, content_tag, file_response, is_compressible};

#[cfg(not(feature = "standalone-trailer"))]
static UI_DIST: Dir<'static> = include_dir!("$CARGO_MANIFEST_DIR/../../dist");

/// Every embedded file's validator, hashed once at its first use.
static TAGS: LazyLock<HashMap<&'static str, String>> = LazyLock::new(|| {
    files()
        .into_iter()
        .map(|(path, bytes)| (path, content_tag(bytes)))
        .collect()
});

/// The compressible files in both codings, once `warm` has made them.
static ENCODED: OnceLock<HashMap<&'static str, Encoded>> = OnceLock::new();

/// One file's compressed forms. `None`: the coding saved nothing.
#[derive(Default)]
pub(super) struct Encoded {
    pub brotli: Option<Bytes>,
    pub gzip: Option<Bytes>,
}

impl Encoded {
    pub(super) fn of(bytes: &[u8]) -> Self {
        Self {
            brotli: encode(Encoding::Brotli, bytes).map(Bytes::from),
            gzip: encode(Encoding::Gzip, bytes).map(Bytes::from),
        }
    }

    /// The smallest form the request reads: brotli before gzip.
    pub(super) fn choose(&self, request: &HeaderMap) -> Option<(Encoding, Bytes)> {
        let (reads_brotli, reads_gzip) = accepted(request);
        let brotli = self.brotli.as_ref().filter(|_| reads_brotli);
        let gzip = self.gzip.as_ref().filter(|_| reads_gzip);
        brotli
            .map(|bytes| (Encoding::Brotli, bytes.clone()))
            .or_else(|| gzip.map(|bytes| (Encoding::Gzip, bytes.clone())))
    }
}

/// Every embedded file by its path, such as `assets/app.css`.
#[cfg(not(feature = "standalone-trailer"))]
pub(super) fn files() -> Vec<(&'static str, &'static [u8])> {
    let mut found = Vec::new();
    let mut folders = vec![&UI_DIST];
    while let Some(folder) = folders.pop() {
        for entry in folder.entries() {
            match entry {
                DirEntry::Dir(inner) => folders.push(inner),
                DirEntry::File(file) => {
                    if let Some(path) = file.path().to_str() {
                        found.push((path, file.contents()));
                    }
                }
            }
        }
    }
    found
}

#[cfg(feature = "standalone-trailer")]
pub(super) fn files() -> Vec<(&'static str, &'static [u8])> {
    super::trailer::files()
        .into_iter()
        .flatten()
        .map(|(name, bytes)| (name.as_str(), bytes.as_ref()))
        .collect()
}

#[cfg(feature = "standalone-trailer")]
fn contents(path: &str) -> Option<&'static [u8]> {
    super::trailer::files()?.get(path).map(AsRef::as_ref)
}

#[cfg(not(feature = "standalone-trailer"))]
fn contents(path: &str) -> Option<&'static [u8]> {
    UI_DIST.get_file(path).map(|f| f.contents())
}

/// Compresses the bundle once for the life of the process, off the request path: the wasm
/// alone takes seconds. Until it is done a file is sent as it is. Call inside the runtime.
pub(crate) fn warm(min_bytes: usize) {
    tokio::task::spawn_blocking(move || {
        let started = std::time::Instant::now();
        LazyLock::force(&TAGS);
        let encoded = ENCODED.get_or_init(|| {
            files()
                .into_iter()
                .filter(|(path, bytes)| is_compressible(path) && bytes.len() >= min_bytes)
                .map(|(path, bytes)| (path, Encoded::of(bytes)))
                .collect()
        });
        let sizes = Sizes::of(&files(), encoded);
        let elapsed_ms = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);
        tracing::info!(
            files = sizes.files,
            raw_bytes = sizes.raw,
            gzip_bytes = sizes.gzip,
            brotli_bytes = sizes.brotli,
            elapsed_ms,
            "the embedded web UI is compressed"
        );
    });
}

/// Whether the bundle holds a file at this path.
pub(super) fn is_embedded(path: &str) -> bool {
    contents(path).is_some()
}

/// One embedded file, compressed when it has been and the request reads the coding. The
/// bytes are the binary's own: nothing is copied per request.
pub(super) fn respond(path: &str, request: &HeaderMap) -> Option<Response> {
    let file = contents(path)?;
    let tag = TAGS.get(path).map_or("", String::as_str);
    let encoded = ENCODED.get().and_then(|encoded| encoded.get(path));
    let (encoding, body) = match encoded.and_then(|encoded| encoded.choose(request)) {
        Some((encoding, body)) => (Some(encoding), body),
        None => (None, Bytes::from_static(file)),
    };
    let sent = Sent {
        path,
        body,
        tag,
        encoding,
        is_weak: false,
    };
    Some(file_response(request, sent))
}

/// What the bundle weighs on the wire: as it is, and with each file in its smaller form.
#[derive(Debug, Default, PartialEq, Eq)]
pub(super) struct Sizes {
    pub files: usize,
    pub raw: usize,
    pub gzip: usize,
    pub brotli: usize,
}

impl Sizes {
    pub(super) fn of(files: &[(&str, &[u8])], encoded: &HashMap<&str, Encoded>) -> Self {
        let mut sizes = Self::default();
        for (path, bytes) in files {
            let forms = encoded.get(*path);
            let size_of = |form: Option<&Bytes>| form.map_or(bytes.len(), Bytes::len);
            sizes.files += 1;
            sizes.raw += bytes.len();
            sizes.gzip += size_of(forms.and_then(|forms| forms.gzip.as_ref()));
            sizes.brotli += size_of(forms.and_then(|forms| forms.brotli.as_ref()));
        }
        sizes
    }
}
