//! Parse a raw text file through matra and write what it returns as
//! CoNLL-U, for the Lab's parser accuracy measurement
//! (`lab/parser-accuracy/`).
//!
//! Public surface only: `Engine::new`, `Input`, `Block` and `analyze`,
//! exactly as a caller runs matra. The parser and its model are whatever
//! `Engine::new` wires, so the score is the score of the shipped model as
//! matra runs it, not of UDPipe run some other way.
//!
//! matra parses each paragraph separately, so how the text is cut into
//! paragraphs is part of the measurement. `MODE` names the cut:
//!
//!   plain   the file as `Input::text(.., Format::PlainText)`: matra's own
//!           plain text reader, paragraphs at blank lines
//!   lines   every non-blank line its own paragraph (`Input::blocks`)
//!   whole   the whole file as one paragraph (`Input::blocks`), so the
//!           parser sees the file in one call
//!
//! Every column is written as matra holds it. Two things are not in matra's
//! tokens and so are not in the output: multiword token ranges (the UDPipe
//! binding returns words only) and the enhanced graph (written `_`). A run
//! of whitespace inside a form or a lemma would break a CoNLL-U line, so it
//! is written as one space, and the count of such rewrites is printed.
//!
//! On stdout, one `key: value` line each: the mode, the paragraph, sentence
//! and token counts, the rewrite count, the matra version and the parser's
//! identity from `provenance.parser`.
//!
//!   cargo run --example parse_to_conllu -- MODE INPUT.txt OUTPUT.conllu

use std::error::Error;
use std::fmt::Write as _;
use std::fs;

use matra::domain::{Document, Format, Token};
use matra::{Block, Engine, Input};

fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [mode, input, output] = args.as_slice() else {
        return Err(
            "usage: parse_to_conllu MODE INPUT.txt OUTPUT.conllu (MODE: plain, lines or whole)"
                .into(),
        );
    };
    let text = fs::read_to_string(input)?;
    let input = match mode.as_str() {
        "plain" => Input::text(text, Format::PlainText),
        "lines" => Input::blocks(
            text.lines()
                .map(str::trim)
                .filter(|line| !line.is_empty())
                .map(Block::paragraph)
                .collect::<Vec<_>>(),
        ),
        "whole" => Input::blocks([Block::paragraph(text.trim())]),
        other => return Err(format!("unknown mode {other:?}: plain, lines or whole").into()),
    };

    let engine = Engine::new()?;
    let doc = engine.analyze(input)?;
    let (conllu, rewrites) = conllu(&doc);
    fs::write(output, conllu)?;

    let parser = &doc.provenance.parser;
    let none = || "none".to_string();
    println!("mode: {mode}");
    println!("paragraphs: {}", doc.paragraphs().count());
    println!("sentences: {}", doc.sentences().count());
    println!("tokens: {}", doc.tokens().count());
    println!("whitespace_rewrites: {rewrites}");
    println!("matra: {}", doc.provenance.matra);
    println!("parser: {}", parser.name);
    println!("model: {}", parser.model.clone().unwrap_or_else(none));
    println!(
        "model_sha256: {}",
        parser.sha256.clone().unwrap_or_else(none)
    );
    Ok(())
}

/// The document as CoNLL-U, and how many form or lemma fields had a run of
/// whitespace rewritten to one space.
fn conllu(doc: &Document) -> (String, usize) {
    let mut out = String::new();
    let mut rewrites = 0;
    let mut sent_id = 0;
    for paragraph in doc.paragraphs() {
        for (index, sentence) in paragraph.sentences.iter().enumerate() {
            sent_id += 1;
            if index == 0 {
                out.push_str("# newpar\n");
            }
            let _ = writeln!(out, "# sent_id = {sent_id}");
            let _ = writeln!(out, "# text = {}", one_line(&sentence.text).0);
            for token in &sentence.tokens {
                out.push_str(&line(token, &mut rewrites));
            }
            out.push('\n');
        }
    }
    (out, rewrites)
}

/// One token's CoNLL-U line, ending in a newline.
fn line(token: &Token, rewrites: &mut usize) -> String {
    let (form, changed_form) = one_line(&token.text);
    let (lemma, changed_lemma) = one_line(&token.lemma);
    *rewrites += usize::from(changed_form) + usize::from(changed_lemma);
    let feats = token
        .features
        .iter()
        .map(|(k, v)| format!("{k}={v}"))
        .collect::<Vec<_>>()
        .join("|");
    let columns = [
        token.id.to_string(),
        form,
        lemma,
        token.pos.clone(),
        token.xpos.clone(),
        feats,
        token.head.to_string(),
        token.dep.clone(),
        token.deps.clone(),
        token.misc.clone(),
    ];
    let columns: Vec<String> = columns
        .into_iter()
        .map(|c| if c.is_empty() { "_".to_string() } else { c })
        .collect();
    format!("{}\n", columns.join("\t"))
}

/// `s` with every run of whitespace as one space, and whether that changed
/// anything other than a plain single space.
fn one_line(s: &str) -> (String, bool) {
    let joined = s.split_whitespace().collect::<Vec<_>>().join(" ");
    let changed = joined != s;
    (joined, changed)
}
