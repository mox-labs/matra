//! How often each field matra returns is right, for the Lab's field
//! accuracy record (`lab/field-accuracy/`).
//!
//! The same text goes through `Engine::analyze` twice: once with the parse
//! being judged, once with a treebank's human annotation, replayed from its
//! CoNLL-U file by [`Replay`]. Each `Document` becomes a list of facts, a
//! value at a place in the source, and the two lists are compared.
//!
//! `TEXT` holds one document per paragraph. `PREDICTED` is a CoNLL-U file
//! over the same text, or the word `shipped` for `Engine::new`'s parser.
//!
//!   cargo run --release --example field_accuracy -- TEXT GOLD.conllu PREDICTED

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque};
use std::error::Error;
use std::fs;

use matra::domain::{self, Document, Format, HearstSpan, Identity, Sentence, Span, Token};
use matra::nlp::NlpProvider;
use matra::{Engine, Input};

/// Fewer human-annotated cases than this and the row is marked `few`.
const FEW: usize = 50;
const RESAMPLES: usize = 1000;
const SEED: u64 = 20261229;

fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [text, gold, predicted] = args.as_slice() else {
        return Err("usage: field_accuracy TEXT GOLD.conllu PREDICTED.conllu|shipped".into());
    };
    let text = fs::read_to_string(text)?;
    let gold = replay(&text, &fs::read_to_string(gold)?)?;
    let predicted = if predicted == "shipped" {
        analyze(&Engine::new()?, &text)?
    } else {
        replay(&text, &fs::read_to_string(predicted)?)?
    };
    print!("{}", Audit::new(&gold, &predicted).report());
    Ok(())
}

// --- The two sides -------------------------------------------------------

/// A parser that hands back the sentences of a CoNLL-U file, in order, each
/// token placed where its form lies in the text.
struct Replay(RefCell<VecDeque<Vec<Token>>>);

impl Replay {
    fn new(conllu: &str) -> Result<Self, String> {
        let mut sentences = VecDeque::new();
        let mut tokens = Vec::new();
        for line in conllu.lines().chain([""]) {
            if line.is_empty() {
                if !tokens.is_empty() {
                    sentences.push_back(std::mem::take(&mut tokens));
                }
            } else if !line.starts_with('#') {
                tokens.extend(token(line)?);
            }
        }
        Ok(Self(RefCell::new(sentences)))
    }
}

/// One CoNLL-U line as a token not yet placed; `None` for an empty node,
/// which has no form in the text.
fn token(line: &str) -> Result<Option<Token>, String> {
    let columns: Vec<&str> = line.split('\t').collect();
    let [id, form, lemma, pos, xpos, feats, head, dep, _, misc] = columns[..] else {
        return Err(format!("not ten columns: {line:?}"));
    };
    if id.contains('.') {
        return Ok(None);
    }
    // A multiword range (`1-2`) fails here: its words have no place of their own.
    let number = |s: &str| s.parse().map_err(|_| format!("{s:?} in {line:?}"));
    let or_empty = |s: &str| if s == "_" { "" } else { s }.to_string();
    let lemma = if form == "_" {
        lemma.to_string()
    } else {
        or_empty(lemma)
    };
    let token = Token::builder(
        number(id)?,
        form.into(),
        lemma,
        or_empty(pos),
        number(head)?,
        or_empty(dep),
    )
    .xpos(or_empty(xpos))
    .feats(or_empty(feats))
    .misc(or_empty(misc))
    .is_punct(pos == "PUNCT")
    .build();
    Ok(Some(token))
}

impl NlpProvider for Replay {
    fn parse(&self, text: &str) -> domain::Result<Vec<Vec<Token>>> {
        let fail = |cause: String| domain::Error::ParseFailed {
            reason: None,
            cause,
        };
        let mut sentences = Vec::new();
        let mut cursor = 0;
        while !text[cursor..].trim().is_empty() {
            let mut tokens = self.0.borrow_mut().pop_front().ok_or_else(|| {
                fail(format!(
                    "the CoNLL-U file ends before {:?}",
                    &text[cursor..]
                ))
            })?;
            for token in &mut tokens {
                token.span = Span::of_form(text, cursor, &token.text).ok_or_else(|| {
                    fail(format!(
                        "{:?} does not start {:?}",
                        token.text,
                        &text[cursor..]
                    ))
                })?;
                cursor = token.span.byte_end;
            }
            sentences.push(tokens);
        }
        Ok(sentences)
    }

