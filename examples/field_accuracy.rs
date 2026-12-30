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
//! With a `BASELINE`, given the same way, it prints how `PREDICTED` differs
//! from it instead.
//!
//!   cargo run --release --example field_accuracy -- TEXT GOLD.conllu PREDICTED [BASELINE]

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque};
use std::error::Error;
use std::fs;

use matra::domain::{self, Document, Format, Identity, Sentence, Span, Token};
use matra::nlp::NlpProvider;
use matra::{Engine, Input};

/// Fewer human-annotated cases than this and the row is marked `few`.
const FEW: usize = 50;
const RESAMPLES: usize = 1000;
const SEED: u64 = 20261229;

fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (text, gold, parses) = match args.as_slice() {
        [text, gold, parses @ ..] if matches!(parses.len(), 1 | 2) => (text, gold, parses),
        _ => return Err("usage: field_accuracy TEXT GOLD PREDICTED [BASELINE]".into()),
    };
    let text = fs::read_to_string(text)?;
    let gold = replay(&text, &fs::read_to_string(gold)?)?;
    let audit = |parse: &String| -> Result<Audit, Box<dyn Error>> {
        let documents = match parse.as_str() {
            "shipped" => analyze(&Engine::new()?, &text)?,
            path => replay(&text, &fs::read_to_string(path)?)?,
        };
        Ok(Audit::new(&gold, &documents))
    };
    let predicted = audit(&parses[0])?;
    match parses.get(1) {
        Some(baseline) => print!("{}", predicted.against(&audit(baseline)?)),
        None => print!("{}", predicted.report()),
    }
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
    let (id, head, lemma) = (number(id)?, number(head)?, or_empty(lemma));
    let token = Token::builder(id, form.into(), lemma, or_empty(pos), head, or_empty(dep))
        .xpos(or_empty(xpos))
        .feats(or_empty(feats))
        .misc(or_empty(misc))
        .is_punct(pos == "PUNCT")
        .build();
    Ok(Some(token))
}

