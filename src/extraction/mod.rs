//! The outcomes derived from a parsed document: a summary, keyphrases,
//! and the clustering step of `matra::clusters`.
//!
//! The decision this module hides is which method ranks sentences or
//! phrases. The outcome functions here ([`summarize`], [`keyphrases`] and
//! their `_with` forms) are public, re-exported at the crate root; the
//! method modules behind them are private, so a method can change, or a
//! new one arrive, without a published name moving. A caller who needs a
//! particular method names it with [`SummaryMethod`] or
//! [`KeyphraseMethod`], and every result records the method that ran and
//! its parameters in its provenance.
//!
//! Every function here reads only a [`Document`] (boundary rule 5): none
//! needs a parser, so all of them run in a build without UDPipe.
//! Embedding is the composition root's half of `matra::clusters`; the
//! clustering over the vectors is [`cluster`], here.

mod rake;
mod semantic;
mod textrank;
mod tfidf;
mod yake;

use crate::domain::{
    Document, Error, Keyphrase, Keyphrases, Parameters, Result, Sentence, Summary, SummarySentence,
};

pub(crate) use semantic::cluster;

/// The names of a method selector: `ALL`, `name` and `named`, from one
/// list. `name` matches with no wildcard, so a variant added to the enum
/// does not compile until it has a name here, and the same entry puts it
/// in `ALL`. The Python tests hold the unions in `python/matra/_types.py`
/// to these lists.
macro_rules! method_names {
    ($selector:ident { $($variant:ident => $name:literal),+ $(,)? }) => {
        impl $selector {
            /// Every method this version has.
            pub const ALL: &'static [Self] = &[$(Self::$variant),+];

            /// The method's name: what `provenance.method` records, and
            /// what the command line's `--method`, the configuration file
            /// and Python's `method=` take.
            pub fn name(self) -> &'static str {
                match self {
                    $(Self::$variant => $name),+
                }
            }

            /// The method `name` names, or `None` when no method has it.
            /// The inverse of [`Self::name`].
            pub fn named(name: &str) -> Option<Self> {
                Self::ALL.iter().copied().find(|m| m.name() == name)
            }

            /// Every method's name, in the order of [`Self::ALL`].
            pub(crate) fn names() -> Vec<&'static str> {
                Self::ALL.iter().map(|m| m.name()).collect()
            }
        }
    };
}

/// How [`summarize_with`] ranks a document's sentences.
///
/// The selector is sent, never received: a result names the method that
/// ran as a string in `provenance.method`, which a reader treats as an
/// open set.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum SummaryMethod {
    /// TF-IDF: each sentence scores the mean TF-IDF of its content
    /// lemmas, each sentence counting as one document for the IDF.
    /// Recorded as `tfidf`.
    TfIdf,
    /// TextRank: PageRank over a graph whose edges are the content lemmas
    /// two sentences share. Recorded as `textrank`.
    TextRank,
}

method_names!(SummaryMethod {
    TfIdf => "tfidf",
    TextRank => "textrank",
});

/// How [`keyphrases_with`] ranks a document's phrases.
///
/// The selector is sent, never received: a result names the method that
/// ran as a string in `provenance.method`, which a reader treats as an
/// open set.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum KeyphraseMethod {
    /// RAKE: runs of nouns, adjectives and proper nouns between stop
    /// words, scored by their words' co-occurrence degree over frequency.
    /// Recorded as `rake`.
    Rake,
    /// YAKE: one to three words that stand together, scored by their words'
    /// capitals, position, frequency, neighbours and spread over sentences.
    /// Recorded as `yake`.
    Yake,
}

method_names!(KeyphraseMethod {
    Rake => "rake",
    Yake => "yake",
});

/// The method [`summarize`] runs: TF-IDF, the default
/// `config/default.toml` ships as `summary.method`. Written here as
/// well, because the library reads no configuration; a test holds the two
/// together. Changing it changes what `summarize` returns, which is a
/// breaking change.
pub(crate) const DEFAULT_SUMMARY_METHOD: SummaryMethod = SummaryMethod::TfIdf;

/// The method [`keyphrases`] runs: RAKE, the default
/// `config/default.toml` ships as `keyphrases.method`, held to it by
/// the same test. Changing it is a breaking change.
pub(crate) const DEFAULT_KEYPHRASE_METHOD: KeyphraseMethod = KeyphraseMethod::Rake;

/// Refuse a document that counts content it does not hold: sentences in
/// its metrics and none in its sections, or, when the outcome reads
/// `tokens`, a sentence with words and no tokens. That is what
/// `matra analyze --json --depth` writes and [`Document`] reads back, and
/// an outcome over it would be an empty success for a document that is
/// not empty.
pub(crate) fn refuse_cut(doc: &Document, tokens: bool) -> Result<()> {
    let missing = if doc.metrics.total_sentences > 0 && doc.sentences().next().is_none() {
        "sentences"
    } else if tokens
        && doc
            .sentences()
            .any(|s| s.word_count > 0 && s.tokens.is_empty())
    {
        "tokens"
    } else {
        return Ok(());
    };
    Err(Error::InvalidInput {
        reason: "document_cut",
        message: format!(
            "the document counts {missing} it does not hold, as `matra analyze --json --depth` \
             writes it; this needs the whole document"
        ),
    })
}

