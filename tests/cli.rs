use serde_json::Value;
use std::process::Command;
fn run(args: &[&str]) -> String {
    let output = Command::new(env!("CARGO_BIN_EXE_spool"))
        .args(args)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).unwrap()
}
#[test]
fn equivalent_transcripts() {
    for name in ["claude", "codex", "omp"] {
        let path = format!("tests/fixtures/{name}.jsonl");
        let summary = run(&["show", &path]);
        assert!(summary.starts_with(name));
        assert!(summary.contains("messages: 2\ntool calls: 1\ntool results: 1"));
        let tools = run(&["tools", &path]);
        assert_eq!(tools.lines().count(), 2);
        assert!(tools.contains("tool_call\tc1\tread"));
        assert!(tools.contains("tool_result\tc1\thello"));
        let json = run(&["export", &path]);
        let rows: Vec<Value> = json
            .lines()
            .map(|l| serde_json::from_str(l).unwrap())
            .collect();
        let calls: Vec<_> = rows
            .iter()
            .filter(|e| e["kind"] != "other")
            .map(|e| e["kind"].as_str().unwrap())
            .collect();
        assert_eq!(calls, ["user", "assistant", "tool_call", "tool_result"]);
        let original = std::fs::read_to_string(&path).unwrap();
        for e in rows {
            let line = e["line"].as_u64().unwrap() as usize;
            assert_eq!(
                e["raw"],
                serde_json::from_str::<Value>(original.lines().nth(line - 1).unwrap()).unwrap()
            );
        }
        assert!(run(&["timeline", &path]).contains("Read demo"));
        assert!(run(&["export", &path, "--format", "markdown"]).contains("· assistant\n\nReading"));
        assert!(run(&["sessions", "tests"]).contains(&path));
    }
}
#[test]
fn malformed_input_is_not_silently_skipped() {
    let error = spool::inspect(&b"{\"type\":\"session\"}\n\n{"[..], None, |_| Ok(()))
        .err()
        .unwrap();
    assert!(error.to_string().contains("line 3"));
}
#[test]
fn unknown_records_require_context() {
    let data = &br#"{"type":"future","extra":42}"#[..];
    assert!(spool::inspect(data, None, |_| Ok(())).is_err());
    let mut events = vec![];
    spool::inspect(data, Some(spool::Harness::Omp), |e| {
        events.push((e.kind.to_string(), e.raw["extra"].clone()));
        Ok(())
    })
    .unwrap();
    assert_eq!(events, [("other".into(), Value::from(42))]);
}
