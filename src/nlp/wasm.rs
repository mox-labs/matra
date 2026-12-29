//! UDPipe compiled to a WebAssembly module of its own: the parser of the
//! TypeScript package. The module is reached through the JavaScript object
//! that holds it, `Udpipe` in `typescript/src/udpipe.ts`, which reports every
//! failure of the C++, an exception or a trap, by throwing its message.
//!
//! What is matra's stays here: which bytes are the pinned model, and how
//! UDPipe's words become tokens.

use wasm_bindgen::prelude::*;

use super::NlpProvider;
use super::pin::{self, ENGLISH_MODEL, ENGLISH_MODEL_NAME};
use super::words::{Word, sentences_of};
use crate::digest::Check;
use crate::domain::{Error, Identity, Result, Token};

/// How much of the model is copied into the core at a time to be hashed.
const PIECE_BYTES: u32 = 1024 * 1024;

#[wasm_bindgen]
extern "C" {
    /// `Udpipe` of the TypeScript package, holding a model's bytes.
    pub(crate) type Module;

    /// How many bytes arrived. Past the pinned size it stops counting.
    #[wasm_bindgen(method, getter)]
    fn length(this: &Module) -> u32;

    /// A copy of the bytes from `start` to `end`.
    #[wasm_bindgen(method)]
    fn piece(this: &Module, start: u32, end: u32) -> Vec<u8>;

    /// Load the model from the same bytes `piece` copies.
    #[wasm_bindgen(method, catch)]
    fn load(this: &Module) -> std::result::Result<(), JsValue>;

    /// The words of `text`, UTF-8, as JSON: an array of [`Columns`].
    #[wasm_bindgen(method, catch)]
    fn parse(this: &Module, text: &[u8]) -> std::result::Result<String, JsValue>;
}

/// A word's columns in the order of the C interface's struct: form, lemma,
/// UPOS, XPOS, features, relation, misc, id, head, sentence.
type Columns = (
    String,
    String,
    String,
    String,
    String,
    String,
    String,
    i32,
    i32,
    i32,
);

/// UDPipe, with the pinned model loaded.
pub(crate) struct Udpipe(Module);

impl Udpipe {
    /// Check that `module` holds the pinned model, then have it load those
    /// bytes. The loader never sees any others: some crash it, and some load
    /// and parse as if nothing were wrong.
    pub(crate) fn new(module: JsValue) -> Result<Self> {
        let module: Module = module.unchecked_into();
        let mut check = Check::new(ENGLISH_MODEL.size, ENGLISH_MODEL.sha256);
        let length = module.length();
        if u64::from(length) == ENGLISH_MODEL.size {
            for start in (0..length).step_by(PIECE_BYTES as usize) {
                check.update(&module.piece(start, length.min(start + PIECE_BYTES)));
            }
        }
        if !check.passes() {
            return Err(Error::ModelInvalid(format!(
                "the bytes are not the model {ENGLISH_MODEL_NAME}: expected {} bytes with SHA-256 {}",
                ENGLISH_MODEL.size, ENGLISH_MODEL.sha256
            )));
        }
        module
            .load()
            .map_err(|thrown| Error::ModelInvalid(message(&thrown)))?;
        Ok(Self(module))
    }
}

impl NlpProvider for Udpipe {
    fn parse(&self, text: &str) -> Result<Vec<Vec<Token>>> {
        let failed = |cause| Error::ParseFailed {
            reason: None,
            cause,
        };
        let words = self
            .0
            .parse(text.as_bytes())
            .map_err(|e| failed(message(&e)))?;
        let words: Vec<Columns> =
            serde_json::from_str(&words).map_err(|e| failed(e.to_string()))?;
        sentences_of(text, words.into_iter().map(word))
    }

    fn identity(&self) -> Identity {
        pin::identity()
    }
}

fn word((form, lemma, upos, xpos, feats, deprel, misc, id, head, sentence): Columns) -> Word {
    Word {
        sentence,
        id,
        form,
        lemma,
        upos,
        xpos,
        feats,
        head,
        deprel,
        misc,
    }
}

/// The message the module threw. The prefix is the native adapter's.
fn message(thrown: &JsValue) -> String {
    format!("UDPipe error: {}", thrown.as_string().unwrap_or_default())
}
