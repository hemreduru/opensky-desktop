//! Uses a throwaway Chrome profile or an ephemeral WebKit fixture in CI.
use opensky::{
    Permit, Target,
    computer::{Computer, Gesture, Step},
    platform::Native,
};
use std::time::{Duration, Instant};

fn find(title: &str) -> Target {
    let at = Instant::now();
    loop {
        if let Some(t) = Native
            .windows()
            .unwrap()
            .into_iter()
            .find(|t| t.title.starts_with(title))
        {
            return t;
        }
        assert!(
            at.elapsed() < Duration::from_secs(15),
            "expected browser state missing at stage {}",
            title.chars().last().unwrap()
        );
        std::thread::sleep(Duration::from_millis(300));
    }
}

#[test]
#[ignore = "only run on a disposable desktop"]
fn browser_controls() {
    let id = std::env::var("OPENSKY_BROWSER").unwrap();
    assert_eq!(uuid::Uuid::parse_str(&id).unwrap().to_string(), id);
    let at = Instant::now();
    let mut previous = None;
    for (n, action) in [
        Gesture::Click,
        Gesture::DoubleClick,
        Gesture::Scroll,
        Gesture::Key,
    ]
    .into_iter()
    .enumerate()
    {
        let t = find(&format!("{id}-{n}"));
        if let Some(prev) = previous.take() {
            assert!(Native.geometry(&prev).is_err(), "stale title accepted");
        }
        let b = Native.geometry(&t).expect("foreground browser");
        let png = Native.frame(&t).expect("browser frame");
        assert!(png.starts_with(b"\x89PNG") && png.len() > 500);
        #[cfg(windows)]
        if n == 0 {
            for _ in 0..8 {
                assert!(
                    Native
                        .frame(&t)
                        .expect("repeat capture")
                        .starts_with(b"\x89PNG")
                );
            }
            println!("Repeated Windows frame acquisition passed");
        }
        let step = Step {
            action,
            x: 500,
            y: 600,
            key: if n == 3 { "tab".into() } else { String::new() },
            text: String::new(),
            lines: if n == 2 { 2 } else { 0 },
            description: String::new(),
        };
        opensky::computer::unchanged(&png, &Native.frame(&t).expect("fresh frame"), &step)
            .expect("unchanged browser");
        Native
            .dispatch(&t, b, &step, &Permit::default())
            .expect("browser input");
        previous = Some(t);
        std::thread::sleep(Duration::from_millis(650));
        let _ = find(&format!("{id}-{}", n + 1));
        println!(
            "{action:?} verified in {} at {:?}",
            previous.as_ref().unwrap().app,
            at.elapsed()
        );
    }
}
