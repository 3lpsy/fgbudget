use std::io::Write;

use axum::http::HeaderMap;
use axum::http::header::ACCEPT_ENCODING;

/// Brotli quality 9 of 11: within a few percent of the best, at a fraction of its time and
/// memory, which a small container has little of at start.
const BROTLI_QUALITY: u32 = 9;
const BROTLI_WINDOW: u32 = 22;

/// A content coding the bundle is kept in besides its own bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Encoding {
    Brotli,
    Gzip,
}

impl Encoding {
    /// The `Content-Encoding` value.
    pub(super) fn token(self) -> &'static str {
        match self {
            Self::Brotli => "br",
            Self::Gzip => "gzip",
        }
    }

    /// What tells this coding's validator from the plain file's.
    pub(super) fn suffix(self) -> &'static str {
        match self {
            Self::Brotli => "-br",
            Self::Gzip => "-gz",
        }
    }
}

/// Which codings a request accepts by name: brotli, gzip. A `q=0` refuses one; `*` names
/// none, so a client that does not say what it reads gets the plain file.
pub(super) fn accepted(headers: &HeaderMap) -> (bool, bool) {
    let (mut brotli, mut gzip) = (false, false);
    let values = headers.get_all(ACCEPT_ENCODING);
    for part in values
        .iter()
        .filter_map(|value| value.to_str().ok())
        .flat_map(|value| value.split(','))
    {
        let mut pieces = part.split(';');
        let name = pieces.next().unwrap_or_default().trim();
        let is_refused = pieces.any(|piece| {
            let weight = piece.trim().strip_prefix("q=").map(str::parse::<f32>);
            matches!(weight, Some(Ok(weight)) if weight <= 0.0)
        });
        if name.eq_ignore_ascii_case("br") {
            brotli = !is_refused;
        } else if name.eq_ignore_ascii_case("gzip") {
            gzip = !is_refused;
        }
    }
    (brotli, gzip)
}

/// The bytes in one coding, or `None` when coding them saves nothing.
pub(super) fn encode(encoding: Encoding, bytes: &[u8]) -> Option<Vec<u8>> {
    let encoded = match encoding {
        Encoding::Brotli => {
            let sink = Vec::with_capacity(bytes.len() / 3);
            let mut writer = brotli::CompressorWriter::new(sink, 0, BROTLI_QUALITY, BROTLI_WINDOW);
            writer.write_all(bytes).ok()?;
            // Taking the sink back finishes the stream.
            writer.into_inner()
        }
        Encoding::Gzip => {
            let sink = Vec::with_capacity(bytes.len() / 3);
            let mut writer = flate2::write::GzEncoder::new(sink, flate2::Compression::best());
            writer.write_all(bytes).ok()?;
            writer.finish().ok()?
        }
    };
    (encoded.len() < bytes.len()).then_some(encoded)
}
