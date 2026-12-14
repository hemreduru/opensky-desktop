use opensky::{Permit, codex};
#[tokio::test]
#[ignore = "uses the local Codex login and a small amount of account usage"]
async fn append_one_line() {
    let (_tx, changes) = tokio::sync::mpsc::channel(4);
    let work = std::env::temp_dir().join(format!("opensky-{}", uuid::Uuid::new_v4()));
    let output = codex::propose(
        &work,
        codex::Input {
            task: "Append exactly one line containing only the word Merhaba".into(),
            document: "Test\n".into(),
            image: None,
            guide: false,
            changes,
            permit: Permit::default(),
        },
    )
    .await;
    let _ = std::fs::remove_dir(&work);
    let output = output.expect("live proposal");
    assert_eq!(output.lines, vec!["Merhaba"]);
}
