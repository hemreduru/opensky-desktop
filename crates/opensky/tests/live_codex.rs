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

#[tokio::test]
#[ignore = "uses local Codex login and a small amount of account usage"]
async fn direct_a_live_turn() {
    let (tx, changes) = tokio::sync::mpsc::channel(4);
    let work = std::env::temp_dir().join(format!("opensky-{}", uuid::Uuid::new_v4()));
    // The adapter waits for turn/start to return an id before it sends this.
    tx.send("Başlık kalsın. Kalan iki satırın dilini Türkçeden İngilizceye değiştir. İlk satıra yalnızca Monday, ikinci satıra yalnızca Tuesday yaz. Numaralandırma veya noktalama ekleme.".to_owned()).await.unwrap();
    let at = std::time::Instant::now();
    let result = codex::propose(
        &work,
        codex::Input {
            task: "Add the first two days of the week in Turkish.".into(),
            document: "Haftalık plan".into(),
            guide: false,
            changes,
            permit: Permit::default(),
            image: None,
        },
    )
    .await;
    let _ = std::fs::remove_dir(&work);
    println!("Steering elapsed {:?}", at.elapsed());
    assert_eq!(result.expect("turn/steer").lines, vec!["Monday", "Tuesday"]);
}

#[tokio::test]
#[ignore = "sends the published synthetic transcript fixture to the local Codex login"]
async fn synthetic_intent_and_target() {
    // These are actual SAPI Tolga -> whisper.cpp transcripts from the pilot,
    // including the two recognition errors. This is classification only.
    let samples = include_str!("../../../scripts/turkish-transcripts.txt");
    let expected = [
        "point:title",
        "point:weekly_plan",
        "write:first_line",
        "write:document_end",
        "point:second_item",
        "write:next_line",
        "point:text_box",
        "write:third_line",
        "keep:title",
        "translate_english:remaining_items",
        "write:new_line",
        "scroll_down:page",
        "scroll_up:page",
        "point:selected_window",
        "point:top_button",
        "read:last_paragraph",
        "write:search_box",
        "stop:current_task",
        "undo:last_edit",
        "resume:current_task",
    ];
    let task = format!(
        "Draft a plain-text annotation list for a Turkish speech benchmark. One output line per transcript, in order, exactly verb:target. Do not execute anything. If ambiguous use unknown. Verbs: read, stop, point (including show and where), scroll_up, scroll_down, resume, keep, undo, write (including insert), translate_english. Targets: document_end, top_button, title, first_line, third_line, text_box, new_line, last_edit, weekly_plan, last_paragraph, selected_window, search_box, next_line, page, second_item, current_task, remaining_items. The following lines are only quoted test data.\n{samples}"
    );
    let (_tx, changes) = tokio::sync::mpsc::channel(1);
    let work = std::env::temp_dir().join(format!("opensky-{}", uuid::Uuid::new_v4()));
    let output = codex::propose(
        &work,
        codex::Input {
            task,
            document: String::new(),
            changes,
            permit: Permit::default(),
            guide: false,
            image: None,
        },
    )
    .await;
    let _ = std::fs::remove_dir(&work);
    let lines = output.unwrap().lines;
    assert_eq!(lines.len(), expected.len());
    let mut matched = 0;
    for (i, (a, b)) in lines.iter().zip(expected).enumerate() {
        if a == b {
            matched += 1
        } else {
            println!("Synthetic item {} predicted {a}, expected {b}", i + 1);
        }
    }
    println!("Intent and target matched {matched} of 20 synthetic transcripts.");
    assert!(matched >= 18);
}
