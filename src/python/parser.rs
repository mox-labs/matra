//! A parser from Python: any object with `parse` and `identity` standing in
//! for [`NlpProvider`], which `Engine(parser=...)` takes.
//!
//! What it returns is converted here and checked by the engine, as every
//! parser's output is. Only the shape (sequences of sequences of mappings,
//! each key's type) is refused here, since there is no [`Token`] without it.

use std::cell::Cell;
use std::sync::{Arc, Mutex, PoisonError};

use pyo3::conversion::FromPyObjectOwned;
use pyo3::exceptions::{PyException, PyTypeError};
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyList, PyMapping, PySequence, PyString};

use crate::domain::{Error, Identity, Result, Span, Token};
use crate::nlp::NlpProvider;

use super::errors::{MatraError, invalid_input};

/// How many `parse()` calls may be running inside one another on a thread. A
/// `parse()` may analyze another text, with its own engine or another; one
/// that always does would overflow the stack, which ends the process, before
/// Python's own recursion limit is reached.
const MAX_NESTED: usize = 16;

thread_local! {
    static NESTED: Cell<usize> = const { Cell::new(0) };
}

/// A Python object standing in for an [`NlpProvider`], held and called as
/// `PyEmbedder` holds and calls an embedder, its identity read once.
pub(super) struct PyParser {
    obj: Py<PyAny>,
    identity: Identity,
    raised: Raised,
}

impl PyParser {
    /// Wrap `obj`, reading its `identity()` now. What its `parse()` raises
    /// is kept in `raised`.
    ///
    /// # Errors
    ///
    /// `InvalidInputError` if `identity()` is missing, raises, or returns
    /// something other than a dict in the shape of `provenance["parser"]`.
    /// An exception that is not an `Exception` is raised as it is.
    pub(super) fn new(obj: &Bound<'_, PyAny>, raised: Raised) -> PyResult<Self> {
        let returned = obj.call_method0("identity").map_err(|e| {
            if is_exit(obj.py(), &e) {
                return e;
            }
            invalid_input(
                "parser_identity_failed",
                format!("calling identity() on the parser failed: {e}"),
            )
        })?;
        let identity = pythonize::depythonize(&returned).map_err(|e| {
            invalid_input(
                "parser_identity_shape",
                format!(
                    "the parser's identity() must return a dict with a `name` string \
                     and optional `model`, `sha256` and `license` strings: {e}"
                ),
            )
        })?;
        Ok(Self {
            obj: obj.clone().unbind(),
            identity,
            raised,
        })
    }
}

impl NlpProvider for PyParser {
    fn parse(&self, text: &str) -> Result<Vec<Vec<Token>>> {
        let nested = NESTED.get();
        if nested == MAX_NESTED {
            return Err(failed(format!(
                "the parser's parse() is running {MAX_NESTED} times inside itself: it analyzes \
                 with an engine that parses with it"
            )));
        }
        // Reading what came back is inside too: a sequence or a mapping of the
        // caller's own runs the caller's code.
        NESTED.set(nested + 1);
        let sentences = Python::attach(|py| {
            let returned = self
                .obj
                .bind(py)
                .call_method1("parse", (text,))
                .map_err(|e| self.raised.failed("the parser's parse() raised", e))?;
            sentences_of(text, returned, &self.raised)
        });
        NESTED.set(nested);
        sentences
    }

    fn identity(&self) -> Identity {
        self.identity.clone()
    }
}

/// The exception a parser's code raised, on its way past the port,
/// whose error type holds text and no Python object. The engine's wrapper
/// and its [`PyParser`] share one. A raise ends the analysis it happened in,
/// so what is kept always belongs to the error that analysis returns.
#[derive(Clone, Default)]
pub(super) struct Raised(Arc<Mutex<Option<PyErr>>>);

impl Raised {
    /// The error for `e`, raised by the caller's code, which is kept.
    fn failed(&self, what: &str, e: PyErr) -> Error {
        let error = failed(format!("{what} {e}"));
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = Some(e);
        error
    }

    fn take(&self) -> Option<PyErr> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).take()
    }

    /// `error` as Python raises it: the parser's own exception as its
    /// `__cause__`, or in its place when it is a `KeyboardInterrupt`, a
    /// `SystemExit` or another that is not an `Exception`.
    pub(super) fn raise(&self, py: Python<'_>, error: Error) -> PyErr {
        match self.take() {
            Some(e) if is_exit(py, &e) => e,
            cause => {
                let error = PyErr::from(MatraError(error));
                if cause.is_some() {
                    error.set_cause(py, cause);
                }
                error
            }
        }
    }

    /// For a stream, where a failed document is an item: `Err` only with an
    /// exception that is not an `Exception`, which ends the stream.
    pub(super) fn exit(&self, py: Python<'_>) -> PyResult<()> {
        match self.take() {
            Some(e) if is_exit(py, &e) => Err(e),
            _ => Ok(()),
        }
    }
}

/// Whether `e` asks the program to stop rather than reports a failure.
fn is_exit(py: Python<'_>, e: &PyErr) -> bool {
    !e.is_instance_of::<PyException>(py)
}

fn failed(cause: String) -> Error {
    Error::ParseFailed {
        reason: None,
        cause,
    }
}

