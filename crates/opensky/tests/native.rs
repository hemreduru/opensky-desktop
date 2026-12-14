//! Opt-in desktop test for disposable CI desktops. Requires an editor opened
//! by the harness on a randomly named fixture. Never selects a user document.
use opensky::{platform::Native, *};
use std::sync::Arc;
use std::time::{Duration, Instant};

#[test]
#[ignore = "needs an isolated interactive desktop"]
fn native_editor_pilot() {
    let id = std::env::var("OPENSKY_FIXTURE").expect("supply the fixture UUID");
    assert_eq!(uuid::Uuid::parse_str(&id).unwrap().to_string(), id);
    let at = Instant::now();
    let target = loop {
        if let Some(t) = Native
            .targets()
            .unwrap()
            .into_iter()
            .find(|t| t.title.contains(&id))
        {
            break t;
        }
        assert!(
            at.elapsed() < Duration::from_secs(30),
            "test editor unavailable"
        );
        std::thread::sleep(Duration::from_millis(450));
    };
    println!("Found {}", target.app);
    let guide = Session::new(Arc::new(Native), target.clone(), Mode::Guide);
    let initial = guide.observe().unwrap();
    assert_eq!(initial.view.text.trim(), id, "wrong window");
    let make = |o: &Observation, action: Action| Request {
        session: o.session.clone(),
        observation: o.observation.clone(),
        operation: uuid::Uuid::new_v4().to_string(),
        element: o.view.element.clone(),
        action,
    };
    assert_eq!(
        guide
            .run(&make(
                &initial,
                Action::TypeText {
                    text: "refuse".into()
                }
            ))
            .unwrap_err(),
        "read_only"
    );
    let marked = guide.run(&make(&initial, Action::Highlight)).unwrap();
    assert_eq!(marked.view, initial.view);
    let frame = guide.screenshot();
    match frame {
        Ok(bytes) => {
            assert!(bytes.starts_with(b"\x89PNG"));
            println!("Window capture returned a PNG of {} bytes.", bytes.len());
        }
        Err(err) => {
            println!("Capture not verified: {err}");
        }
    }
    guide.stop();
    use opensky::computer::{Computer, Gesture, Step};
    let subject = Native
        .windows()
        .unwrap()
        .into_iter()
        .find(|t| t.title.contains(&id))
        .expect("window discovery");
    let bounds = Native.geometry(&subject).unwrap();
    let png = Native.frame(&subject).expect("selected-window frame");
    assert!(png.starts_with(b"\x89PNG"));
    let step = Step {
        action: Gesture::Click,
        x: 500,
        y: 620,
        key: String::new(),
        text: String::new(),
        lines: 0,
        description: "Focus editor".into(),
    };
    let permit = Permit::default();
    Native
        .dispatch(&subject, bounds, &step, &permit)
        .expect("targeted click");
    permit.revoke();
    assert!(Native.dispatch(&subject, bounds, &step, &permit).is_err());
    println!(
        "App window capture and scoped click passed in {}",
        subject.app
    );
    let act = Session::new(Arc::new(Native), target, Mode::Act);
    let mut before = act.observe().unwrap();
    let mut expected = initial.view.text;
    let cases = [
        "\nHaftalık plan",
        "\n1. Tasarım",
        " ve gözden geçirme",
        "\n2. İkinci satır",
        "\n3. Test 123",
        "\nYeni satır\nBir sonraki satır",
        "\n€ 42",
        "\nTürkçe İ ı ğ ş ü ç ö",
        "\nFriday demo",
        "\nSon.",
    ];
    for text in cases {
        let req = make(
            &before,
            Action::TypeText {
                text: text.to_string(),
            },
        );
        before = act.run(&req).expect("append and verify");
        expected.push_str(text);
        let verify = make(&before, Action::Verify);
        before = act.run(&verify).unwrap();
        assert_eq!(before.view.text, expected);
        assert!(act.run(&req).is_err());
    }
    let late = make(
        &before,
        Action::TypeText {
            text: "refuse".into(),
        },
    );
    act.stop();
    assert!(act.run(&late).is_err());
    println!("10 of 10 text edits verified in {}", act.target.app);
}
