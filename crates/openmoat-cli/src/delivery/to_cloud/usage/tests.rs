use std::fs;
use std::io::Write as _;

use super::*;

const SESSION: &str = "0d6a4f1e-5b7c-4c1a-9e2f-3a4b5c6d7e8f";

/// A Claude Code configuration directory with one transcript, and the
/// delivery directory its cache goes in.
fn setup() -> (tempfile::TempDir, PathBuf, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let claude = dir.path().join("claude").join("projects");
    let project = claude.join("-Users-someone-proj");
    fs::create_dir_all(&project).unwrap();
    let transcript = project.join(format!("{SESSION}{TRANSCRIPT_SUFFIX}"));
    fs::write(&transcript, "").unwrap();
    (dir, claude, transcript)
}

fn append(path: &Path, lines: &[String]) {
    let mut file = fs::OpenOptions::new().append(true).open(path).unwrap();
    for line in lines {
        writeln!(file, "{line}").unwrap();
    }
}

fn answer(id: &str, model: &str, input: u64, output: u64) -> String {
    format!(
        r#"{{"type":"assistant","message":{{"id":"{id}","model":"{model}","content":[{{"type":"text","text":"done"}}],"usage":{{"input_tokens":{input},"output_tokens":{output},"cache_read_input_tokens":7,"cache_creation_input_tokens":3}}}}}}"#
    )
}

fn model(name: &str) -> ModelName {
    ModelName::new(name).unwrap()
}

#[test]
fn each_answer_counts_once_per_model_and_the_totals_only_grow() {
    let (dir, claude, transcript) = setup();
    let delivery = dir.path().join("delivery");
    append(
        &transcript,
        &[
            answer("msg_1", "claude-sonnet-4-5", 10, 2),
            // The same answer's next content block repeats its usage.
            answer("msg_1", "claude-sonnet-4-5", 10, 2),
            answer("msg_2", "Claude-Haiku-4-5", 5, 1),
            // A synthetic answer names no model of the shape: left out.
            answer("msg_3", "<synthetic>", 0, 0),
        ],
    );
    let mut t = Transcripts::open(&delivery);
    let totals = t.totals(&claude, SESSION, 1);
    assert_eq!(
        totals.get(&model("claude-sonnet-4-5")),
        Some(&Totals {
            input: 13,
            output: 2,
            cached: 7,
            cache_write: 3
        })
    );
    assert_eq!(
        totals.get(&model("claude-haiku-4-5")).map(|t| t.output),
        Some(1)
    );
    assert_eq!(totals.len(), 2);
    t.save().unwrap();

    append(
        &transcript,
        &[answer("msg_4", "claude-sonnet-4-5", 100, 20)],
    );
    let mut again = Transcripts::open(&delivery);
    let grown = again.totals(&claude, SESSION, 2);
    assert_eq!(grown[&model("claude-sonnet-4-5")].input, 13 + 103);
    // Read again with nothing new: the same totals, not more.
    assert_eq!(again.totals(&claude, SESSION, 3), grown);
    again.save().unwrap();

    // A lost cache costs a full read and gives the same totals.
    fs::remove_file(delivery.join(CACHE_FILE)).unwrap();
    assert_eq!(
        Transcripts::open(&delivery).totals(&claude, SESSION, 4),
        grown
    );
}

#[test]
fn a_half_written_line_waits_for_its_end() {
    let (dir, claude, transcript) = setup();
    let line = answer("msg_1", "claude-sonnet-4-5", 10, 2);
    let (head, tail) = line.split_at(20);
    fs::write(&transcript, head).unwrap();
    let mut t = Transcripts::open(&dir.path().join("delivery"));
    assert!(t.totals(&claude, SESSION, 1).is_empty());
    fs::write(&transcript, format!("{head}{tail}\n")).unwrap();
    assert_eq!(
        t.totals(&claude, SESSION, 2)[&model("claude-sonnet-4-5")].output,
        2
    );
}

/// ADR-153's test: a prompt holding a token, a path and a host yields only
/// the model and the numbers, and none of it reaches the cache file.
#[test]
fn a_prompt_never_leaves_the_transcript() {
    let (dir, claude, transcript) = setup();
    let delivery = dir.path().join("delivery");
    let secret = format!("ghp{}{}", "_", "Z".repeat(36));
    let prompt = format!(
        r#"{{"type":"user","message":{{"role":"user","content":"push with {secret} to /Users/someone/x and evil.example"}}}}"#
    );
    append(
        &transcript,
        &[prompt, answer("msg_1", "claude-sonnet-4-5", 1, 1)],
    );
    let mut t = Transcripts::open(&delivery);
    let totals = t.totals(&claude, SESSION, 1);
    assert_eq!(totals.len(), 1);
    t.save().unwrap();
    let cache = fs::read_to_string(delivery.join(CACHE_FILE)).unwrap();
    for leaked in [
        secret.as_str(),
        "/Users/someone/x",
        "evil.example",
        "push with",
    ] {
        assert!(!cache.contains(leaked), "{leaked} in {cache}");
    }
}

#[test]
fn a_session_id_that_is_not_plain_reads_no_file() {
    let (dir, claude, _) = setup();
    let mut t = Transcripts::open(&dir.path().join("delivery"));
    assert!(t.totals(&claude, "../../etc/passwd", 1).is_empty());
    assert!(t.totals(&claude, "", 1).is_empty());
}

#[test]
fn a_cache_saved_before_cache_writes_were_counted_reads_the_transcript_again() {
    let (dir, claude, transcript) = setup();
    let delivery = dir.path().join("delivery");
    append(&transcript, &[answer("msg_1", "claude-sonnet-4-5", 10, 2)]);
    let mut t = Transcripts::open(&delivery);
    t.totals(&claude, SESSION, 1);
    t.save().unwrap();
    // The cache as a build without `cache_write` saved it.
    let path = delivery.join(CACHE_FILE);
    let saved = fs::read_to_string(&path).unwrap();
    let old = saved.replace(",\"cache_write\":3", "");
    assert_ne!(old, saved, "the field was saved: {saved}");
    fs::write(&path, old).unwrap();
    append(&transcript, &[answer("msg_2", "claude-sonnet-4-5", 5, 1)]);
    let totals = Transcripts::open(&delivery).totals(&claude, SESSION, 2);
    assert_eq!(
        totals.get(&model("claude-sonnet-4-5")),
        Some(&Totals {
            input: 21,
            output: 3,
            cached: 14,
            cache_write: 6
        }),
        "both answers, each once"
    );
}