/// The tokens `parse()` returned for `text`. One cursor walks the text
/// across the sentences, so a word that repeats is placed after the one
/// before it. Where `misc` is absent and the next token starts at the byte
/// this one ends, it is `SpaceAfter=No`, as the port asks: the sentence's
/// text is rebuilt from the forms.
fn sentences_of(
    text: &str,
    returned: Bound<'_, PyAny>,
    raised: &Raised,
) -> Result<Vec<Vec<Token>>> {
    let listed = list_of(returned).map_err(|e| {
        raised.failed(
            "the parser's parse() must return a sequence of sentences:",
            e,
        )
    })?;
    let mut sentences: Vec<Vec<Token>> = Vec::with_capacity(listed.len());
    let mut cursor = 0;
    // The previous token, when it came without `misc`.
    let mut without_misc: Option<(usize, usize)> = None;
    for (s, sentence) in listed.iter().enumerate() {
        let sentence = list_of(sentence).map_err(|e| {
            let what = format!(
                "sentence {} from the parser must be a sequence of tokens:",
                s + 1
            );
            raised.failed(&what, e)
        })?;
        sentences.push(Vec::with_capacity(sentence.len()));
        for (t, dict) in sentence.iter().enumerate() {
            let at = format!("sentence {}, token {} from the parser", s + 1, t + 1);
            let dict =
                dict_of(dict).map_err(|e| raised.failed(&format!("{at} must be a mapping:"), e))?;
            let (token, has_misc) = Fields { dict, at }.token(text, cursor)?;
            if let Some((s, t)) = without_misc
                && token.span.byte_start == cursor
            {
                sentences[s][t].misc = "SpaceAfter=No".to_string();
            }
            cursor = token.span.byte_end;
            without_misc = (!has_misc).then_some((s, t));
            sentences[s].push(token);
        }
    }
    Ok(sentences)
}

/// A sequence as a list: itself when it is one, else its items. A `str` is a
/// sequence to Python and never one of sentences or tokens.
fn list_of(obj: Bound<'_, PyAny>) -> PyResult<Bound<'_, PyList>> {
    match obj.cast::<PyList>() {
        Ok(list) => Ok(list.clone()),
        Err(_) if obj.is_instance_of::<PyString>() => Err(PyTypeError::new_err("got a 'str'")),
        Err(_) => obj.cast::<PySequence>()?.to_list(),
    }
}

/// A mapping as a dict: itself when it is one, else its items.
fn dict_of(obj: Bound<'_, PyAny>) -> PyResult<Bound<'_, PyDict>> {
    if let Ok(dict) = obj.cast::<PyDict>() {
        return Ok(dict.clone());
    }
    let dict = PyDict::new(obj.py());
    dict.update(obj.cast::<PyMapping>()?)?;
    Ok(dict)
}

/// One token's keys, and where it sits, which every failure names.
struct Fields<'py> {
    dict: Bound<'py, PyDict>,
    at: String,
}

impl<'py> Fields<'py> {
    const KEYS: [&'static str; 12] = [
        "id", "span", "text", "lemma", "pos", "xpos", "features", "head", "dep", "deps", "misc",
        "is_punct",
    ];

    fn broken(&self, what: impl std::fmt::Display) -> Error {
        failed(format!("{}: {what}", self.at))
    }

    fn get<T: FromPyObjectOwned<'py>>(&self, key: &str) -> Result<Option<T>> {
        let wrong = |e: PyErr| self.broken(format!("`{key}`: {e}"));
        match self.dict.get_item(key).map_err(wrong)? {
            Some(value) => value.extract::<T>().map(Some).map_err(|e| wrong(e.into())),
            None => Ok(None),
        }
    }

    fn need<T: FromPyObjectOwned<'py>>(&self, key: &str) -> Result<T> {
        self.get(key)?
            .ok_or_else(|| self.broken(format!("`{key}` is missing")))
    }

    /// The token, placed at or after byte `from` when it names no `span`,
    /// and whether it came with `misc`.
    fn token(&self, text: &str, from: usize) -> Result<(Token, bool)> {
        for key in self.dict.keys() {
            let name = key.cast::<PyString>().ok().and_then(|k| k.to_str().ok());
            if !name.is_some_and(|name| Self::KEYS.contains(&name)) {
                return Err(self.broken(format!("unknown key {key:?}")));
            }
        }
        let form: String = self.need("text")?;
        let pos: String = self.need("pos")?;
        let span = match self.get::<Bound<'_, PyAny>>("span")? {
            Some(span) => {
                pythonize::depythonize(&span).map_err(|e| self.broken(format!("`span`: {e}")))?
            }
            None => Span::of_form(text, from, &form).ok_or_else(|| {
                self.broken(format!(
                    "{form:?} is not the next thing in the paragraph after byte {from}, where \
                     the token before it ends, so it has no span"
                ))
            })?,
        };
        let misc: Option<String> = self.get("misc")?;
        let has_misc = misc.is_some();
        let token = Token {
            id: self.need("id")?,
            span,
            text: form,
            lemma: self.need("lemma")?,
            is_punct: self.get("is_punct")?.unwrap_or(pos == "PUNCT"),
            pos,
            xpos: self.get("xpos")?.unwrap_or_default(),
            features: self.get("features")?.unwrap_or_default(),
            head: self.need("head")?,
            dep: self.need("dep")?,
            deps: self.get("deps")?.unwrap_or_default(),
            misc: misc.unwrap_or_default(),
        };
        Ok((token, has_misc))
    }
}
