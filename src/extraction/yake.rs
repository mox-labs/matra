//! YAKE keyphrase extraction.
//!
//! The method of Campos, Mangaravite, Pasquali, Jorge, Nunes and Jatowt,
//! "A Text Feature Based Automatic Keyword Extraction Method for Single
//! Documents", ECIR 2018; equation numbers here are that paper's. Each
//! word is scored from five features of the text, and a candidate of one
//! to three words from its words' scores. The paper's scores run lower for
//! more relevant; the output is the reciprocal, so higher is more relevant.
//! Where matra differs is listed in `site/content/reference/methodology.md`.

use std::collections::{HashMap, HashSet};

use crate::domain::{Error, Keyphrase, Result, Sentence, Span, Token};
use crate::stopwords::is_stop_word;

/// YAKE's cap, on tokens rather than sentences, and its cost model:
/// [`limits::MAX_YAKE_TOKENS`](crate::domain::limits::MAX_YAKE_TOKENS).
use crate::domain::limits::MAX_YAKE_TOKENS as MAX_TOKENS;

/// One word where it occurs, and what the features read from it.
struct Word {
    lemma: String,
    span: Span,
    /// Starts with a capital, and is not the sentence's first word.
    capital: bool,
    /// Two or more letters, all of them capitals.
    acronym: bool,
}

impl Word {
    fn new(token: &Token, first: bool) -> Self {
        let lemma = token.lemma.to_lowercase();
        let mut letters = token.text.chars().filter(|c| c.is_alphabetic());
        Self {
            span: token.span,
            capital: !first && token.text.starts_with(char::is_uppercase),
            acronym: letters.clone().count() > 1 && letters.all(char::is_uppercase),
            lemma,
        }
    }
}

/// A stop word, or a single character such as the `s` of `'s`: it has a
/// score, and can stand inside a candidate, but cannot start or end one.
fn is_stop(lemma: &str) -> bool {
    lemma.trim_start_matches(['\'', '’']).len() <= 1 || is_stop_word(lemma)
}

/// The words seen beside one word, on one side.
#[derive(Default)]
struct Neighbors<'a> {
    distinct: HashSet<&'a str>,
    seen: usize,
}

impl<'a> Neighbors<'a> {
    fn add(&mut self, word: Option<&'a Word>) {
        if let Some(word) = word {
            self.distinct.insert(&word.lemma);
            self.seen += 1;
        }
    }

    /// One side of equation 4: `0.5 + (WL * TF / MaxTF + PL)`.
    fn relatedness(&self, tf: f64, max_tf: f64) -> f64 {
        let distinct = self.distinct.len() as f64;
        0.5 + distinct / self.seen.max(1) as f64 * tf / max_tf + distinct / max_tf
    }
}

/// What the document says of one word, over all its occurrences.
#[derive(Default)]
struct Term<'a> {
    tf: usize,
    capitals: usize,
    acronyms: usize,
    /// The sentences it occurs in, counted from 1, in order.
    sentences: Vec<usize>,
    left: Neighbors<'a>,
    right: Neighbors<'a>,
}

/// The frequencies every word's score is read against.
struct Frequencies {
    max: f64,
    /// The mean plus one standard deviation, equation 3's denominator.
    spread: f64,
    sentences: f64,
}

impl Term<'_> {
    /// The word's score, equation 6. Lower is more relevant.
    fn score(&self, all: &Frequencies) -> f64 {
        let tf = self.tf as f64;
        // Equation 1. It divides by log2(TF), which is 0 for a word that
        // occurs once; that word is scored as one that occurs twice.
        let casing = self.capitals.max(self.acronyms) as f64 / tf.log2().max(1.0);
        // Equation 2, over the median of the sentence numbers.
        let n = self.sentences.len();
        let median = (self.sentences[(n - 1) / 2] + self.sentences[n / 2]) as f64 / 2.0;
        let position = (2.0 + median).log2().log2();
        let frequency = tf / all.spread;
        let relatedness = self.left.relatedness(tf, all.max) + self.right.relatedness(tf, all.max);
        let spread = n as f64 / all.sentences;
        relatedness * position / (casing + frequency / relatedness + spread / relatedness)
    }
}

