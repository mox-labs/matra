//! The WebAssembly binding: what the TypeScript package in `typescript/`
//! calls, compiled for `wasm32-unknown-unknown` by `scripts/build-wasm.sh`.
//!
//! A driving adapter held to boundary rule 7 as the Python binding is, less
//! what TypeScript has no use for: it reaches the public surface and
//! [`crate::domain`]. `.semgrep/rule7-wasm.yml` checks the imports.
//!
//! Every value crosses as JSON text, written by the serializer that writes
//! the command line's `--json`, so a document is the same JSON here and a
//! map is a plain object. A failure is thrown as the text of its JSON.
//! Anything else thrown is a trap, and the wrapper calls [`discard`].

#![allow(unreachable_pub)] // wasm-bindgen exports only a `pub fn`.

use std::cell::Cell;

use serde::Serialize;
use wasm_bindgen::prelude::*;

use crate::domain::{self, Document, Error, Format, limits};
use crate::{Input, KeyphraseMethod, SummaryMethod};

/// The most JSON a document from outside may be, in bytes: 64 MiB, eight
/// times the most text one input may hold.
///
/// It admits any document the outcome functions rank. They stop at 200,000
/// tokens ([`limits::MAX_RAKE_TOKENS`]), and matra's JSON measured 212 to 224
/// bytes a token, about 45 MB there. A longer text's document is refused here
/// for its size, where the outcome would refuse it for its count.
const MAX_DOCUMENT_BYTES: usize = 8 * limits::MAX_INPUT_BYTES;

#[wasm_bindgen]
extern "C" {
    /// A JavaScript string not yet copied into the core, so its length is
    /// known before the core makes room for it.
    #[wasm_bindgen(typescript_type = "string")]
    pub type Text;

    /// In UTF-16 units, never more than its length in UTF-8 bytes.
    #[wasm_bindgen(method, getter)]
    fn length(this: &Text) -> usize;
}

/// [`crate::summarize`], or `summarize_with` when a method is named.
#[wasm_bindgen]
pub fn summarize(document: &Text, n: f64, method: Option<String>) -> Result<String, JsValue> {
    answer(read(document).and_then(|doc| {
        let n = count(n)?;
        match method {
            None => crate::summarize(&doc, n),
            Some(name) => {
                let method = SummaryMethod::named(&name)
                    .ok_or_else(|| method_unknown("summary", &name, &summary_methods()))?;
                crate::summarize_with(&doc, n, method)
            }
        }
    }))
}

/// [`crate::keyphrases`], or `keyphrases_with` when a method is named.
#[wasm_bindgen]
pub fn keyphrases(document: &Text, n: f64, method: Option<String>) -> Result<String, JsValue> {
    answer(read(document).and_then(|doc| {
        let n = count(n)?;
        match method {
            None => crate::keyphrases(&doc, n),
            Some(name) => {
                let method = KeyphraseMethod::named(&name)
                    .ok_or_else(|| method_unknown("keyphrase", &name, &keyphrase_methods()))?;
                crate::keyphrases_with(&doc, n, method)
            }
        }
    }))
}

/// [`crate::Engine`] over UDPipe in a module of its own.
#[wasm_bindgen]
pub struct Engine(crate::Engine);

#[wasm_bindgen]
impl Engine {
    /// `udpipe` holds the parser module and the model's bytes. Whether they
    /// are the pinned model is settled here, before the parser loads them.
    #[wasm_bindgen(constructor)]
    pub fn new(
        #[wasm_bindgen(unchecked_param_type = "import('../src/udpipe.ts').Udpipe")] udpipe: JsValue,
    ) -> Result<Engine, JsValue> {
        crate::Engine::from_module(udpipe)
            .map(Engine)
            .map_err(thrown)
    }

    /// The document of `input`, read as `format` when one is named.
    pub fn analyze(&self, input: Vec<u8>, format: Option<String>) -> Result<String, JsValue> {
        answer(
            self.0
                .analyze(Input::bytes(input, format.map(Format::named))),
        )
    }
}

/// [`limits`], under the names the build writes into the package.
#[wasm_bindgen]
pub fn caps() -> String {
    text(&std::collections::BTreeMap::from([
        ("maxInputBytes", limits::MAX_INPUT_BYTES),
        ("maxConfigFileBytes", limits::MAX_CONFIG_FILE_BYTES),
        ("maxDownloadBytes", limits::MAX_DOWNLOAD_BYTES),
        ("maxTfidfSentences", limits::MAX_TFIDF_SENTENCES),
        ("maxTextrankSentences", limits::MAX_TEXTRANK_SENTENCES),
        ("maxClusterSentences", limits::MAX_CLUSTER_SENTENCES),
        ("maxRakeTokens", limits::MAX_RAKE_TOKENS),
        ("maxYakeTokens", limits::MAX_YAKE_TOKENS),
        (
            "maxCompressionParagraphBytes",
            limits::MAX_COMPRESSION_PARAGRAPH_BYTES,
        ),
        ("minReadabilityWords", limits::MIN_READABILITY_WORDS),
        ("minCompressionWords", limits::MIN_COMPRESSION_WORDS),
    ]))
}

