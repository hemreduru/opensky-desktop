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

#[tokio::test]
#[ignore = "uses the local Codex login and a small amount of account usage"]
async fn visual_guide_cannot_click() {
    use base64::{Engine, engine::general_purpose::STANDARD};
    let (_tx, changes) = tokio::sync::mpsc::channel(4);
    let work = std::env::temp_dir().join(format!("opensky-{}", uuid::Uuid::new_v4()));
    let data = STANDARD.encode(include_bytes!("../../../desktop/icons/icon.png"));
    let result = codex::visual(
        &work,
        codex::Input {
            task: "Point at the small blue circle on this icon. Use action point.".into(),
            document: "".into(),
            image: Some(format!("data:image/png;base64,{data}")),
            guide: true,
            changes,
            permit: Permit::default(),
        },
    )
    .await;
    let _ = std::fs::remove_dir(&work);
    let step = result.expect("live visual proposal");
    println!("Blue circle center normalized: {},{}", step.x, step.y);
    assert_eq!(step.action, opensky::computer::Gesture::Point);
    assert!(step.x.abs_diff(707) < 70 && step.y.abs_diff(664) < 70);
}