    fn identity(&self) -> Identity {
        Identity::new("replay", None, None, None)
    }
}

fn analyze(engine: &Engine, text: &str) -> domain::Result<Vec<Document>> {
    text.split("\n\n")
        .filter(|document| !document.trim().is_empty())
        .map(|document| engine.analyze(Input::text(document, Format::PlainText)))
        .collect()
}

fn replay(text: &str, conllu: &str) -> Result<Vec<Document>, Box<dyn Error>> {
    let parser = Replay::new(conllu)?;
    let expected = parser.0.borrow().len();
    let documents = analyze(&Engine::with_parser(parser), text)?;
    let used: usize = documents.iter().map(|d| d.sentences().count()).sum();
    if used != expected {
        return Err(format!("the text holds {used} of the file's {expected} sentences").into());
    }
    Ok(documents)
}

// --- Facts ---------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Group {
    Token,
    Sentence,
    Feature,
    Relation,
    Arc,
    Rule,
    Scorer,
}

const GROUPS: [(Group, &str); 7] = [
    (Group::Token, "Token fields"),
    (Group::Sentence, "Sentence fields"),
    (Group::Feature, "token.features, by name"),
    (Group::Relation, "token.dep, by relation"),
    (Group::Arc, "token.head and token.dep together, by relation"),
    (
        Group::Rule,
        "matra's rule for modals against the annotators' tag MD",
    ),
    (Group::Scorer, "By the CoNLL 2018 scorer's definitions"),
];

/// The features the CoNLL 2018 scorer keeps.
const UNIVERSAL: [&str; 21] = [
    "PronType", "NumType", "Poss", "Reflex", "Foreign", "Abbr", "Gender", "Animacy", "Number",
    "Case", "Definite", "Degree", "VerbForm", "Mood", "Tense", "Aspect", "Voice", "Evident",
    "Polarity", "Person", "Polite",
];

type Key = (Group, String);

/// Every fact one document states, each written as its place in the source
/// and its value, so two facts are the same fact when they are equal.
type Facts = BTreeMap<Key, Vec<String>>;

fn place(span: Span) -> String {
    format!("{}..{}", span.byte_start, span.byte_end)
}

/// `shared` holds the sentences both documents have, by place.
fn facts(document: &Document, shared: &HashSet<String>) -> Facts {
    let mut facts = Facts::new();
    for sentence in document.sentences() {
        token_facts(sentence, &mut facts);
        sentence_facts(sentence, shared, &mut facts);
    }
    facts
}

fn add(facts: &mut Facts, group: Group, field: &str, fact: String) {
    facts
        .entry((group, field.to_string()))
        .or_default()
        .push(fact);
}

/// The place of token `id`, or `root` for the head of the root.
fn at(sentence: &Sentence, id: usize) -> String {
    let token = sentence.tokens.iter().find(|t| t.id == id);
    token.map_or("root".to_string(), |t| place(t.span))
}

fn token_facts(sentence: &Sentence, facts: &mut Facts) {
    use Group::{Arc, Feature, Relation, Scorer, Token};
    for t in &sentence.tokens {
        let here = place(t.span);
        let head = at(sentence, t.head);
        let relation = t.dep.split(':').next().unwrap_or_default();
        let universal: Vec<_> = t
            .features
            .iter()
            .filter(|(name, _)| UNIVERSAL.contains(&name.as_str()))
            .collect();
        for (group, field, value) in [
            (Token, "span", String::new()),
            (Token, "pos", t.pos.clone()),
            (Token, "xpos", t.xpos.clone()),
            (Token, "lemma", t.lemma.clone()),
            (Token, "features", format!("{:?}", t.features)),
            (Token, "head", head.clone()),
            (Token, "dep", t.dep.clone()),
            (Token, "head and dep", format!("{head} {}", t.dep)),
            (Relation, &t.dep, String::new()),
            (Arc, &t.dep, head.clone()),
            (Scorer, "Tokens", String::new()),
            (Scorer, "UPOS", t.pos.clone()),
            (Scorer, "XPOS", t.xpos.clone()),
            (Scorer, "UFeats", format!("{universal:?}")),
            (Scorer, "Lemmas", t.lemma.clone()),
            (Scorer, "UAS", head.clone()),
            (Scorer, "LAS", format!("{head} {relation}")),
        ] {
            add(facts, group, field, format!("{here} {value}"));
        }
        if t.is_punct {
            add(facts, Token, "is_punct", here.clone());
        }
        for (name, value) in &t.features {
            add(facts, Feature, name, format!("{here} {value}"));
        }
    }
}

