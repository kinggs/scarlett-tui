//! `--agent-brief` and `--json-doc` on the real binary: no device needed,
//! exit 0, nothing on stderr.

use std::process::Command;

fn run(flag: &str) -> String {
    let out = Command::new(env!("CARGO_BIN_EXE_scarlett-tui"))
        .arg(flag)
        .output()
        .expect("run scarlett-tui");
    assert!(out.status.success(), "{flag}: exit status {:?}", out.status);
    assert!(
        out.stderr.is_empty(),
        "{flag}: stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout).expect("UTF-8")
}

/// The checked-in brief around its marker line, then the generated section
/// in its place. The section's content is tested in `src/brief.rs`.
#[test]
fn agent_brief_prints_the_brief_with_its_tui_section() {
    let stdout = run("--agent-brief");
    let file = include_str!("../docs/AGENT-BRIEF.md");
    let (before, rest) = file.split_once("<!-- generated:").expect("marker");
    let after = &rest[rest.find('\n').expect("marker line") + 1..];
    assert!(stdout.starts_with(before), "text before the marker changed");
    assert!(stdout.ends_with(after), "text after the marker changed");
    let generated = &stdout[before.len()..stdout.len() - after.len()];
    for needed in ["`3 Device routing`", "`4 Matrix`", "Common tasks:"] {
        assert!(generated.contains(needed), "no {needed} in:\n{generated}");
    }
    assert!(!stdout.contains("<!--"), "marker printed");
}

#[test]
fn json_doc_prints_docs_json_md() {
    assert_eq!(run("--json-doc"), include_str!("../docs/JSON.md"));
}
