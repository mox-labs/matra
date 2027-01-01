---
name: resilience-floor
description: >-
  Antifragile operational discipline for matra: size caps at the entry point, symlink rejection,
  atomic file writes, TOCTOU closure on hash-verified loads, catch_unwind panic boundaries at C/C++
  FFI, cycle-safety in graph walks. The Taleb principles applied. Use when adding or auditing I/O,
  external library boundaries, user-input handling, or failure modes, and with aces on every
  structural change. Not for: performance tuning with no failure mode in it.
---

# resilience-floor

The antifragile operational discipline for matra. This skill codifies the patterns that emerged from the resilience-floor work before 0.1.0.

ACES (`.claude/plugins/matra-dev/skills/aces/SKILL.md`) is the **structural** discipline (adaptability/composability/extensibility resisting stasis/drag/opacity). This skill is the **operational** discipline that complements it: when a process gets a hostile input, when a C library panics, when two processes race on the same file, the system survives loudly, not silently. ACES designs the system to evolve; resilience-floor designs it to fail well.

## When to invoke

- Adding a new I/O path.
- Wrapping a new external library boundary.
- Adding a hash-verified load.
- Adding a graph-walk algorithm.
- Adding a feature that touches user-controlled input.
- Auditing existing code for resilience gaps.

## The six disciplines

### 1. Size caps at the entry point, not deep in the call stack