/// At most `n` keyphrases ranked by YAKE, each with every place it
/// occurs.
///
/// A candidate is one to three words that stand together in the source,
/// with no punctuation between them, and neither starts nor ends with a
/// stop word. Returns top phrases sorted by relevance (highest score
/// first).
///
/// Returns [`Error::InputTooLarge`] when the total token count across all
/// input sentences exceeds the per-extractor `MAX_TOKENS` cap.
pub(super) fn keyphrases(sentences: &[&Sentence], n: usize) -> Result<Vec<Keyphrase>> {
    if sentences.is_empty() || n == 0 {
        return Ok(Vec::new());
    }
    let total_tokens: usize = sentences.iter().map(|s| s.tokens.len()).sum();
    if total_tokens > MAX_TOKENS {
        return Err(Error::InputTooLarge {
            limit: MAX_TOKENS,
            actual: total_tokens,
            what: super::KeyphraseMethod::Yake.name(),
        });
    }

    // The runs of words between punctuation, each with its sentence's
    // number. Neighbours and candidates are both read inside one run.
    let mut runs: Vec<(usize, Vec<Word>)> = Vec::new();
    for (i, sentence) in sentences.iter().enumerate() {
        let mut first = true;
        for run in sentence.tokens.split(|t| t.is_punct) {
            let words = run
                .iter()
                .map(|t| Word::new(t, std::mem::take(&mut first)))
                .collect();
            runs.push((i + 1, words));
        }
    }

    let mut terms: HashMap<&str, Term> = HashMap::new();
    for (sentence, words) in &runs {
        for (i, word) in words.iter().enumerate() {
            let term = terms.entry(&word.lemma).or_default();
            term.tf += 1;
            term.capitals += usize::from(word.capital);
            term.acronyms += usize::from(word.acronym);
            if term.sentences.last() != Some(sentence) {
                term.sentences.push(*sentence);
            }
            term.left.add(i.checked_sub(1).and_then(|i| words.get(i)));
            term.right.add(words.get(i + 1));
        }
    }

    // Equation 3 compares a word with "the mean of the terms" and does not
    // say whether stop words count. They do not here: theirs are so high
    // that no other word would stand out. The sums are of integers, so the
    // map's order does not reach the result.
    let tfs: Vec<usize> = terms
        .iter()
        .filter(|(lemma, _)| !is_stop(lemma))
        .map(|(_, term)| term.tf)
        .collect();
    let count = tfs.len().max(1) as f64;
    let mean = tfs.iter().sum::<usize>() as f64 / count;
    let square = tfs.iter().map(|tf| tf * tf).sum::<usize>() as f64 / count;
    let all = Frequencies {
        max: terms.values().map(|t| t.tf).max().unwrap_or(1) as f64,
        spread: mean + (square - mean * mean).max(0.0).sqrt(),
        sentences: sentences.len() as f64,
    };
    let scores: HashMap<&str, f64> = terms
        .iter()
        .map(|(lemma, term)| (*lemma, term.score(&all)))
        .collect();

    // Candidates in the order they are first met, each holding its words'
    // product over one plus their sum until its frequency is known.
    let mut phrases: Vec<Keyphrase> = Vec::new();
    let mut slot: HashMap<String, usize> = HashMap::new();
    for (_, words) in &runs {
        for window in 1..=3 {
            for ngram in words.windows(window) {
                let (first, last) = (&ngram[0], &ngram[window - 1]);
                if is_stop(&first.lemma) || is_stop(&last.lemma) {
                    continue;
                }
                let lemmas: Vec<&str> = ngram.iter().map(|w| w.lemma.as_str()).collect();
                let phrase = lemmas.join(" ");
                let at = *slot.entry(phrase).or_insert_with_key(|phrase| {
                    let of = || lemmas.iter().map(|lemma| scores[lemma]);
                    phrases.push(Keyphrase {
                        phrase: phrase.clone(),
                        score: of().product::<f64>() / (1.0 + of().sum::<f64>()),
                        occurrences: Vec::new(),
                    });
                    phrases.len() - 1
                });
                phrases[at]
                    .occurrences
                    .push(Span::new(first.span.byte_start, last.span.byte_end));
            }
        }
    }

    // Equation 7 divides by the candidate's frequency; the reciprocal
    // makes higher more relevant.
    for phrase in &mut phrases {
        phrase.score = phrase.occurrences.len() as f64 / phrase.score;
    }
    Ok(super::rank_phrases(phrases, n))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tok(id: usize, text: &str, pos: &str) -> Token {
        Token {
            id,
            span: Default::default(),
            text: text.to_string(),
            lemma: text.to_lowercase(),
            pos: pos.to_string(),
            xpos: String::new(),
            features: std::collections::BTreeMap::new(),
            dep: String::new(),
            head: 0,
            deps: String::new(),
            misc: String::new(),
            is_punct: pos == "PUNCT",
        }
    }

    fn sent(text: &str, tokens: Vec<Token>) -> Sentence {
        Sentence::new(text.to_string(), tokens)
    }

    fn run(sentences: &[Sentence], n: usize) -> Result<Vec<Keyphrase>> {
        keyphrases(&sentences.iter().collect::<Vec<_>>(), n)
    }

    /// Tokens of `text`, one per space-separated word with its span.
    fn spanned(text: &str) -> Sentence {
        let mut at = 0;
        let tokens = text
            .split(' ')
            .enumerate()
            .map(|(i, word)| {
                let pos = if word == "," { "PUNCT" } else { "NOUN" };
                let mut token = tok(i + 1, word, pos);
                token.span = Span::new(at, at + word.len());
                at += word.len() + 1;
                token
            })
            .collect();
        sent(text, tokens)
    }

    /// Every occurrence of a phrase is reported, in document order.
    #[test]
    fn a_phrase_reports_every_occurrence() {
        let result = run(&[spanned("red data of red data")], 20).unwrap();
        let found = result.iter().find(|k| k.phrase == "red data").unwrap();
        assert_eq!(found.occurrences, [Span::new(0, 8), Span::new(12, 20)]);
    }

    /// A phrase is a stretch of the source: its words stand together there,
    /// with no punctuation between them (#110), and a stop word can be
    /// inside it but not at either end.
    #[test]
    fn a_phrase_is_a_stretch_of_the_source() {
        let text = "the quick data of red , blue fields 's";
        let result = run(&[spanned(text)], 50).unwrap();
        let phrases: Vec<&str> = result.iter().map(|k| k.phrase.as_str()).collect();
        assert!(phrases.contains(&"data of red"), "{phrases:?}");
        assert!(phrases.contains(&"blue fields"), "{phrases:?}");
        for found in &result {
            for span in &found.occurrences {
                assert_eq!(&text[span.byte_start..span.byte_end], found.phrase);
            }
            assert!(!found.phrase.contains(','), "{}", found.phrase);
            for end in [
                found.phrase.split(' ').next(),
                found.phrase.split(' ').next_back(),
            ] {
                assert!(
                    ![Some("of"), Some("the"), Some("'s")].contains(&end),
                    "{}",
                    found.phrase
                );
            }
        }
    }

    /// The scores of the paper's equations 1 to 7, worked by hand.
    ///
    /// `solar` and `power` each occur twice, `grows` and `cheap` once, so
    /// MaxTF is 2, the mean 1.5 and the deviation 0.5. Both are in
    /// sentences 1 and 2: position log2(log2(2 + 1.5)) = 0.853880. Each
    /// has one neighbour seen once on one side, 0.5 + 1 + 0.5, and one
    /// seen twice on the other, 0.5 + 0.5 + 0.5: relatedness 3.5. Both
    /// have frequency 2 / 2 and spread 2 / 2. Only `solar` has a capital
    /// that does not open its sentence, casing 1 / log2(2). So
    /// S(solar) = 3.5 * 0.853880 / (1 + 2 / 3.5) = 1.901823 and
    /// S(power) = 3.5 * 0.853880 / (2 / 3.5) = 5.230014, and the output is
    /// TF * (1 + sum) / product.
    #[test]
    fn scores_follow_the_papers_equations() {
        let result = run(
            &[spanned("Solar power grows"), spanned("cheap Solar power")],
            50,
        )
        .unwrap();
        for (phrase, expected) in [("solar", 3.051622), ("solar power", 1.635105)] {
            let found = result.iter().find(|k| k.phrase == phrase).unwrap();
            assert!(
                (found.score - expected).abs() < 1e-5,
                "{phrase}: {}",
                found.score
            );
        }
    }

    /// Equation 1 divides by log2(TF), which is 0 for a word that occurs
    /// once.
    #[test]
    fn a_capitalised_word_that_occurs_once_has_a_finite_score() {
        let result = run(&[spanned("we visited Paris")], 50).unwrap();
        assert!(result.iter().any(|k| k.phrase == "paris"));
        assert!(result.iter().all(|k| k.score.is_finite() && k.score > 0.0));
    }

    #[test]
    fn empty_returns_empty() {
        assert!(keyphrases(&[], 5).unwrap().is_empty());
    }

    #[test]
    fn max_zero_returns_empty() {
        let sentences = vec![sent("hello", vec![tok(1, "hello", "NOUN")])];
        assert!(run(&sentences, 0).unwrap().is_empty());
    }

    #[test]
    fn extracts_keyphrases() {
        let sentences = vec![
            sent(
                "machine learning algorithms process data",
                vec![
                    tok(1, "machine", "NOUN"),
                    tok(2, "learning", "NOUN"),
                    tok(3, "algorithms", "NOUN"),
                    tok(4, "process", "VERB"),
                    tok(5, "data", "NOUN"),
                ],
            ),
            sent(
                "machine learning models train on data",
                vec![
                    tok(1, "machine", "NOUN"),
                    tok(2, "learning", "NOUN"),
                    tok(3, "models", "NOUN"),
                    tok(4, "train", "VERB"),
                    tok(5, "data", "NOUN"),
                ],
            ),
        ];

        let result = run(&sentences, 5).unwrap();
        assert!(!result.is_empty());
        // "machine learning" should appear as a high-scoring phrase.
        let phrases: Vec<&str> = result.iter().map(|k| k.phrase.as_str()).collect();
        assert!(
            phrases
                .iter()
                .any(|p| p.contains("machine") && p.contains("learning")),
            "expected 'machine learning' in {:?}",
            phrases
        );
    }

    #[test]
    fn scores_are_positive() {
        let sentences = vec![sent(
            "architecture determines quality",
            vec![
                tok(1, "architecture", "NOUN"),
                tok(2, "determines", "VERB"),
                tok(3, "quality", "NOUN"),
            ],
        )];

        let result = run(&sentences, 5).unwrap();
        for kp in &result {
            assert!(kp.score > 0.0, "score should be positive: {}", kp.score);
        }
    }

    #[test]
    fn repeated_terms_score_higher() {
        let sentences = vec![
            sent(
                "system design patterns",
                vec![
                    tok(1, "system", "NOUN"),
                    tok(2, "design", "NOUN"),
                    tok(3, "patterns", "NOUN"),
                ],
            ),
            sent(
                "system design principles",
                vec![
                    tok(1, "system", "NOUN"),
                    tok(2, "design", "NOUN"),
                    tok(3, "principles", "NOUN"),
                ],
            ),
            sent(
                "unrelated words here",
                vec![
                    tok(1, "unrelated", "ADJ"),
                    tok(2, "words", "NOUN"),
                    tok(3, "here", "ADV"),
                ],
            ),
        ];

        let result = run(&sentences, 3).unwrap();
        // "system design" appears twice, should rank high.
        assert!(!result.is_empty());
        let top = &result[0];
        assert!(
            top.phrase.contains("system") || top.phrase.contains("design"),
            "expected repeated terms to rank high, got: {}",
            top.phrase
        );
    }

    #[test]
    fn rejects_oversized_input() {
        // One sentence with MAX_TOKENS + 1 tokens, exceeds cap.
        let tokens: Vec<crate::domain::Token> = (0..MAX_TOKENS + 1)
            .map(|i| tok(i + 1, "x", "NOUN"))
            .collect();
        let sentences = vec![sent("x".repeat(MAX_TOKENS + 1).as_str(), tokens)];
        match run(&sentences, 5) {
            Err(Error::InputTooLarge {
                limit,
                actual,
                what,
            }) => {
                assert_eq!(limit, MAX_TOKENS);
                assert_eq!(actual, MAX_TOKENS + 1);
                assert_eq!(what, "yake");
            }
            other => panic!("expected InputTooLarge, got {other:?}"),
        }
    }
}