impl NlpProvider for Replay {
    fn parse(&self, text: &str) -> domain::Result<Vec<Vec<Token>>> {
        let fail = |what: String, at: usize| {
            let cause = format!("{what} {:?}", &text[at..]);
            domain::Error::ParseFailed {
                reason: None,
                cause,
            }
        };
        let mut sentences = Vec::new();
        let mut cursor = 0;
        while !text[cursor..].trim().is_empty() {
            let next = self.0.borrow_mut().pop_front();
            let mut tokens = next.ok_or_else(|| fail("the file ends before".into(), cursor))?;
            for token in &mut tokens {
                let span = Span::of_form(text, cursor, &token.text);
                token.span =
                    span.ok_or_else(|| fail(format!("{:?} does not start", token.text), cursor))?;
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
    (Group::Rule, "matra's rule for modals against the tag MD"),
    (Group::Scorer, "By the CoNLL 2018 scorer's definitions"),
];

/// The features the CoNLL 2018 scorer keeps.
const UNIVERSAL: [&str; 21] = [
    "PronType", "NumType", "Poss", "Reflex", "Foreign", "Abbr", "Gender", "Animacy", "Number",
    "Case", "Definite", "Degree", "VerbForm", "Mood", "Tense", "Aspect", "Voice", "Evident",
    "Polarity", "Person", "Polite",
];

/// Marks a row that counts only the sentences both sides have.
const SAME_BOUNDARY: &str = " (same boundary)";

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
    let key = (group, field.to_string());
    facts.entry(key).or_default().push(fact);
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
        let (cue, head) = (at(n.cue_id), at(n.head_id));
        say("negations", format!("{cue} {} {head}", n.cue_lemma));
        say("negations (cue only)", cue);
    }
    for m in &s.modals {
        let (aux, head) = (at(m.aux_id), at(m.head_id));
        say("modals", format!("{aux} {} {head}", m.aux_lemma));
        say("modals (auxiliary only)", aux);
    }
    for c in &s.clausal_complements {
        let arc = format!("{} {} {}", at(c.verb_id), c.verb_lemma, at(c.ccomp_id));
        let subject = c.subject_id.map(at);
        let record = format!("{arc} {subject:?} {:?}", c.subject_lemma);
        let kind = match subject {
            Some(_) => "clausal_complements (with subject)",
            None => "clausal_complements (without subject)",
        };
        say(kind, record.clone());
        say("clausal_complements", record);
        say("clausal_complements (subject ignored)", arc);
    }
    for a in &s.root_adverbials {
        let adverb = at(a.adv_id);
        say("root_adverbials", format!("{adverb} {}", a.adv_lemma));
    }
    for h in &s.hearst_pairs {
        let [general, specific] = [&h.hypernym, &h.hyponym]
            .map(|x| (at(x.head_id), at(x.first_id), at(x.last_id), &x.head_lemma));
        let heads = format!("{:?} {} {}", h.pattern, general.0, specific.0);
        say("hearst_pairs (pattern and heads)", heads);
        let whole = format!("{:?} {general:?} {specific:?}", h.pattern);
        say("hearst_pairs", whole);
    }
    if let Some(m) = &s.root_mood {
        say("root_mood", format!("{} {}", at(m.root_id), m.mood));
    }
    // Facts about the sentence itself: only an equal boundary can match.
    for (field, value) in [
        ("tree_depth", Some(format!("{:?}", s.tree_depth))),
        ("word_count", Some(s.word_count.to_string())),
        ("passive", s.passive.then(String::new)),
    ] {
        let Some(value) = value else { continue };
        let fact = format!("{here} {value}");
        if shared.contains(&here) {
            say(&format!("{field}{SAME_BOUNDARY}"), fact.clone());
        }
        say(field, fact);
    }
    add(facts, Group::Scorer, "Sentences", here);
}

/// The numbers matra reports that no single place in the text carries.
fn numbers(document: &Document) -> [(&'static str, Option<f64>); 10] {
    let m = &document.metrics;
    let p = document.paragraphs().next().map(|p| &p.metrics);
    [
        ("total_words", Some(m.total_words as f64)),
        ("total_sentences", Some(m.total_sentences as f64)),
        ("mean_sentence_length", m.mean_sentence_length),
        ("sentence_length_std", m.sentence_length_std),
        ("vocabulary_ttr", m.vocabulary_ttr),
        ("nominalization_ratio", m.nominalization_ratio),
        ("passive_ratio", m.passive_ratio),
        ("readability_grade", p.and_then(|p| p.readability_grade)),
        ("lexical_density", p.and_then(|p| p.lexical_density)),
        ("compression_ratio", p.and_then(|p| p.compression_ratio)),
    ]
}

// --- Counting ------------------------------------------------------------

/// How many facts the human annotation states, the prediction states, and
/// both state.
type Counts = [usize; 3];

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
    [gold.len(), predicted.len(), matched]
}

/// One document's number: the human value and the predicted one.
type Pair = (Option<f64>, Option<f64>);

/// One parse against the human one, every count kept per document so
/// documents can be resampled.
struct Audit {
    documents: usize,
    fields: BTreeMap<Key, Vec<Counts>>,
    /// Name, and a pair per document.
    numbers: Vec<(&'static str, Vec<Pair>)>,
}

impl Audit {
    fn new(gold: &[Document], predicted: &[Document]) -> Self {
        assert_eq!(gold.len(), predicted.len(), "both sides read the same text");
        let documents = gold.len();
        let mut fields: BTreeMap<Key, Vec<Counts>> = BTreeMap::new();
        for (i, (g, p)) in gold.iter().zip(predicted).enumerate() {
            let places =
                |d: &Document| -> HashSet<_> { d.sentences().map(|s| place(s.span)).collect() };
            let shared = &places(g) & &places(p);
            let (mut g_facts, mut p_facts) = (facts(g, &shared), facts(p, &shared));

            // The rule check: the tag MD stands as the human side, and the
            // modals matra finds, on either parse, as the predicted one.
            let tagged = g.tokens().filter(|t| t.xpos == "MD").map(|t| place(t.span));
            let tagged: Vec<String> = tagged.collect();
            let found = (Group::Sentence, "modals (auxiliary only)".to_string());
            let modals = [&g_facts, &p_facts].map(|f| f.get(&found).cloned().unwrap_or_default());
            for (parse, modals) in ["human", "predicted"].into_iter().zip(modals) {
                let key = (Group::Rule, format!("modals on the {parse} parse"));
                g_facts.insert(key.clone(), tagged.clone());
                p_facts.insert(key, modals);
            }

            let keys: BTreeSet<_> = g_facts.keys().chain(p_facts.keys()).collect();
            for key in keys {
                let of = |facts: &Facts| facts.get(key).cloned().unwrap_or_default();
                let new = || vec![[0; 3]; documents];
                fields.entry(key.clone()).or_insert_with(new)[i] =
                    count(&of(&g_facts), &of(&p_facts));
            }
        }
        let [g, p] = [gold, predicted].map(|side| side.iter().map(numbers).collect::<Vec<_>>());
        let pairs = |n: usize| g.iter().zip(&p).map(|(g, p)| (g[n].1, p[n].1)).collect();
        let numbers = g.first().into_iter().flatten().enumerate();
        let numbers = numbers.map(|(n, &(name, _))| (name, pairs(n))).collect();
        Self {
            documents,
            fields,
            numbers,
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
                let [g, p, m] = sum(counts, &all(counts.len()));
                out += &format!(
                    "{field:<40} {g:>6} {p:>9} {m:>7} {:>6} {:>6} {:>6}  {}{}\n",
                    show(percent(m, p), 2),
                    show(percent(m, g), 2),
                    show(percent(2 * m, g + p), 2),
                    range(interval(&draws, |draw| f1(counts, draw)), 2),
                    if g < FEW { "  few" } else { "" }
                );
            }
        }
        out += &format!(
            "\n## Document numbers, the predicted value less the human one\n\n{:<22} {:>9} {:>8} {:>10} {:>8} {:>9}  95% interval of the mean size\n",
            "field", "documents", "one side", "human mean", "mean", "mean size"
        );
        for (name, pairs) in &self.numbers {
            let both: Vec<(f64, f64)> = pairs.iter().filter_map(|&(a, b)| a.zip(b)).collect();
            let one_side = pairs.iter().filter(|(a, b)| a.is_some() != b.is_some());
            out += &format!(
                "{name:<22} {:>9} {:>8} {:>10} {:>8} {:>9}  {}\n",
                both.len(),
                one_side.count(),
                show(mean(both.iter().map(|x| x.0)), 4),
                show(mean(both.iter().map(|(a, b)| b - a)), 4),
                show(size(pairs, &all(pairs.len())), 4),
                range(interval(&draws, |draw| size(pairs, draw)), 4),
            );
        }
        out
    }