/// Each type of the TypeScript surface that is a list of names the core
/// takes, which the build writes into the package.
#[wasm_bindgen]
pub fn names() -> String {
    text(&std::collections::BTreeMap::from([
        (
            "Format",
            crate::Engine::shipped_formats().map(Format::name).collect(),
        ),
        ("SummaryMethod", summary_methods()),
        ("KeyphraseMethod", keyphrase_methods()),
    ]))
}

fn summary_methods() -> Vec<&'static str> {
    SummaryMethod::ALL.iter().map(|m| m.name()).collect()
}

fn keyphrase_methods() -> Vec<&'static str> {
    KeyphraseMethod::ALL.iter().map(|m| m.name()).collect()
}

/// The document `document` is the JSON of.
fn read(document: &Text) -> domain::Result<Document> {
    let within = |actual| match actual > MAX_DOCUMENT_BYTES {
        true => Err(Error::InputTooLarge {
            limit: MAX_DOCUMENT_BYTES,
            actual,
            what: "document",
        }),
        false => Ok(()),
    };
    within(document.length())?;
    let json = document.as_string().unwrap_or_default();
    within(json.len())?;
    serde_json::from_str(&json).map_err(|e| Error::InvalidInput {
        reason: "document_unreadable",
        message: format!("the document does not read as one matra wrote: {e}"),
    })
}

/// `n` as a count: a JavaScript number may be negative, a fraction, NaN, or
/// past the core's 32 bits, where a cast would record an `n` nobody asked for.
fn count(n: f64) -> domain::Result<usize> {
    if (0.0..=usize::MAX as f64).contains(&n) && n.fract() == 0.0 {
        Ok(n as usize)
    } else {
        Err(Error::InvalidInput {
            reason: "count_invalid",
            message: format!(
                "`n` must be a whole number from 0 to {}, got {n}",
                usize::MAX
            ),
        })
    }
}

/// `method` naming no method: the refusal, with the names that work.
fn method_unknown(outcome: &str, name: &str, known: &[&str]) -> Error {
    Error::InvalidInput {
        reason: "method_unknown",
        message: format!(
            "unknown {outcome} method `{name}`; expected one of {}",
            known.join(", ")
        ),
    }
}

/// A result as it crosses: the value's JSON, or the error's, thrown.
fn answer(result: domain::Result<impl Serialize>) -> Result<String, JsValue> {
    result.map(|value| text(&value)).map_err(thrown)
}

fn thrown(error: Error) -> JsValue {
    text(&error).into()
}

/// No value matra returns fails to serialize; one that did would be a
/// defect, and reaches the caller as one.
fn text(value: &impl Serialize) -> String {
    serde_json::to_string(value).unwrap_throw()
}

// ---------------------------------------------------------------------------
// Panics
// ---------------------------------------------------------------------------

/// What the hook records: a panic on this target aborts, and the trap that
/// reaches JavaScript says neither.
#[derive(Serialize)]
struct Panic {
    message: String,
    location: String,
}

thread_local! {
    static PANIC: Cell<Option<Panic>> = const { Cell::new(None) };
}

/// Runs whenever an instance starts, [`discard`]'s fresh one included.
#[wasm_bindgen(start)]
fn start() {
    std::panic::set_hook(Box::new(|info| {
        let payload = info.payload();
        let message = payload
            .downcast_ref::<&str>()
            .map(|m| (*m).to_string())
            .or_else(|| payload.downcast_ref::<String>().cloned())
            .unwrap_or_default();
        let location = info.location().map(ToString::to_string).unwrap_or_default();
        PANIC.set(Some(Panic { message, location }));
    }));
}

/// The panic that ended the last call, as JSON, or nothing when the runtime
/// stopped it otherwise. The next call runs on a fresh instance: memory
/// after an abort is not to be trusted.
#[wasm_bindgen]
pub fn discard() -> Option<String> {
    wasm_bindgen::handler::schedule_reinit();
    PANIC.take().map(|panic| text(&panic))
}

/// A panic for the package's tests to meet. Absent from a release build.
#[cfg(debug_assertions)]
#[wasm_bindgen]
pub fn panic() -> String {
    panic!("a panic for the tests")
}