fn sentence_facts(s: &Sentence, shared: &HashSet<String>, facts: &mut Facts) {
    let here = place(s.span);
    let at = |id| at(s, id);
    let mut say = |field: &str, fact: String| add(facts, Group::Sentence, field, fact);

    say("span", here.clone());
    for n in &s.negations {
        let cue = at(n.cue_id);
        say(
            "negations",
            format!("{cue} {} {}", n.cue_lemma, at(n.head_id)),
        );
        say("negations (cue only)", cue);
    }
    for m in &s.modals {
        let aux = at(m.aux_id);
        say("modals", format!("{aux} {} {}", m.aux_lemma, at(m.head_id)));
        say("modals (auxiliary only)", aux);
    }
    for c in &s.clausal_complements {
        let arc = format!("{} {} {}", at(c.verb_id), c.verb_lemma, at(c.ccomp_id));
        let subject = c.subject_id.map(at);
        let record = format!("{arc} {subject:?} {:?}", c.subject_lemma);
        let kind = if subject.is_some() { "with" } else { "without" };
        say(
            &format!("clausal_complements ({kind} subject)"),
            record.clone(),
        );
        say("clausal_complements", record);
        say("clausal_complements (subject ignored)", arc);
    }
    for a in &s.root_adverbials {
        say(
            "root_adverbials",
            format!("{} {}", at(a.adv_id), a.adv_lemma),
        );
    }
    for h in &s.hearst_pairs {
        let heads = format!(
            "{:?} {} {}",
            h.pattern,
            at(h.hypernym.head_id),
            at(h.hyponym.head_id)
        );
        let whole =
            |x: &HearstSpan| format!("{} {} {}", at(x.first_id), at(x.last_id), x.head_lemma);
        say(
            "hearst_pairs",
            format!("{heads} {} {}", whole(&h.hypernym), whole(&h.hyponym)),
        );
        say("hearst_pairs (pattern and heads)", heads);
    }
    if let Some(m) = &s.root_mood {
        say("root_mood", format!("{} {}", at(m.root_id), m.mood));
    }
    // Facts about the sentence itself: only an equal boundary can match.
    let depth = format!("{here} {:?}", s.tree_depth);
    let words = format!("{here} {}", s.word_count);
    if shared.contains(&here) {
        say("tree_depth (same boundary)", depth.clone());
        say("word_count (same boundary)", words.clone());
        if s.passive {
            say("passive (same boundary)", here.clone());
        }
    }
    say("tree_depth", depth);
    say("word_count", words);
    if s.passive {
        say("passive", here.clone());
    }
    add(facts, Group::Scorer, "Sentences", here);
}

/// The numbers matra reports that no single place in the text carries.
fn numbers(document: &Document) -> Vec<(&'static str, Option<f64>)> {
    let m = &document.metrics;
    let p = document.paragraphs().next().map(|p| &p.metrics);
    vec![
        ("total_words", Some(m.total_words as f64)),
        ("total_sentences", Some(m.total_sentences as f64)),
        ("mean_sentence_length", m.mean_sentence_length),
        ("sentence_length_std", m.sentence_length_std),
        ("vocabulary_ttr", m.vocabulary_ttr),
        ("nominalization_ratio", m.nominalization_ratio),
        ("passive_ratio", m.passive_ratio),
        (
            "paragraph readability_grade",
            p.and_then(|p| p.readability_grade),
        ),
        (
            "paragraph lexical_density",
            p.and_then(|p| p.lexical_density),
        ),
        (
            "paragraph compression_ratio",
            p.and_then(|p| p.compression_ratio),
        ),
    ]
}

// --- Counting ------------------------------------------------------------

