//! Fixture for .semgrep/rule7-wasm.yml. `semgrep --test` ignores `paths`, so
//! both rules run over this file, which stands in for src/wasm/mod.rs. A doc
//! link to [`crate::nlp::udpipe::Udpipe`] is not an import.

// ok: boundary-rule7-wasm-imports, boundary-rule7-wasm-root-super
use wasm_bindgen::prelude::*;
// ok: boundary-rule7-wasm-imports, boundary-rule7-wasm-root-super
use crate::domain::{self, limits, Document};
// ok: boundary-rule7-wasm-imports, boundary-rule7-wasm-root-super
use crate::{Engine, Input, Inputs, KeyphraseMethod, SummaryMethod};
// ok: boundary-rule7-wasm-imports, boundary-rule7-wasm-root-super
use crate::{clusters, keyphrases, keyphrases_with, summarize, summarize_with, Block};
// ok: boundary-rule7-wasm-imports, boundary-rule7-wasm-root-super
use crate::wasm::outcomes;
// ok: boundary-rule7-wasm-imports, boundary-rule7-wasm-root-super
use super::domain::Error;

// ruleid: boundary-rule7-wasm-imports
use crate::config::Config;
// ruleid: boundary-rule7-wasm-imports
use crate::embed::Embedder;
// ruleid: boundary-rule7-wasm-imports
use crate::cli;
// ruleid: boundary-rule7-wasm-imports
use crate::python::errors;
// ruleid: boundary-rule7-wasm-imports
use crate::extraction::cluster;
// ruleid: boundary-rule7-wasm-imports
use crate::{Engine, extraction::cluster};
// ruleid: boundary-rule7-wasm-imports
use crate::nlp::NlpProvider;
// ruleid: boundary-rule7-wasm-imports
pub(crate) use crate::decompose::Decomposer;
// ruleid: boundary-rule7-wasm-imports
use crate::{
    domain::Document,
    // then the parser
    nlp,
};
// ruleid: boundary-rule7-wasm-imports
use crate::*;
// ruleid: boundary-rule7-wasm-imports
use crate as root;
// ruleid: boundary-rule7-wasm-imports, boundary-rule7-wasm-root-super
use super::super::nlp::NlpProvider;

// ruleid: boundary-rule7-wasm-root-super
use super::nlp::NlpProvider;
// ruleid: boundary-rule7-wasm-root-super
use super::{domain::Document, extraction};

fn analyze(parser: Parser, text: String) -> domain::Result<()> {
    // The exception the rule states: the constructor compiled for the binding.
    // ok: boundary-rule7-wasm-imports, boundary-rule7-wasm-root-super
    let engine = crate::Engine::from_module(parser);
    // ok: boundary-rule7-wasm-imports, boundary-rule7-wasm-root-super
    let s = crate::summarize_with(&doc, 3, crate::SummaryMethod::TfIdf);
    // ruleid: boundary-rule7-wasm-imports
    let parser = crate::nlp::wasm::Worker::new(parser);
    // ruleid: boundary-rule7-wasm-imports
    let (clusters, edges) = crate::extraction::cluster(&embeddings, threshold)?;
    // ruleid: boundary-rule7-wasm-root-super
    let dec = super::decompose::markdown::MarkdownDecomposer;
    Ok(())
}

#[cfg(test)]
mod tests {
    // Test modules are exempt: they may build fixtures however they need.
    // ok: boundary-rule7-wasm-imports, boundary-rule7-wasm-root-super
    use crate::nlp::udpipe::Udpipe;
}