    /// How this parse differs from `baseline`, both judged on the same
    /// documents: each draw scores the two on one set of documents and keeps
    /// the difference, so what the documents do to both cancels.
    ///
    /// Left out: the same-boundary rows, since each parse has its own
    /// sentences there, and the last two groups, which are checks.
    fn against(&self, baseline: &Audit) -> String {
        let draws = draws(self.documents);
        let mut out = format!("documents: {}\n", self.documents);
        for (group, title) in &GROUPS[..5] {
            out += &format!("\n## {title}, F1\n\n{COMPARED}");
            let keys: BTreeSet<_> = self.fields.keys().chain(baseline.fields.keys()).collect();
            let kept = |key: &&Key| key.0 == *group && !key.1.ends_with(SAME_BOUNDARY);
            for key in keys.into_iter().filter(kept) {
                let none = vec![[0; 3]; self.documents];
                let [old, new] = [baseline, self].map(|a| a.fields.get(key).unwrap_or(&none));
                let row = compared(&draws, |d| f1(old, d), |d| f1(new, d), 2, 1.0);
                let few = new.iter().map(|c| c[0]).sum::<usize>() < FEW;
                out += &format!("{:<40} {row}{}\n", key.1, if few { "  few" } else { "" });
            }
        }
        out += &format!("\n## Document numbers, mean size of the error\n\n{COMPARED}");
        for ((name, old), (_, new)) in baseline.numbers.iter().zip(&self.numbers) {
            let row = compared(&draws, |d| size(old, d), |d| size(new, d), 4, -1.0);
            out += &format!("{name:<40} {row}\n");
        }
        out
    }
}

const COMPARED: &str = "field                                    baseline candidate   change  verdict         95% interval of the change\n";

/// Two scores and their change. `good` is the sign of a change for the better.
fn compared(
    draws: &[Vec<usize>],
    old: impl Fn(&[usize]) -> Option<f64>,
    new: impl Fn(&[usize]) -> Option<f64>,
    digits: usize,
    good: f64,
) -> String {
    let change = |draw: &[usize]| Some(new(draw)? - old(draw)?);
    let whole = all(draws[0].len());
    let interval = interval(draws, change);
    let [old, new, change] = [old(&whole), new(&whole), change(&whole)].map(|x| show(x, digits));
    let (verdict, interval) = (verdict(interval, good), range(interval, digits));
    format!("{old:>8} {new:>9} {change:>8}  {verdict:<14}  {interval}")
}

fn verdict(interval: Option<(f64, f64)>, good: f64) -> &'static str {
    match interval {
        Some((low, high)) if low * good > 0.0 && high * good > 0.0 => "better",
        Some((low, high)) if low * good < 0.0 && high * good < 0.0 => "worse",
        _ => "not told apart",
    }
}

