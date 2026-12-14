//! Reviewed one-step control for ordinary application windows.
//! Separate from editor tools: each capture and input is explicitly requested.
use crate::{Bounds, Permit, Result, Target};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Gesture {
    Point,
    Click,
    DoubleClick,
    Scroll,
    Type,
    Key,
    Done,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Step {
    pub action: Gesture,
    pub x: u16,
    pub y: u16,
    pub text: String,
    pub key: String,
    pub lines: i32,
    pub description: String,
}
impl Step {
    pub fn check(&self) -> Result<()> {
        if self.x > 1000
            || self.y > 1000
            || self.description.len() > 1024
            || self.text.chars().count() > 500
            || self.text.chars().any(|c| c.is_control())
        {
            return Err("invalid_action".into());
        }
        let allowed = match self.action {
            Gesture::Key => matches!(
                self.key.as_str(),
                "enter"
                    | "tab"
                    | "escape"
                    | "left"
                    | "right"
                    | "up"
                    | "down"
                    | "home"
                    | "end"
                    | "page_up"
                    | "page_down"
                    | "find"
                    | "location"
                    | "select_all"
            ),
            Gesture::Type => !self.text.trim().is_empty(),
            Gesture::Scroll => self.lines != 0 && self.lines.unsigned_abs() <= 12,
            _ => true,
        };
        if !allowed
            || self.action != Gesture::Key && !self.key.is_empty()
            || self.action != Gesture::Type && !self.text.is_empty()
            || self.action != Gesture::Scroll && self.lines != 0
        {
            return Err("invalid_action".into());
        }
        Ok(())
    }
    pub fn point(&self, b: Bounds) -> Result<(i32, i32)> {
        self.check()?;
        if b.width < 2 || b.height < 2 || b.width > 32768 || b.height > 32768 {
            return Err("invalid_bounds".into());
        }
        let x =
            b.x.checked_add(((b.width - 1) * self.x as u32 / 1000) as i32)
                .ok_or("invalid_bounds")?;
        let y =
            b.y.checked_add(((b.height - 1) * self.y as u32 / 1000) as i32)
                .ok_or("invalid_bounds")?;
        Ok((x, y))
    }
}
pub trait Computer: Send + Sync {
    fn windows(&self) -> Result<Vec<Target>>;
    fn geometry(&self, t: &Target) -> Result<Bounds>;
    fn frame(&self, t: &Target) -> Result<Vec<u8>>;
    fn dispatch(&self, t: &Target, b: Bounds, step: &Step, permit: &Permit) -> Result<()>;
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn points_stay_inside_even_on_left_display() {
        let mut step = Step {
            action: Gesture::Click,
            x: 0,
            y: 0,
            text: String::new(),
            key: String::new(),
            lines: 0,
            description: String::new(),
        };
        for scale in [1.0, 1.25, 1.5, 2.0] {
            let b = Bounds {
                x: -1056,
                y: 80,
                width: 900,
                height: 600,
            }
            .physical(scale);
            for position in 0..=1000 {
                step.x = position;
                step.y = 1000 - position;
                let (x, y) = step.point(b).unwrap();
                assert!((b.x..b.x + b.width as i32).contains(&x));
                assert!((b.y..b.y + b.height as i32).contains(&y));
            }
        }
        step.x = 1001;
        assert!(step.check().is_err());
        step.x = 500;
        step.action = Gesture::Key;
        step.key = "arbitrary".into();
        assert!(step.check().is_err());
        step.action = Gesture::Type;
        step.key.clear();
        step.text = "hello\n".into();
        assert!(step.check().is_err());
    }
}
