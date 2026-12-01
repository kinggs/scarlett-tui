//! `--agent-brief` on the real binary: no device needed, exit 0, and the
//! checked-in brief on stdout byte for byte.

use std::process::Command;

#[test]
fn agent_brief_prints_the_brief_and_exits_zero_without_a_device() {
    let out = Command::new(env!("CARGO_BIN_EXE_scarlett-tui"))
        .arg("--agent-brief")
        .output()
        .expect("run scarlett-tui");
    assert!(out.status.success(), "exit status {:?}", out.status);
    assert!(
        out.stderr.is_empty(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let brief = include_str!("../docs/AGENT-BRIEF.md");
    assert_eq!(String::from_utf8_lossy(&out.stdout), brief);
}