/// The `n` sentences that best represent `doc`, in document order, ranked
/// by the default method (TF-IDF).
///
/// `n` of 0, or a document with no sentences, is an empty summary, not an
/// error. The result's provenance is the document's, with `method` and
/// `parameters.n` recorded.
///
/// ```
/// # fn example(doc: &matra::domain::Document) -> matra::domain::Result<()> {
/// let summary = matra::summarize(doc, 3)?;
/// for sentence in &summary.sentences {
///     println!("{:.3} {}", sentence.score, sentence.text);
/// }
/// # Ok(())
/// # }
/// ```
///
/// # Errors
///
/// [`crate::domain::Error::InputTooLarge`] when the document has more
/// sentences than the method's cap (2,000, `what` naming the method);
/// [`crate::domain::Error::InvalidInput`] (`document_cut`) when the
/// document counts sentences or tokens it does not hold, as one cut by
/// `matra analyze --json --depth` does.
pub fn summarize(doc: &Document, n: usize) -> Result<Summary> {
    summarize_with(doc, n, DEFAULT_SUMMARY_METHOD)
}

/// [`summarize`], ranked by the method the caller names.
///
/// ```
/// # fn example(doc: &matra::domain::Document) -> matra::domain::Result<()> {
/// let summary = matra::summarize_with(doc, 3, matra::SummaryMethod::TextRank)?;
/// assert_eq!(summary.provenance.method.as_deref(), Some("textrank"));
/// # Ok(())
/// # }
/// ```
///
/// # Errors
///
/// As [`summarize`].
pub fn summarize_with(doc: &Document, n: usize, method: SummaryMethod) -> Result<Summary> {
    refuse_cut(doc, true)?;
    let sentences: Vec<&Sentence> = doc.sentences().collect();
    let ranked = match method {
        SummaryMethod::TfIdf => tfidf::rank(&sentences, n)?,
        SummaryMethod::TextRank => textrank::rank(&sentences, n)?,
    };
    Ok(Summary {
        provenance: doc.provenance.derived(method.name(), Parameters::count(n)),
        sentences: ranked
            .into_iter()
            .map(|(index, score)| SummarySentence::new(index, sentences[index], score))
            .collect(),
    })
}

/// At most `n` phrases that best name what `doc` is about, highest score
/// first, ranked by the default method (RAKE), each with every place it
/// occurs.
///
/// `n` of 0, or a document with no content words, is an empty result,
/// not an error. The result's provenance is the document's, with `method`
/// and `parameters.n` recorded.
///
/// ```
/// # fn example(doc: &matra::domain::Document) -> matra::domain::Result<()> {
/// let found = matra::keyphrases(doc, 10)?;
/// for phrase in &found.phrases {
///     println!("{:.3} {} ({} times)", phrase.score, phrase.phrase, phrase.occurrences.len());
/// }
/// # Ok(())
/// # }
/// ```
///
/// # Errors
///
/// [`crate::domain::Error::InputTooLarge`] when the document has more
/// tokens than the method's cap (200,000, `what` naming the method);
/// [`crate::domain::Error::InvalidInput`] (`document_cut`) when the
/// document counts sentences or tokens it does not hold, as one cut by
/// `matra analyze --json --depth` does.
pub fn keyphrases(doc: &Document, n: usize) -> Result<Keyphrases> {
    keyphrases_with(doc, n, DEFAULT_KEYPHRASE_METHOD)
}

/// [`keyphrases`], ranked by the method the caller names.
///
/// ```
/// # fn example(doc: &matra::domain::Document) -> matra::domain::Result<()> {
/// let found = matra::keyphrases_with(doc, 10, matra::KeyphraseMethod::Yake)?;
/// assert_eq!(found.provenance.method.as_deref(), Some("yake"));
/// # Ok(())
/// # }
/// ```
///
/// # Errors
///
/// As [`keyphrases`].
pub fn keyphrases_with(doc: &Document, n: usize, method: KeyphraseMethod) -> Result<Keyphrases> {
    refuse_cut(doc, true)?;
    let sentences: Vec<&Sentence> = doc.sentences().collect();
    let phrases = match method {
        KeyphraseMethod::Rake => rake::keyphrases(&sentences, n)?,
        KeyphraseMethod::Yake => yake::keyphrases(&sentences, n)?,
    };
    Ok(Keyphrases {
        provenance: doc.provenance.derived(method.name(), Parameters::count(n)),
        phrases,
    })
}

/// Rank `candidates` by score, highest first, keeping the order they were
/// inserted in among equal scores, and keep the first `n`.
///
/// Both keyphrase methods collect their candidates in the order each
/// phrase is first met (RAKE in document order, YAKE by window size
/// within each run of words), so a tie resolves the same way on
/// every run, rather than in a hash map's iteration order.
fn rank_phrases(mut candidates: Vec<Keyphrase>, n: usize) -> Vec<Keyphrase> {
    candidates.sort_by(|a, b| {
        b.score
            .partial_cmp(&a.score)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    candidates.truncate(n);
    candidates
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The names are what `provenance.method` holds, so they are pinned:
    /// changing one is a breaking change.
    #[test]
    fn a_methods_name_names_it_back() {
        assert_eq!(SummaryMethod::names(), ["tfidf", "textrank"]);
        assert_eq!(KeyphraseMethod::names(), ["rake", "yake"]);
        for &method in SummaryMethod::ALL {
            assert_eq!(SummaryMethod::named(method.name()), Some(method));
        }
        for &method in KeyphraseMethod::ALL {
            assert_eq!(KeyphraseMethod::named(method.name()), Some(method));
        }
        assert_eq!(SummaryMethod::named("rake"), None);
        assert_eq!(KeyphraseMethod::named("RAKE"), None);
    }
}