/// Facts in the human annotation, in the predicted one, and in both.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Counts {
    gold: usize,
    predicted: usize,
    matched: usize,
}

fn count(gold: &[String], predicted: &[String]) -> Counts {
    let mut unmatched: HashMap<&str, usize> = HashMap::new();
    for fact in gold {
        *unmatched.entry(fact).or_default() += 1;
    }
    let mut matched = 0;
    for fact in predicted {
        if let Some(left) = unmatched.get_mut(fact.as_str()).filter(|left| **left > 0) {
            *left -= 1;
            matched += 1;
        }
    }
    Counts {
        gold: gold.len(),
        predicted: predicted.len(),
        matched,
    }
}

/// One document's number: the human value and the predicted one.
type Pair = (Option<f64>, Option<f64>);

/// The comparison, every count kept per document so documents can be
/// resampled.
struct Audit {
    documents: usize,
    fields: BTreeMap<Key, Vec<Counts>>,
    /// Name, and a pair per document.
    numbers: Vec<(&'static str, Vec<Pair>)>,
}

impl Audit {
    fn new(gold: &[Document], predicted: &[Document]) -> Self {
        assert_eq!(gold.len(), predicted.len(), "both sides read the same text");
        let mut fields: BTreeMap<Key, Vec<Counts>> = BTreeMap::new();
        let mut all_numbers: Vec<(&str, Vec<Pair>)> = Vec::new();
        for (i, (g, p)) in gold.iter().zip(predicted).enumerate() {
            let places =
                |d: &Document| d.sentences().map(|s| place(s.span)).collect::<HashSet<_>>();
            let shared = &places(g) & &places(p);
            let (mut g_facts, mut p_facts) = (facts(g, &shared), facts(p, &shared));

            let tagged = g.tokens().filter(|t| t.xpos == "MD").map(|t| place(t.span));
            let tagged: Vec<String> = tagged.collect();
            let found = (Group::Sentence, "modals (auxiliary only)".to_string());
            for (name, side) in [
                ("on the human parse", &g_facts),
                ("on the predicted parse", &p_facts),
            ] {
                let modals = side.get(&found).cloned().unwrap_or_default();
                let key = (Group::Rule, format!("modals {name}"));
                fields
                    .entry(key)
                    .or_insert_with(|| vec![Counts::default(); gold.len()])[i] =
                    count(&tagged, &modals);
            }

            for key in g_facts
                .keys()
                .chain(p_facts.keys())
                .cloned()
                .collect::<BTreeSet<_>>()
            {
                let (a, b) = (g_facts.remove(&key), p_facts.remove(&key));
                fields
                    .entry(key)
                    .or_insert_with(|| vec![Counts::default(); gold.len()])[i] =
                    count(&a.unwrap_or_default(), &b.unwrap_or_default());
            }
            for (n, ((name, a), (_, b))) in numbers(g).into_iter().zip(numbers(p)).enumerate() {
                if i == 0 {
                    all_numbers.push((name, Vec::new()));
                }
                all_numbers[n].1.push((a, b));
            }
        }
        Self {
            documents: gold.len(),
            fields,
            numbers: all_numbers,
        }
    }