// --- Statistics over a draw, a list of documents that may repeat ----------

/// The draw that is every document once.
fn all(documents: usize) -> Vec<usize> {
    (0..documents).collect()
}

fn sum(counts: &[Counts], draw: &[usize]) -> Counts {
    [0, 1, 2].map(|k| draw.iter().map(|&d| counts[d][k]).sum())
}

fn f1(counts: &[Counts], draw: &[usize]) -> Option<f64> {
    let [gold, predicted, matched] = sum(counts, draw);
    percent(2 * matched, gold + predicted)
}

/// The mean size of the error, where both sides have the number.
fn size(pairs: &[Pair], draw: &[usize]) -> Option<f64> {
    let error = |&d: &usize| Some((pairs[d].1? - pairs[d].0?).abs());
    mean(draw.iter().filter_map(error))
}

fn percent(part: usize, whole: usize) -> Option<f64> {
    (whole > 0).then_some(100.0 * part as f64 / whole as f64)
}

fn mean(values: impl Iterator<Item = f64>) -> Option<f64> {
    let (sum, n) = values.fold((0.0, 0), |(sum, n), x| (sum + x, n + 1));
    (n > 0).then(|| sum / f64::from(n))
}

fn show(x: Option<f64>, digits: usize) -> String {
    x.map_or("-".to_string(), |x| format!("{x:.digits$}"))
}

