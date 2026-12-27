//! What an app gets that takes the crate as it comes, without its feature.
#![cfg(all(unix, not(feature = "claude-sign-in")))]

use futures_util::StreamExt;
use mentat::sign_in::{Step, Trouble, sign_in};
use mentat::{App, Provider, Tool};
use std::os::unix::fs::PermissionsExt;

#[tokio::test]
async fn a_sign_in_to_claude_is_not_started() {
    let root = tempfile::tempdir().unwrap();
    let started = root.path().join("started");
    let file = root.path().join("claude");
    std::fs::write(&file, format!("#!/bin/sh\ntouch '{}'\n", started.display())).unwrap();
    std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o755)).unwrap();
    let app = App::new("made-up", "Made Up", "1.0.0", root.path().join("app"));
    let claude = Tool::new(Provider::Claude, file, &app, Some("one"));
    let steps: Vec<Step> = sign_in(claude).collect().await;
    assert_eq!(steps, [Step::Failed(Trouble::NotOffered)]);
    assert!(!started.exists());
    assert!(!Provider::Claude.signs_in() && Provider::Codex.signs_in());
}
