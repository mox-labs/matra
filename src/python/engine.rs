//! `matra.Engine`: `analyze` one document, `analyze_all` of many.
//!
//! Each keyword is a Rust [`crate::Input`] constructor: `text` is
//! `Input::text`, `file` is `Input::file` (`Input::file_as` with a
//! `format`), `bytes` is `Input::bytes`, `blocks` is block input, `dir`
//! is `Inputs::dir`. Which reader reads a
//! file, how its format is detected and what one failed document costs a
//! stream are the engine's, decided once in Rust.

use std::path::PathBuf;

use pyo3::exceptions::PyTypeError;
use pyo3::prelude::*;
use pyo3::types::{
    PyBool, PyByteArray, PyBytes, PyInt, PyIterator, PyMapping, PySequence, PyString,
};

use crate::config::Config;
use crate::domain::limits::MAX_INPUT_BYTES;
use crate::domain::{Error, Format};

use super::document::{PyDocument, document_error_dict};
use super::errors::{MatraError, invalid_input};
use super::parser::{PyParser, Raised};

/// The analysis pipeline: the pinned parser, or one of the caller's own,
/// and the readers this build ships. Build one and reuse it; loading the
/// model is the slow part.
///
/// Unsendable: the parser holds C-side state its parse path mutates,
/// so an engine stays on the thread that built it, and another thread
/// touching it raises rather than racing. A process pool is fine.
#[pyclass(unsendable, name = "Engine", module = "matra")]
pub(super) struct PyEngine {
    inner: crate::Engine,
    /// What the caller's own parser raised; always empty for the pinned one.
    raised: Raised,
}

#[pymethods]
impl PyEngine {
    /// `Engine::new`: the model located from the environment alone, and
    /// downloaded there on first use, announced on `sys.stderr` first. No
    /// configuration file is read.
    ///
    /// `Engine::new` is `Engine::from_config` over the configuration the
    /// environment alone resolves, which is what this builds, through
    /// `from_config_with_notice` so the download is announced in the
    /// command line's words.
    ///
    /// With `parser`, `Engine::with_parser` around that object, and neither
    /// the model nor the environment is looked at.
    #[new]
    #[pyo3(signature = (*, parser=None))]
    fn new(py: Python<'_>, parser: Option<Bound<'_, PyAny>>) -> PyResult<Self> {
        let raised = Raised::default();
        if let Some(parser) = parser {
            let parser = PyParser::new(&parser, raised.clone())?;
            return Ok(Self {
                inner: crate::Engine::with_parser(parser),
                raised,
            });
        }
        let cfg = Config::from_sources(|key| std::env::var(key).ok(), None).map_err(MatraError)?;
        let inner = crate::Engine::from_config_with_notice(&cfg, |n| super::cli::announce(py, n))
            .map_err(MatraError)?;
        Ok(Self { inner, raised })
    }

    /// `Engine::from_config`, over `Config::from_file(config_file)`, or
    /// over `Config::resolve()` (the environment and the config file it
    /// names) when no file is given. A download is announced on
    /// `sys.stderr`, as `Engine()` announces it.
    #[staticmethod]
    #[pyo3(signature = (config_file=None))]
    fn from_config(py: Python<'_>, config_file: Option<PathBuf>) -> PyResult<Self> {
        let cfg = match config_file {
            Some(path) => Config::from_file(path),
            None => Config::resolve(),
        }
        .map_err(MatraError)?;
        let inner = crate::Engine::from_config_with_notice(&cfg, |n| super::cli::announce(py, n))
            .map_err(MatraError)?;
        Ok(Self {
            inner,
            raised: Raised::default(),
        })
    }