fn range(interval: Option<(f64, f64)>, digits: usize) -> String {
    let Some((low, high)) = interval else {
        return "-".into();
    };
    format!("{low:.digits$} to {high:.digits$}")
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
        let of = audit.fields.get(&(group, field.to_string()));
        let [g, p, m] = of.map_or([0; 3], |counts| sum(counts, &all(counts.len())));
        (g, p, m)
    }

    const CANNOT: &str = "I I PRON 4 nsubj
        can can AUX 4 aux VerbForm=Fin MD
        not not PART 4 advmod Polarity=Neg
        go go VERB 0 root VerbForm=Inf";

    #[test]
    fn a_parse_against_itself_is_right_everywhere() {
        let audit = audit("I cannot go", CANNOT, CANNOT);
        for ((_, field), per_document) in &audit.fields {
            for [gold, predicted, matched] in per_document {
                assert_eq!((gold, gold), (predicted, matched), "{field}");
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
        assert_eq!(count(&facts("a a b"), &facts("a b b c")), [3, 4, 2]);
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

    /// Two documents of one word. The baseline has the first word's lemma
    /// right, the candidate both. A draw of the first document alone gives
    /// no change, of the second alone 100, of both 50.
    #[test]
    fn two_parsers_are_compared_on_the_same_documents() {
        let text = "Go\n\nStop";
        let gold = "Go go VERB 0 root\n\nStop stop VERB 0 root";
        let baseline = audit(text, gold, &gold.replace("stop", "halt"));
        let candidate = audit(text, gold, gold);
        let row = |report: String, field: &str| {
            let row = report
                .lines()
                .find(|l| l.starts_with(field))
                .unwrap()
                .to_string();
            row.split_whitespace().skip(1).collect::<Vec<_>>().join(" ")
        };
        let better = row(candidate.against(&baseline), "lemma ");
        assert_eq!(
            better,
            "50.00 100.00 50.00 not told apart 0.00 to 100.00 few"
        );
        let worse = row(baseline.against(&candidate), "lemma ");
        assert_eq!(
            worse,
            "100.00 50.00 -50.00 not told apart -100.00 to 0.00 few"
        );
    }

    /// Paired, a parser that is worse by the same amount in every document is
    /// shown worse however much the documents differ. Resampled apart, the
    /// two would overlap: the scores run from 0 to 100.
    #[test]
    fn what_the_documents_do_to_both_parsers_cancels() {
        let fields = |right: [usize; 2]| Audit {
            documents: 2,
            fields: [(
                (Group::Token, "pos".into()),
                right.map(|m| [100, 100, m]).to_vec(),
            )]
            .into(),
            numbers: vec![(
                "total_words",
                right.map(|m| (Some(100.0), Some(m as f64))).to_vec(),
            )],
        };
        let (old, new) = (fields([100, 2]), fields([99, 1]));
        let report = new.against(&old);
        assert!(
            report.contains("51.00     50.00    -1.00  worse           -1.00 to -1.00"),
            "{report}"
        );
        // The error of the number grows by one in every document.
        assert!(
            report.contains("49.0000   50.0000   1.0000  worse           1.0000 to 1.0000"),
            "{report}"
        );
        assert_eq!(old.against(&new).matches("better  ").count(), 2);
    }

    #[test]
    fn a_parser_against_itself_changes_by_exactly_zero() {
        let parse = || {
            audit(
                "I cannot go",
                CANNOT,
                &CANNOT.replace("4 advmod", "2 advmod"),
            )
        };
        let report = parse().against(&parse());
        let rows: Vec<&str> = report.lines().filter(|l| l.contains(" to ")).collect();
        assert!(rows.len() > 20, "{report}");
        for row in rows {
            assert!(
                row.contains("  0.00 to 0.00") || row.contains("  0.0000 to 0.0000"),
                "{row}"
            );
            assert!(!row.contains("better") && !row.contains("worse"), "{row}");
        }
    }

    #[test]
    fn a_verdict_needs_the_whole_interval_on_one_side() {
        assert_eq!(verdict(Some((0.1, 2.0)), 1.0), "better");
        assert_eq!(verdict(Some((-2.0, -0.1)), 1.0), "worse");
        assert_eq!(verdict(Some((0.1, 2.0)), -1.0), "worse");
        for apart in [Some((-0.1, 2.0)), Some((0.0, 2.0)), Some((0.0, 0.0)), None] {
            assert_eq!(verdict(apart, 1.0), "not told apart");
        }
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