    fn report(&self) -> String {
        let draws = draws(self.documents);
        let mut out = format!("documents: {}\n", self.documents);
        for (group, title) in GROUPS {
            out += &format!(
                "\n## {title}\n\n{:<40} {:>6} {:>9} {:>7} {:>6} {:>6} {:>6}  95% interval\n",
                "field", "gold", "predicted", "matched", "P", "R", "F1"
            );
            for ((_, field), counts) in self.fields.iter().filter(|(key, _)| key.0 == group) {
                let total = |of: fn(&Counts) -> usize| counts.iter().map(of).sum::<usize>();
                let (g, p, m) = (
                    total(|c| c.gold),
                    total(|c| c.predicted),
                    total(|c| c.matched),
                );
                let interval = interval(&draws, |draw| {
                    let sum = |of: fn(&Counts) -> usize| draw.iter().map(|&d| of(&counts[d])).sum();
                    percent(sum(|c| 2 * c.matched), sum(|c| c.gold + c.predicted))
                });
                out += &format!(
                    "{field:<40} {g:>6} {p:>9} {m:>7} {:>6} {:>6} {:>6}  {}{}\n",
                    show(percent(m, p)),
                    show(percent(m, g)),
                    show(percent(2 * m, g + p)),
                    interval.map_or("-".to_string(), |(a, b)| format!("{a:.2} to {b:.2}")),
                    if g < FEW { "  few" } else { "" }
                );
            }
        }
        out += &format!(
            "\n## Document numbers, the predicted value less the human one\n\n{:<28} {:>9} {:>8} {:>10} {:>9} {:>9} {:>9} {:>9}  95% interval of the mean size\n",
            "field",
            "documents",
            "one side",
            "human mean",
            "equal %",
            "mean",
            "mean size",
            "90% under"
        );
        for (name, pairs) in &self.numbers {
            let error = |&(a, b): &Pair| Some(b? - a?);
            let errors: Vec<f64> = pairs.iter().filter_map(error).collect();
            let mut sizes: Vec<f64> = errors.iter().map(|e| e.abs()).collect();
            sizes.sort_by(f64::total_cmp);
            let one_side = pairs
                .iter()
                .filter(|(a, b)| a.is_some() != b.is_some())
                .count();
            let human: Vec<f64> = pairs
                .iter()
                .filter(|x| error(x).is_some())
                .filter_map(|x| x.0)
                .collect();
            let interval = interval(&draws, |draw| {
                mean(
                    &draw
                        .iter()
                        .filter_map(|&d| error(&pairs[d]))
                        .map(f64::abs)
                        .collect::<Vec<_>>(),
                )
            });
            let number = |x: Option<f64>| x.map_or("-".to_string(), |x| format!("{x:.4}"));
            out += &format!(
                "{name:<28} {:>9} {one_side:>8} {:>10} {:>9} {:>9} {:>9} {:>9}  {}\n",
                errors.len(),
                number(mean(&human)),
                show(percent(
                    sizes.iter().filter(|e| **e < 1e-9).count(),
                    sizes.len()
                )),
                number(mean(&errors)),
                number(mean(&sizes)),
                number(sizes.get(sizes.len() * 9 / 10).copied()),
                interval.map_or("-".to_string(), |(a, b)| format!("{a:.4} to {b:.4}")),
            );
        }
        out
    }
}

fn percent(part: usize, whole: usize) -> Option<f64> {
    (whole > 0).then(|| 100.0 * part as f64 / whole as f64)
}

fn show(x: Option<f64>) -> String {
    x.map_or("-".to_string(), |x| format!("{x:.2}"))
}

fn mean(values: &[f64]) -> Option<f64> {
    (!values.is_empty()).then(|| values.iter().sum::<f64>() / values.len() as f64)
}

/// `RESAMPLES` draws of `n` documents out of `n`, with replacement. The
/// numbers come from splitmix64, so the seed gives the same draws anywhere.
fn draws(n: usize) -> Vec<Vec<usize>> {
    let mut state = SEED;
    let mut next = || {
        state = state.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = state;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        ((z ^ (z >> 31)) % n as u64) as usize
    };
    (0..RESAMPLES)
        .map(|_| (0..n).map(|_| next()).collect())
        .collect()
}

/// The middle 95% of `statistic` over the draws where it is defined.
fn interval(
    draws: &[Vec<usize>],
    statistic: impl Fn(&[usize]) -> Option<f64>,
) -> Option<(f64, f64)> {
    let mut values: Vec<f64> = draws.iter().filter_map(|draw| statistic(draw)).collect();
    values.sort_by(f64::total_cmp);
    let last = values.len().checked_sub(1)?;
    let rank = |q: f64| values[(q * last as f64).round() as usize];
    Some((rank(0.025), rank(0.975)))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// CoNLL-U from `form lemma pos head dep` rows, sentences apart by a
    /// blank line. A sixth word is the features, a seventh the xpos.
    fn conllu(rows: &str) -> String {
        let mut id = 0;
        let mut out = String::new();
        for row in rows.lines().map(str::trim) {
            let words: Vec<&str> = row.split(' ').collect();
            id = if row.is_empty() { 0 } else { id + 1 };
            if let [form, lemma, pos, head, dep, rest @ ..] = words.as_slice() {
                let feats = rest.first().unwrap_or(&"_");
                let xpos = rest.get(1).unwrap_or(&"_");
                out +=
                    &format!("{id}\t{form}\t{lemma}\t{pos}\t{xpos}\t{feats}\t{head}\t{dep}\t_\t_");
            }
            out.push('\n');
        }
        out
    }

    fn audit(text: &str, gold: &str, predicted: &str) -> Audit {
        let side = |rows| replay(text, &conllu(rows)).unwrap();
        Audit::new(&side(gold), &side(predicted))
    }

    /// Gold, predicted and matched over all documents; zeros when neither
    /// side states the field.
    fn counts(audit: &Audit, group: Group, field: &str) -> (usize, usize, usize) {
        let of = audit
            .fields
            .get(&(group, field.to_string()))
            .cloned()
            .unwrap_or_default();
        of.iter().fold((0, 0, 0), |(g, p, m), c| {
            (g + c.gold, p + c.predicted, m + c.matched)
        })
    }

    const CANNOT: &str = "I I PRON 4 nsubj
        can can AUX 4 aux VerbForm=Fin MD
        not not PART 4 advmod Polarity=Neg
        go go VERB 0 root VerbForm=Inf";

    #[test]
    fn a_parse_against_itself_is_right_everywhere() {
        let audit = audit("I cannot go", CANNOT, CANNOT);
        for ((_, field), per_document) in &audit.fields {
            for c in per_document {
                assert_eq!((c.gold, c.gold), (c.predicted, c.matched), "{field}");
            }
        }
        assert_eq!(counts(&audit, Group::Sentence, "negations"), (1, 1, 1));
        assert_eq!(
            counts(&audit, Group::Rule, "modals on the human parse"),
            (1, 1, 1)
        );
    }

    /// "cannot" as one token: `I` and `go` still match, by place and by the
    /// place of their heads, though every id after `I` has moved.
    #[test]
    fn a_token_split_costs_only_the_tokens_it_touches() {
        let merged = "I I PRON 3 nsubj
            cannot cannot AUX 3 aux
            go go VERB 0 root VerbForm=Fin";
        let audit = audit("I cannot go", CANNOT, merged);
        for field in ["span", "pos", "lemma", "head", "dep", "head and dep"] {
            assert_eq!(counts(&audit, Group::Token, field), (4, 3, 2), "{field}");
        }
        // `I` agrees on having no features; `go` has another VerbForm.
        assert_eq!(counts(&audit, Group::Token, "features"), (4, 3, 1));
        assert_eq!(counts(&audit, Group::Feature, "VerbForm"), (2, 1, 0));
        assert_eq!(counts(&audit, Group::Sentence, "negations"), (1, 0, 0));
        assert_eq!(counts(&audit, Group::Sentence, "modals"), (1, 0, 0));
        assert_eq!(
            counts(&audit, Group::Rule, "modals on the predicted parse"),
            (1, 0, 0)
        );
        assert_eq!(counts(&audit, Group::Sentence, "span"), (1, 1, 1));
        // Three words, not four, and depth 1 on both sides.
        assert_eq!(
            counts(&audit, Group::Sentence, "word_count (same boundary)"),
            (1, 1, 0)
        );
        assert_eq!(
            counts(&audit, Group::Sentence, "tree_depth (same boundary)"),
            (1, 1, 1)
        );
        assert_eq!(
            audit.numbers[0],
            ("total_words", vec![(Some(4.0), Some(3.0))])
        );
    }

    /// Two sentences read as one: a fact held by its tokens still matches,
    /// and a fact about the sentence is counted on both sides and missed.
    #[test]
    fn a_moved_boundary_hides_nothing() {
        let two = "It it PRON 4 nsubj:pass
            was be AUX 4 aux:pass Mood=Ind
            not not PART 4 advmod
            seen see VERB 0 root

            We we PRON 2 nsubj
            left leave VERB 0 root Mood=Ind";
        let one = "It it PRON 4 nsubj:pass
            was be AUX 4 aux:pass Mood=Ind
            not not PART 4 advmod
            seen see VERB 0 root
            We we PRON 6 nsubj
            left leave VERB 4 parataxis Mood=Ind";
        let audit = audit("It was not seen We left", two, one);
        assert_eq!(counts(&audit, Group::Sentence, "span"), (2, 1, 0));
        assert_eq!(counts(&audit, Group::Sentence, "negations"), (1, 1, 1));
        assert_eq!(
            counts(&audit, Group::Sentence, "root_adverbials"),
            (1, 1, 1)
        );
        assert_eq!(counts(&audit, Group::Sentence, "root_mood"), (2, 1, 1));
        assert_eq!(counts(&audit, Group::Sentence, "passive"), (1, 1, 0));
        assert_eq!(
            counts(&audit, Group::Sentence, "passive (same boundary)"),
            (0, 0, 0)
        );
        assert_eq!(counts(&audit, Group::Sentence, "tree_depth"), (2, 1, 0));
        assert_eq!(counts(&audit, Group::Token, "head"), (6, 6, 5));
        assert_eq!(counts(&audit, Group::Relation, "root"), (2, 1, 1));
        // Lengths 4 and 2 against one of 6; one length has no deviation.
        assert_eq!(audit.numbers[2].1, [(Some(3.0), Some(6.0))]);
        assert_eq!(audit.numbers[3].1, [(Some(2f64.sqrt()), None)]);
    }

    /// The verb and its clause are right and the subject is not.
    #[test]
    fn a_complement_is_scored_with_and_without_its_subject() {
        let gold = "He he PRON 2 nsubj
            said say VERB 0 root
            she she PRON 4 nsubj
            left leave VERB 2 ccomp";
        let predicted = gold.replacen("nsubj", "obj", 1);
        let audit = audit("He said she left", gold, &predicted);
        let of = |field| counts(&audit, Group::Sentence, field);
        assert_eq!(of("clausal_complements"), (1, 1, 0));
        assert_eq!(of("clausal_complements (with subject)"), (1, 0, 0));
        assert_eq!(of("clausal_complements (without subject)"), (0, 1, 0));
        assert_eq!(of("clausal_complements (subject ignored)"), (1, 1, 1));
    }

    /// A subtype is part of matra's relation and not of the scorer's.
    #[test]
    fn the_scorers_relation_drops_the_subtype() {
        let gold = "Tom Tom PROPN 2 nmod:poss\ncat cat NOUN 0 root";
        let audit = audit("Tom cat", gold, &gold.replace("nmod:poss", "nmod"));
        assert_eq!(counts(&audit, Group::Token, "head and dep"), (2, 2, 1));
        assert_eq!(counts(&audit, Group::Scorer, "LAS"), (2, 2, 2));
    }

    #[test]
    fn a_repeated_fact_matches_once_per_copy() {
        let facts = |s: &str| s.split(' ').map(String::from).collect::<Vec<_>>();
        let expected = Counts {
            gold: 3,
            predicted: 4,
            matched: 2,
        };
        assert_eq!(count(&facts("a a b"), &facts("a b b c")), expected);
    }

    /// The documents are what is resampled: with one right and one wrong,
    /// a draw gives 0, 50 or 100, and the interval holds both ends.
    #[test]
    fn the_interval_comes_from_the_documents() {
        let draws = draws(2);
        assert_eq!(draws, super::draws(2));
        let right = [1, 0];
        let share = |draw: &[usize]| percent(draw.iter().map(|&d| right[d]).sum(), draw.len());
        assert_eq!(interval(&draws, share), Some((0.0, 100.0)));
        assert_eq!(interval(&draws, |_| Some(7.0)), Some((7.0, 7.0)));
        assert_eq!(interval(&draws, |_| None), None);
    }

    /// Documents end at a blank line, and the file is read across them.
    #[test]
    fn a_file_that_is_not_over_the_text_is_refused() {
        let rows = conllu("Go go VERB 0 root\n\nStop stop VERB 0 root");
        assert_eq!(replay("Go\n\nStop\n", &rows).unwrap().len(), 2);
        assert!(replay("Go", &rows).is_err());
        assert!(replay("Go\n\nStop\n\nNow", &rows).is_err());
        assert!(replay("Go\n\nHalt", &rows).is_err());
        assert!(Replay::new("1-2\tcannot\t_\t_\t_\t_\t_\t_\t_\t_\n").is_err());
    }
}
