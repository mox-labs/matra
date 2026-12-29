//! From UDPipe's words to matra's tokens: the one copy of the mapping,
//! over plain column values, so every build of UDPipe gives the same
//! tokens. It names no binding; an adapter turns its binding's words into
//! [`Word`]s and calls [`sentences_of`].

use std::collections::BTreeMap;

use crate::domain::{Error, Result, Span, Token, features_from_conllu};

/// One word as UDPipe emitted it: its CoNLL-U columns, and the 0-based
/// index of its sentence. UDPipe's numbers are signed.
#[derive(Debug, Clone)]
pub(super) struct Word {
    pub(super) sentence: i32,
    pub(super) id: i32,
    pub(super) form: String,
    pub(super) lemma: String,
    pub(super) upos: String,
    pub(super) xpos: String,
    pub(super) feats: String,
    pub(super) head: i32,
    pub(super) deprel: String,
    pub(super) misc: String,
}

/// The sentences of `text`, from the words UDPipe read in it, each token
/// placed by [`Span::of_form`].
pub(super) fn sentences_of(
    text: &str,
    words: impl IntoIterator<Item = Word>,
) -> Result<Vec<Vec<Token>>> {
    let mut by_sentence: BTreeMap<i32, Vec<Word>> = BTreeMap::new();
    for word in words {
        by_sentence.entry(word.sentence).or_default().push(word);
    }

    // The tokens follow the text in order across sentences, so one
    // cursor walks the text once to give every token its span.
    let mut cursor = 0;
    by_sentence
        .into_iter()
        .map(|(sentence, words)| {
            let mut tokens = words
                .into_iter()
                .map(token_of)
                .collect::<Result<Vec<Token>>>()?;
            for token in &mut tokens {
                token.span = Span::of_form(text, cursor, &token.text)
                    .ok_or_else(|| unplaced(token, sentence + 1, cursor))?;
                cursor = token.span.byte_end;
            }
            Ok(tokens)
        })
        .collect()
}

/// The token UDPipe emitted as `word`, its span not yet placed. A
/// negative id or head is a failure rather than a wrapped number.
fn token_of(word: Word) -> Result<Token> {
    let id = usize::try_from(word.id).map_err(|_| Error::ParseFailed {
        reason: None,
        cause: format!("invalid token id {} in sentence {}", word.id, word.sentence),
    })?;
    let head = usize::try_from(word.head).map_err(|_| Error::ParseFailed {
        reason: None,
        cause: format!(
            "invalid head {} for token {} in sentence {}",
            word.head, word.id, word.sentence
        ),
    })?;
    Ok(Token {
        id,
        span: Span::default(),
        text: word.form,
        lemma: word.lemma,
        is_punct: word.upos == "PUNCT",
        pos: word.upos,
        xpos: word.xpos,
        features: features_from_conllu(&word.feats),
        dep: word.deprel,
        head,
        deps: String::new(),
        misc: word.misc,
    })
}

/// The failure for a token whose form is not in the text at or after
/// `cursor`: reported rather than given a guessed span. UDPipe's tokenizer
/// copies forms from the text it was given, so this is a form it rewrote,
/// which the English model is not known to do.
fn unplaced(token: &Token, sentence: i32, cursor: usize) -> Error {
    Error::ParseFailed {
        reason: None,
        cause: format!(
            "token {} ({:?}) of sentence {sentence} is not in the parsed text at or after byte {cursor}, so it has no span",
            token.id, token.text
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn word(sentence: i32, id: i32, form: &str, upos: &str) -> Word {
        Word {
            sentence,
            id,
            form: form.to_string(),
            lemma: form.to_lowercase(),
            upos: upos.to_string(),
            xpos: "X".to_string(),
            feats: "Number=Sing".to_string(),
            head: 0,
            deprel: "root".to_string(),
            misc: String::new(),
        }
    }

    fn cause(result: Result<Vec<Vec<Token>>>) -> String {
        match result {
            Err(Error::ParseFailed {
                reason: None,
                cause,
            }) => cause,
            other => panic!("expected ParseFailed with no reason, got {other:?}"),
        }
    }

    /// Sentences come back in text order whatever order the words arrive
    /// in, and a form that repeats is placed after the one before it.
    #[test]
    fn words_become_sentences_of_placed_tokens() {
        let text = "Go on.  Go.";
        let sentences = sentences_of(
            text,
            [
                word(1, 1, "Go", "VERB"),
                word(1, 2, ".", "PUNCT"),
                word(0, 1, "Go", "VERB"),
                word(0, 2, "on", "ADV"),
                word(0, 3, ".", "PUNCT"),
            ],
        )
        .unwrap();
        let read: Vec<Vec<(usize, &str, Span, bool)>> = sentences
            .iter()
            .map(|s| {
                s.iter()
                    .map(|t| (t.id, t.text.as_str(), t.span, t.is_punct))
                    .collect()
            })
            .collect();
        assert_eq!(
            read,
            vec![
                vec![
                    (1, "Go", Span::new(0, 2), false),
                    (2, "on", Span::new(3, 5), false),
                    (3, ".", Span::new(5, 6), true),
                ],
                vec![
                    (1, "Go", Span::new(8, 10), false),
                    (2, ".", Span::new(10, 11), true),
                ],
            ]
        );
    }

    /// Each column lands in its own field. UDPipe gives no enhanced
    /// graph, and absence is spelled empty, as `Token::builder` spells it
    /// (EPR-0007, decision 2).
    #[test]
    fn columns_land_in_their_fields_and_deps_is_empty() {
        let mut only = word(0, 1, "Runs", "VERB");
        only.misc = "SpaceAfter=No".to_string();
        let token = sentences_of("Runs", [only]).unwrap().remove(0).remove(0);
        assert_eq!(
            (
                token.lemma.as_str(),
                token.pos.as_str(),
                token.xpos.as_str(),
                token.feat("Number"),
                token.head,
                token.dep.as_str(),
                token.misc.as_str(),
            ),
            (
                "runs",
                "VERB",
                "X",
                Some("Sing"),
                0,
                "root",
                "SpaceAfter=No"
            )
        );
        assert_eq!(token.deps, "");
    }

    #[test]
    fn a_negative_number_or_a_rewritten_form_fails() {
        assert_eq!(
            cause(sentences_of("a", [word(0, -1, "a", "X")])),
            "invalid token id -1 in sentence 0"
        );
        let mut headless = word(0, 1, "a", "X");
        headless.head = -1;
        assert_eq!(
            cause(sentences_of("a", [headless])),
            "invalid head -1 for token 1 in sentence 0"
        );
        assert_eq!(
            cause(sentences_of("a b", [word(0, 1, "b", "X")])),
            "token 1 (\"b\") of sentence 1 is not in the parsed text at or after byte 0, so it has no span"
        );
    }
}
