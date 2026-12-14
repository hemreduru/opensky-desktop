use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, Ordering},
};
use std::time::{Duration, Instant};
use uuid::Uuid;

pub type Result<T> = std::result::Result<T, String>;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Target {
    pub id: String,
    pub app: String,
    pub title: String,
}
#[derive(Debug, Clone, Copy, Serialize, Deserialize, Default, PartialEq, Eq)]
pub struct Bounds {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}
impl Bounds {
    pub fn physical(self, scale: f64) -> Self {
        Self {
            x: (self.x as f64 * scale).round() as i32,
            y: (self.y as f64 * scale).round() as i32,
            width: (self.width as f64 * scale).round() as u32,
            height: (self.height as f64 * scale).round() as u32,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct View {
    pub element: String,
    pub bounds: Bounds,
    pub text: String,
    pub active: bool,
    pub editable: bool,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    Guide,
    Act,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "tool", rename_all = "snake_case", deny_unknown_fields)]
pub enum Action {
    Highlight,
    Invoke,
    TypeText { text: String },
    Scroll { lines: i32 },
    Verify,
}

impl Action {
    fn check(&self, mode: Mode, view: &View) -> Result<()> {
        if matches!(self, Self::Highlight | Self::Verify) {
            return Ok(());
        }
        if mode != Mode::Act || !view.editable {
            return Err("read_only".into());
        }
        match self {
            Self::TypeText { text }
                if text.is_empty()
                    || text.chars().count() > 2000
                    || text
                        .chars()
                        .any(|c| c.is_control() && c != '\n' && c != '\t') =>
            {
                Err("invalid_text".into())
            }
            Self::Scroll { lines } if *lines == 0 || lines.unsigned_abs() > 20 => {
                Err("invalid_scroll".into())
            }
            _ => Ok(()),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Observation {
    pub session: String,
    pub observation: String,
    pub mode: Mode,
    #[serde(flatten)]
    pub view: View,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Request {
    pub session: String,
    pub observation: String,
    pub element: String,
    pub operation: String,
    #[serde(flatten)]
    pub action: Action,
}

/// A cancelled permit is never reopened. Resume obtains a fresh Session.
#[derive(Clone, Default)]
pub struct Permit(Arc<AtomicBool>);
impl Permit {
    pub fn check(&self) -> Result<()> {
        if self.0.load(Ordering::SeqCst) {
            Err("stopped".into())
        } else {
            Ok(())
        }
    }
    pub fn revoke(&self) {
        self.0.store(true, Ordering::SeqCst);
    }
}

pub trait Driver: Send + Sync {
    fn targets(&self) -> Result<Vec<Target>>;
    fn inspect(&self, target: &Target) -> Result<View>;
    /// Always address this specific element, never global keyboard focus.
    /// Check the permit again immediately before native dispatch.
    fn apply(&self, target: &Target, view: &View, action: &Action, permit: &Permit) -> Result<()>;
    fn screenshot(&self, _target: &Target) -> Result<Vec<u8>> {
        Err("capture_unavailable".into())
    }
}

#[derive(Default)]
struct Ledger {
    observed: Option<(String, View, Instant)>,
    sent: HashSet<String>,
}

pub struct Session {
    pub id: String,
    pub target: Target,
    pub mode: Mode,
    pub permit: Permit,
    driver: Arc<dyn Driver>,
    ledger: Mutex<Ledger>,
}

impl Session {
    pub fn new(driver: Arc<dyn Driver>, target: Target, mode: Mode) -> Self {
        Self {
            id: Uuid::new_v4().to_string(),
            target,
            mode,
            permit: Permit::default(),
            driver,
            ledger: Mutex::default(),
        }
    }

    pub fn stop(&self) {
        self.permit.revoke();
    }

    fn checked_view(&self) -> Result<View> {
        self.permit.check()?;
        let view = self
            .driver
            .inspect(&self.target)
            .inspect_err(|_| self.stop())?;
        if !view.active
            || view.element.is_empty()
            || view.bounds.width == 0
            || view.bounds.height == 0
        {
            self.stop();
            return Err("target_inactive".into());
        }
        if view.text.len() > 65536 {
            self.stop();
            return Err("document_too_large".into());
        }
        self.permit.check()?;
        Ok(view)
    }

    fn record(&self, ledger: &mut Ledger, view: View) -> Observation {
        let observation = Uuid::new_v4().to_string();
        ledger.observed = Some((observation.clone(), view.clone(), Instant::now()));
        Observation {
            session: self.id.clone(),
            observation,
            mode: self.mode,
            view,
        }
    }

    pub fn observe(&self) -> Result<Observation> {
        let mut ledger = self.ledger.lock().map_err(|_| "session_error")?;
        let view = self.checked_view()?;
        Ok(self.record(&mut ledger, view))
    }

    pub fn screenshot(&self) -> Result<Vec<u8>> {
        let _lock = self.ledger.lock().map_err(|_| "session_error")?;
        let before = self.checked_view()?;
        let image = self.driver.screenshot(&self.target)?;
        if self.checked_view()? != before {
            return Err("stale_frame".into());
        }
        Ok(image)
    }

    pub fn run(&self, req: &Request) -> Result<Observation> {
        self.permit.check()?;
        if req.session != self.id {
            return Err("stale_session".into());
        }
        let mut ledger = self.ledger.lock().map_err(|_| "session_error")?;
        if req.operation.is_empty()
            || req.operation.len() > 100
            || ledger.sent.contains(&req.operation)
        {
            return Err("invalid_or_duplicate_operation".into());
        }
        if ledger.sent.len() >= 200 {
            self.stop();
            return Err("action_limit".into());
        }
        let (id, previous, at) = ledger.observed.as_ref().ok_or("observe_first")?;
        if req.observation != *id
            || req.element != previous.element
            || at.elapsed() > Duration::from_secs(30)
        {
            return Err("stale_observation".into());
        }
        let current = self.checked_view()?;
        if current != *previous {
            self.stop();
            return Err("target_changed".into());
        }
        req.action.check(self.mode, &current)?;
        ledger.sent.insert(req.operation.clone());
        ledger.observed = None;
        if matches!(req.action, Action::Highlight | Action::Verify) {
            return Ok(self.record(&mut ledger, current));
        }
        self.permit.check()?;
        self.driver
            .apply(&self.target, &current, &req.action, &self.permit)
            .inspect_err(|_| self.stop())?;
        let after = self.checked_view()?;
        let expected = match &req.action {
            Action::TypeText { text } => current.text.clone() + text,
            _ => current.text,
        };
        if after.element != current.element || after.text != expected {
            self.stop();
            return Err("result_uncertain_do_not_retry".into());
        }
        Ok(self.record(&mut ledger, after))
    }
}
