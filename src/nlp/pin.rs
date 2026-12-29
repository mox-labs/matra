//! The parsing model matra pins: the one source of its name, size,
//! digest and terms, for every build of the parser. Compiled without the
//! `udpipe` feature, because a build that brings its own copy of UDPipe
//! must check the same digest, with [`Check`](crate::digest::Check).

use crate::domain::Identity;

/// Expected SHA-256 of the English UD-EWT 2.5 (release 191206) UDPipe model.
/// Refresh with `scripts/fetch-model-hash.sh` when updating the model version.
const ENGLISH_MODEL_SHA256: &str =
    "784bd0fa85e3d831fd02a55290d0acfd05c953159dc38cc33d52e1b28add9957";

/// The pinned model's name: the release's own, which the upstream
/// distribution uses, and what `provenance.parser.model` reports.
pub(super) const ENGLISH_MODEL_NAME: &str = "english-ewt-ud-2.5-191206";

/// The name every UDPipe-backed parse reports in its identity.
pub(super) const PARSER_NAME: &str = "udpipe";

/// UDPipe with the pinned model, as a document's provenance names it.
pub(super) fn identity() -> Identity {
    Identity::new(
        PARSER_NAME,
        Some(ENGLISH_MODEL_NAME.to_string()),
        Some(ENGLISH_MODEL_SHA256.to_string()),
        Some(ENGLISH_MODEL_LICENSE.to_string()),
    )
}

/// Filename the pinned model is cached under inside the model directory.
/// It is the release's own name, the one the upstream distribution uses,
/// so a hand-placed download lands under it without renaming.
pub(super) const ENGLISH_MODEL_FILENAME: &str = "english-ewt-ud-2.5-191206.udpipe";

/// Expected size in bytes, checked before hashing as a fast-fail guard.
const ENGLISH_MODEL_SIZE: u64 = 16_309_608;

/// Direct download URL for the pinned model.
/// LINDAT migrated the bitstream endpoint from
/// `/repository/xmlui/bitstream/...` (now a 200 HTML preview) to
/// `/repository/server/api/core/bitstreams/...` (the actual binary), so
/// the URL is pinned here in its working form rather than derived from a
/// model name.
pub(super) const ENGLISH_MODEL_URL: &str = "https://lindat.mff.cuni.cz/repository/server/api/core/bitstreams/handle/11234/1-3131/english-ewt-ud-2.5-191206.udpipe?sequence=17&isAllowed=y";

/// The pinned model's license, as its LINDAT record
/// (<https://hdl.handle.net/11234/1-3131>) states it: Creative Commons
/// Attribution-NonCommercial-ShareAlike 4.0 International. matra's code
/// is MIT; this file is a separate work with its own terms, and the
/// download notice carries them so the command line can say so. Beside
/// the URL because a new model means checking both.
const ENGLISH_MODEL_LICENSE: &str = "CC BY-NC-SA 4.0 (non-commercial)";

/// Where the full text of [`ENGLISH_MODEL_LICENSE`] is published.
const ENGLISH_MODEL_LICENSE_URL: &str = "https://creativecommons.org/licenses/by-nc-sa/4.0/";

/// The pinned English model as one record, so the provisioning path
/// takes the pin whole rather than six loose arguments.
pub(super) const ENGLISH_MODEL: Pin<'static> = Pin {
    filename: ENGLISH_MODEL_FILENAME,
    size: ENGLISH_MODEL_SIZE,
    sha256: ENGLISH_MODEL_SHA256,
    url: ENGLISH_MODEL_URL,
    license: ENGLISH_MODEL_LICENSE,
    license_url: ENGLISH_MODEL_LICENSE_URL,
};

/// A pinned artifact: what it is called on disk, what it must measure,
/// where it comes from, and the terms it is published under. A test pins
/// a fixture of its own through the same shape.
#[derive(Debug, Clone, Copy)]
pub(super) struct Pin<'a> {
    pub(super) filename: &'a str,
    pub(super) size: u64,
    pub(super) sha256: &'a str,
    pub(super) url: &'a str,
    pub(super) license: &'a str,
    pub(super) license_url: &'a str,
}