    /// `Engine::analyze` over the one input given.
    #[pyo3(signature = (text=None, *, file=None, bytes=None, blocks=None, format=None))]
    fn analyze(
        &self,
        py: Python<'_>,
        text: Option<String>,
        file: Option<PathBuf>,
        bytes: Option<Bound<'_, PyBytes>>,
        blocks: Option<Bound<'_, PyAny>>,
        format: Option<String>,
    ) -> PyResult<PyDocument> {
        let given: Vec<&str> = [
            ("text", text.is_some()),
            ("file", file.is_some()),
            ("bytes", bytes.is_some()),
            ("blocks", blocks.is_some()),
        ]
        .into_iter()
        .filter_map(|(name, set)| set.then_some(name))
        .collect();
        if given.len() != 1 {
            return Err(PyTypeError::new_err(format!(
                "analyze() takes exactly one of text, file, bytes and blocks; got {}",
                named(&given)
            )));
        }
        let format = format.map(Format::named);
        let input = if let Some(text) = text {
            crate::Input::text(text, format.unwrap_or(Format::PlainText))
        } else if let Some(bytes) = bytes {
            crate::Input::bytes(bytes.as_bytes().to_vec(), format)
        } else if let Some(file) = file {
            match format {
                Some(format) => crate::Input::file_as(file, format),
                None => crate::Input::file(file),
            }
        } else {
            if format.is_some() {
                return Err(PyTypeError::new_err(
                    "format applies to text, bytes and file; blocks are blocks",
                ));
            }
            match blocks {
                Some(blocks) => blocks_input(&blocks)?,
                // Counted above, so not reached; refused rather than a panic.
                None => {
                    return Err(PyTypeError::new_err(
                        "analyze() takes exactly one of text, file, bytes and blocks; got none",
                    ));
                }
            }
        };
        let doc = self
            .inner
            .analyze(input)
            .map_err(|e| self.raised.raise(py, e))?;
        Ok(PyDocument::new(doc))
    }

    /// `Engine::analyze_all` over a directory or texts, lazily: nothing
    /// is read or parsed until the iterator is pulled.
    #[pyo3(signature = (*, dir=None, texts=None, format=None))]
    fn analyze_all(
        slf: Bound<'_, Self>,
        dir: Option<PathBuf>,
        texts: Option<Bound<'_, PyAny>>,
        format: Option<String>,
    ) -> PyResult<DocumentStream> {
        let pending = match (dir, texts) {
            (Some(dir), None) => {
                if format.is_some() {
                    return Err(PyTypeError::new_err(
                        "format applies to texts; each file's format is detected from its \
                         name and bytes",
                    ));
                }
                Pending::Dir(crate::Inputs::dir(dir).map_err(MatraError)?)
            }
            (None, Some(texts)) => {
                if texts.is_instance_of::<PyString>() {
                    return Err(PyTypeError::new_err(
                        "texts takes an iterable of str, and a str alone is one text: \
                         pass it to analyze(), or wrap it in a list",
                    ));
                }
                let format = format.map_or(Format::PlainText, Format::named);
                // One name for every text, so a name with no reader is
                // the call's failure rather than each text's.
                crate::Engine::check_shipped(&format).map_err(MatraError)?;
                Pending::Texts {
                    iter: texts.try_iter()?.unbind(),
                    format,
                }
            }
            (dir, texts) => {
                let given: Vec<&str> = [("dir", dir.is_some()), ("texts", texts.is_some())]
                    .into_iter()
                    .filter_map(|(name, set)| set.then_some(name))
                    .collect();
                return Err(PyTypeError::new_err(format!(
                    "analyze_all() takes exactly one of dir and texts; got {}",
                    named(&given)
                )));
            }
        };
        Ok(DocumentStream {
            engine: slf.unbind(),
            pending,
        })
    }
}

/// What `analyze_all` returns: each pull analyzes the next input and
/// yields its `Document`, or the `DocumentError` dict in its place, in
/// input order. One failed document is one item, and the stream goes on.
#[pyclass(unsendable, name = "DocumentStream", module = "matra")]
pub(super) struct DocumentStream {
    engine: Py<PyEngine>,
    pending: Pending,
}

/// The inputs a stream has not reached yet.
enum Pending {
    Dir(crate::Inputs),
    Texts {
        iter: Py<PyIterator>,
        format: Format,
    },
}