Every cap and every metric minimum is a published constant in one module, `domain::limits` (`src/domain.rs`), defined once and read where it applies: `MAX_INPUT_BYTES`, `MAX_CONFIG_FILE_BYTES`, `MAX_DOWNLOAD_BYTES`, `MAX_TFIDF_SENTENCES`, `MAX_TEXTRANK_SENTENCES`, `MAX_CLUSTER_SENTENCES` (defined as TextRank's), `MAX_RAKE_TOKENS`, `MAX_YAKE_TOKENS`, `MAX_COMPRESSION_PARAGRAPH_BYTES`, `MIN_READABILITY_WORDS` and `MIN_COMPRESSION_WORDS`. It sits inside the domain so boundary rules 1 and 5 hold: `metrics/` and `extraction/` may import it. Each constant's doc carries the cost model behind its value. A new gate adds its constant there, never a local literal, and the value test in the domain tests pins it.

`MAX_INPUT_BYTES` (8 MiB) is checked in one place, `Engine::annotate`, the only route from text to the parser:

```rust
fn check_input_size(len: usize) -> domain::Result<()> {
    if len > MAX_INPUT_BYTES {
        return Err(domain::Error::InputTooLarge {
            limit: MAX_INPUT_BYTES,
            actual: len,
            what: "input",
        });
    }
    Ok(())
}
```

Called from `Engine::annotate` before decomposition, and again on the analysed text and on the blocks' texts together, since a reader that decodes can make more text than it was given. Because annotate is the unique path to `NlpProvider::parse`, the bound is a property of the pipeline rather than a per-entry-point restatement, and equivalence law L7 pins it in tests. Source adapters (`source/file.rs::read`) check file metadata size *before* reading into memory. Extractors with quadratic-class characteristics (TextRank) check their own cap from `domain::limits` (`MAX_TEXTRANK_SENTENCES`).

**Rule**: the gate lives at the unique choke point, checked before real work. Deep callers may trust the bound is already checked.

**Discriminator**: each `InputTooLarge` carries a `what: &'static str` so consumers can distinguish input-too-large at the apex from per-extractor caps:

| `what` value | Where it fires |
|---|---|
| `"input"` | `Engine::annotate` in `lib.rs` |
| `"file_read"` | `source/file.rs` before reading the file |
| `"tfidf"`, `"textrank"`, `"rake"`, `"yake"` | Per-method caps in `extraction/` |
| `"config_file_read"` | `config.rs` before reading the config file |
| `"parser_model_download"`, `"embedding_model_download"` | The two provisioners, on the bytes a download returns |
| `"clusters"` | `matra::clusters` in `lib.rs` before embedding, and the clustering in `extraction/semantic.rs` |

When adding a new gate, pick a distinct `what` discriminator and put its cap in `domain::limits`; the `limit` detail of its error is that constant.

### 2. Symlink rejection

`FileSource` and `DirectorySource` use `symlink_metadata` (non-traversing): `FileSource` rejects any path whose file type is a symlink, and `DirectorySource` leaves every symlink out of the listing it returns. This prevents path-redirection attacks: an attacker who controls a path passed to matra cannot redirect to an arbitrary file via a symlink.

The path can be replaced between a check and the open, so a file is opened through `open::checked` (`src/open.rs`), which asks the check about the path and again about the open file, and on Unix opens without following a symlink or waiting on a FIFO:

```rust
let file = open::checked(input, Links::Refuse, |metadata| check(metadata, input))?;
```

The configuration file goes through it with `Links::Follow`, since it is often a symlink into a dotfiles repository. Two things stay open: on Windows a symlink swapped in between the two checks is followed, and on every platform a symlink in place of a parent directory is.

When adding a new `Source` adapter that reads a file, use it too.

### 3. Atomic file writes via per-process temp + rename

`nlp/udpipe.rs::download_english` writes to `<dir>/.tmp.download.<pid>/`, then `std::fs::rename`s the file to its final path:

```rust
fn download_english(dir: &Path, final_path: &Path) -> domain::Result<()> {
    with_temp_subdir(dir, |tmp_dir| {
        let tmp_str = tmp_dir.to_str()...?;
        udpipe_rs::download_model("english-ewt", tmp_str)?;
        let tmp_file = tmp_dir.join(ENGLISH_MODEL_FILENAME);
        std::fs::rename(&tmp_file, final_path)?;
        Ok(())
    })
}
```

`std::fs::rename` is atomic on the same filesystem (POSIX `rename(2)`, Windows `MoveFileExW` with `MOVEFILE_REPLACE_EXISTING`). Concurrent processes calling the same operation cannot corrupt each other's files because each downloads to its own per-pid temp subdirectory and only the rename touches the final path.

When adding a new file-write path:

- Write to a per-process temp subdirectory.
- Rename to the final path as the last step.
- Use `Drop` (the `Cleanup` struct in `udpipe.rs`) to remove the temp on scope exit, even on panic.

### 4. TOCTOU closure on hash-verified loads

`nlp/udpipe.rs::read_and_verify` reads the file *once* into memory, hashes those bytes, and returns the same bytes for the loader:

```rust
fn read_and_verify(
    path: &Path, expected_size: u64, expected_hash: &str,
) -> domain::Result<Option<Vec<u8>>> {
    let meta = std::fs::metadata(path)?;
    if meta.len() != expected_size { return Ok(None); }
    let bytes = std::fs::read(path)?;
    let got = hex_encode(&Sha256::digest(&bytes));
    if got.eq_ignore_ascii_case(expected_hash) {
        Ok(Some(bytes))
    } else {
        Ok(None)
    }
}
```

The loader (`Udpipe::from_bytes`) uses the returned bytes directly. There is no second disk read between verify and load. An attacker with write access who swaps the file between verify and a hypothetical second read cannot affect the loaded model because no second read happens.

**Rule**: a hash-verify function must return the verified bytes, not just a boolean. Never re-read the disk after verify.

### 5. `catch_unwind` panic boundary at C/C++ FFI

`nlp/udpipe.rs::catch_parse_panic` wraps `Model::parse` (the C++ UDPipe call):

```rust
fn catch_parse_panic<F, T>(f: F) -> domain::Result<T>
where F: FnOnce() -> domain::Result<T> {
    use std::panic::{AssertUnwindSafe, catch_unwind};
    match catch_unwind(AssertUnwindSafe(f)) {
        Ok(result) => result,
        Err(payload) => {
            let message = payload.downcast_ref::<&'static str>()...;
            Err(Error::ParseFailed(format!("udpipe panicked: {message}")))
        }
    }
}
```

Without this wrapper, a panic inside `Model::parse` would abort the host process — interpreter death in Python, trap in WASM. The wrapper converts a C-side panic into `Err(ParseFailed(_))`, which the host can handle.

**Rule**: every C/C++/FFI boundary in matra is wrapped in `catch_unwind`. If the call site is async, use the synchronous variant inside the runtime.

### 6. Cycle-safety in graph walks

`Sentence.tree_depth` is computed at construction by a HashMap+visited-set walk with memoization:

```rust
fn tree_depth_of(tokens: &[Token]) -> Option<usize> {
    // For each token, walk to root via head chain.
    // Cycle detection: visited set inside each walk.
    // On a cycle, the sentence's depth is None.
    // ...
}
```

A cycle makes the depth `None`. The malformed parse surfaces as a value a reader must handle rather than silently truncating.

`Sentence::subtree` uses a HashSet visited set to prevent infinite loops in cyclic graphs.

**Rule**: every graph-walk algorithm on user-derived data (parse trees, dep graphs, etc.) has cycle detection. Magic numbers ("stop after 20 hops") are not cycle detection; they are covered-up bugs.

## The Taleb principles

From the antifragility lens:

1. **Single Points of Failure are bugs.** Find and fix; the UDPipe C boundary was an SPOF that the `catch_unwind` boundary fixed.
2. **Bounded inputs.** Unbounded input = unbounded resource use. The cap is a feature, not a limitation.
3. **Fail loud, not silent.** Cycles yield `None`; mismatched hashes refuse to load; oversized inputs error at the gate. Never silently truncate, downgrade, or proceed.
4. **Atomic over racy.** If two processes can race, use atomic operations (rename, CAS).
5. **Trust anchors are pinned, not configurable.** `ENGLISH_MODEL_SHA256` is a `const` in source, not an env var.

## When you add a new failure mode

Before merging the change, run the audit:

- Does the new code have an entry-point size check?
- Does it reject symlinks (if I/O)?
- Does it use atomic rename (if file-writing)?
- Does it return verified bytes (if hash-verifying)?
- Is it wrapped in `catch_unwind` (if FFI)?
- Does it detect cycles (if graph-walking)?

If any of these is "no" without an explicit reason, the change is incomplete.

## Add a regression test

Every fixed failure mode gets a regression test that the failure cannot recur without somebody noticing. The resilience-floor work before 0.1.0 shipped these:

- `parse_per_paragraph_*` — the prefix-match defect cannot recur.
- `tree_depth_*` — the magic-ceiling and silently-truncated-cycle cannot recur.
- `read_and_verify_returned_bytes_are_what_was_hashed` — the TOCTOU window cannot recur.
- `catch_parse_panic_converts_*_panic_to_parse_failed` — the panic-aborting-host cannot recur.


## What this skill won't tell you

- Specific panic-recovery patterns at runtime — case-by-case.
- Profiling for memory leaks — that's a separate tool (heaptrack, valgrind) and not covered here.
- Async failure modes — matra is synchronous; if/when async lands, this skill grows.
