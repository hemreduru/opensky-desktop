use opensky::*;
use std::sync::{Arc, Barrier, Mutex};
use std::time::Instant;

struct Editor {
    view: Mutex<View>,
    calls: Mutex<Vec<Action>>,
    barrier: Option<Arc<Barrier>>,
    ignore_write: bool,
}
impl Default for Editor {
    fn default() -> Self {
        Self {
            view: Mutex::new(View {
                element: "input".into(),
                bounds: Bounds {
                    x: -150,
                    y: 2,
                    width: 320,
                    height: 280,
                },
                text: String::new(),
                active: true,
                editable: true,
            }),
            calls: Mutex::default(),
            barrier: None,
            ignore_write: false,
        }
    }
}
impl Driver for Editor {
    fn targets(&self) -> Result<Vec<Target>> {
        Ok(vec![Target {
            id: "test".into(),
            title: "test".into(),
            app: "test".into(),
        }])
    }
    fn inspect(&self, _: &Target) -> Result<View> {
        let view = self.view.lock().unwrap();
        if view.element.is_empty() {
            return Err("target_unavailable".into());
        }
        Ok(view.clone())
    }
    fn apply(&self, _: &Target, _: &View, action: &Action, permit: &Permit) -> Result<()> {
        if let Some(b) = &self.barrier {
            b.wait();
            b.wait();
        }
        permit.check()?;
        self.calls.lock().unwrap().push(action.clone());
        if let Action::TypeText { text } = action
            && !self.ignore_write
        {
            self.view.lock().unwrap().text += text;
        }
        Ok(())
    }
}
fn open(d: &Arc<Editor>, m: Mode) -> Session {
    Session::new(d.clone(), d.targets().unwrap().remove(0), m)
}
fn request(obs: &Observation, op: &str) -> Request {
    Request {
        session: obs.session.clone(),
        observation: obs.observation.clone(),
        element: obs.view.element.clone(),
        operation: op.into(),
        action: Action::TypeText {
            text: "Çalışma günü\n".into(),
        },
    }
}

#[test]
fn guide_cannot_mutate() {
    let d = Arc::new(Editor::default());
    let s = open(&d, Mode::Guide);
    let mut r = request(&s.observe().unwrap(), "1");
    for action in [
        r.action.clone(),
        Action::Scroll { lines: 1 },
        Action::Invoke,
    ] {
        r.action = action;
        assert_eq!(s.run(&r).unwrap_err(), "read_only");
    }
    r.action = Action::Highlight;
    s.run(&r).unwrap();
    assert!(d.calls.lock().unwrap().is_empty());
}
#[test]
fn scope_and_idempotency() {
    let d = Arc::new(Editor::default());
    let s = open(&d, Mode::Act);
    let r = request(&s.observe().unwrap(), "alpha");
    let other = open(&d, Mode::Act);
    assert_eq!(other.run(&r).unwrap_err(), "stale_session");
    let current = s.run(&r).unwrap();
    assert_eq!(current.view.text, "Çalışma günü\n");
    assert!(s.run(&r).is_err());
    let replay = request(&current, "alpha");
    assert!(s.run(&replay).is_err());
    let mut moved = request(&current, "two");
    moved.element = "other".into();
    assert!(s.run(&moved).is_err());
    s.stop();
    assert!(s.run(&request(&current, "late")).is_err());
    assert_eq!(d.calls.lock().unwrap().len(), 1);
}
#[test]
fn rejects_stale_observation_and_unknown_operations() {
    let d = Arc::new(Editor::default());
    let s = open(&d, Mode::Act);
    let r = request(&s.observe().unwrap(), "1");
    let obs = s.observe().unwrap();
    assert_eq!(s.run(&r).unwrap_err(), "stale_observation");
    let mut r = request(&obs, "2");
    let mut json = serde_json::to_value(&r).unwrap();
    json["tool"] = "delete".into();
    assert!(serde_json::from_value::<Request>(json).is_err());
    for a in [
        Action::TypeText { text: "\0".into() },
        Action::TypeText {
            text: "x".repeat(2001),
        },
        Action::Scroll { lines: i32::MIN },
    ] {
        r.action = a;
        assert!(s.run(&r).is_err());
    }
    assert!(d.calls.lock().unwrap().is_empty());
}
#[test]
fn uncertain_write_pauses_instead_of_retrying() {
    let d = Arc::new(Editor {
        ignore_write: true,
        ..Editor::default()
    });
    let s = open(&d, Mode::Act);
    let r = request(&s.observe().unwrap(), "1");
    assert_eq!(s.run(&r).unwrap_err(), "result_uncertain_do_not_retry");
    assert!(s.observe().is_err());
    assert!(s.run(&r).is_err());
    assert_eq!(d.calls.lock().unwrap().len(), 1);
}
#[test]
fn focus_change_or_replacement_invalidates_session() {
    for case in 0..50 {
        let d = Arc::new(Editor::default());
        let s = open(&d, Mode::Act);
        let r = request(&s.observe().unwrap(), "1");
        {
            let mut v = d.view.lock().unwrap();
            match case % 6 {
                0 => v.active = false,
                1 => v.element = "wrong".into(),
                2 => v.bounds.width = 0,
                3 => v.text = "someone typed".into(),
                4 => v.element.clear(),
                _ => v.bounds.x += 1,
            }
        }
        assert!(s.run(&r).is_err());
        assert!(s.observe().is_err());
        assert!(d.calls.lock().unwrap().is_empty());
    }
}
#[test]
fn stop_preempts_queued_work_without_waiting_for_driver() {
    let mut nanos = Vec::new();
    for _ in 0..100 {
        let b = Arc::new(Barrier::new(2));
        let d = Arc::new(Editor {
            barrier: Some(b.clone()),
            ..Editor::default()
        });
        let s = Arc::new(open(&d, Mode::Act));
        let r = request(&s.observe().unwrap(), "1");
        let w = s.clone();
        let in_flight = std::thread::spawn(move || w.run(&r));
        b.wait();
        let start = Instant::now();
        s.stop();
        nanos.push(start.elapsed().as_nanos());
        b.wait();
        assert_eq!(in_flight.join().unwrap().unwrap_err(), "stopped");
        assert!(d.calls.lock().unwrap().is_empty());
    }
    nanos.sort();
    println!(
        "100 synthetic cancellations. Gate only p95 = {} ns.",
        nanos[94]
    );
    assert!(nanos[94] < 100_000_000);
}
#[test]
fn high_dpi_geometry_preserves_negative_monitor_coordinates() {
    for scale in [1.0, 1.25, 1.5, 2.0] {
        let rect = Bounds {
            x: -1200,
            y: 20,
            width: 800,
            height: 480,
        }
        .physical(scale);
        assert!(rect.x < 0);
        assert_eq!(rect.width, (800.0 * scale) as u32);
    }
}