#[pymethods]
impl DocumentStream {
    fn __iter__(slf: PyRef<'_, Self>) -> PyRef<'_, Self> {
        slf
    }

    fn __next__<'py>(&mut self, py: Python<'py>) -> PyResult<Option<Bound<'py, PyAny>>> {
        let input = match &mut self.pending {
            Pending::Dir(inputs) => inputs.next(),
            Pending::Texts { iter, format } => match iter.bind(py).clone().next() {
                None => None,
                Some(item) => {
                    let text = item?.extract::<String>().map_err(|_| {
                        PyTypeError::new_err("texts must hold str, one text per item")
                    })?;
                    Some(crate::Input::text(text, format.clone()))
                }
            },
        };
        let Some(input) = input else {
            return Ok(None);
        };
        // A stream of one through the engine's own stream, so the item a
        // failure becomes (and the path it carries) is the engine's.
        let engine = self.engine.borrow(py);
        match engine.inner.analyze_all(std::iter::once(input)).next() {
            Some(Ok(doc)) => Ok(Some(Bound::new(py, PyDocument::new(doc))?.into_any())),
            Some(Err(err)) => {
                engine.raised.exit(py)?;
                document_error_dict(py, &err).map(Some)
            }
            None => Ok(None),
        }
    }
}

/// Block input from Python data: the list of heading and paragraph dicts
/// (`BlockDict` in `matra.types`, a `HeadingBlock` or a `ParagraphBlock`)
/// read as the `blocks` format, whose reader is the one place the block
/// vocabulary is defined, so a `kind` or a field it does not know is
/// refused by name exactly as it is from JSON.
///
/// The data is the caller's, so it is read one level deep and never
/// walked: a sequence of mappings from `str` to `str` or `int`. Anything
/// else is refused where it sits, whatever it holds, and so is a `str`,
/// `bytes` or `bytearray` given as the sequence. The input cap is counted
/// over the UTF-8 bytes of each key and string as it is read, before it
/// is copied, so the `actual` of the refusal is the bytes read when the
/// read stopped and not the size of the whole input. Whatever the
/// caller's own objects raise while being read is refused the same way,
/// with the exception's text.
fn blocks_input(blocks: &Bound<'_, PyAny>) -> PyResult<crate::Input> {
    let refuse = |what: String| {
        invalid_input(
            "blocks_malformed",
            format!("block input is not a block array: {what}"),
        )
    };
    let raised = |e: PyErr| refuse(e.to_string());
    let text_like = blocks.is_instance_of::<PyString>()
        || blocks.is_instance_of::<PyBytes>()
        || blocks.is_instance_of::<PyByteArray>();
    let Some(sequence) = blocks.cast::<PySequence>().ok().filter(|_| !text_like) else {
        return Err(refuse("expected a sequence of blocks".to_string()));
    };
    let mut read = 0usize;
    let mut count = |bytes: usize| {
        read = read.saturating_add(bytes);
        if read > MAX_INPUT_BYTES {
            return Err(PyErr::from(MatraError(Error::InputTooLarge {
                limit: MAX_INPUT_BYTES,
                actual: read,
                what: "input",
            })));
        }
        Ok(())
    };
    let mut array = Vec::new();
    for index in 0..sequence.len().map_err(raised)? {
        let item = sequence.get_item(index).map_err(raised)?;
        let Ok(fields) = item.cast::<PyMapping>() else {
            return Err(refuse(format!("block {index} is not a mapping")));
        };
        let mut object = serde_json::Map::new();
        for field in fields.items().map_err(raised)?.iter() {
            let (key, value) = field
                .extract::<(Bound<'_, PyAny>, Bound<'_, PyAny>)>()
                .map_err(raised)?;
            let Ok(key) = key.cast::<PyString>() else {
                return Err(refuse(format!(
                    "block {index} has a key that is not a string"
                )));
            };
            let key = key.to_str().map_err(raised)?;
            count(key.len())?;
            let value = if let Ok(text) = value.cast::<PyString>() {
                let text = text.to_str().map_err(raised)?;
                count(text.len())?;
                serde_json::Value::from(text)
            } else if let (true, false, Ok(number)) = (
                value.is_instance_of::<PyInt>(),
                value.is_instance_of::<PyBool>(),
                value.extract::<i64>(),
            ) {
                serde_json::Value::from(number)
            } else {
                return Err(refuse(format!(
                    "block {index} field `{key}` is not a string or an integer"
                )));
            };
            object.insert(key.to_string(), value);
        }
        array.push(serde_json::Value::Object(object));
    }
    Ok(crate::Input::text(
        serde_json::Value::Array(array).to_string(),
        Format::Blocks,
    ))
}

/// The inputs given, for a message: "none", "text", "text and file".
fn named(given: &[&str]) -> String {
    match given {
        [] => "none".to_string(),
        [one] => (*one).to_string(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}
