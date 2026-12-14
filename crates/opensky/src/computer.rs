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

/// Check the image again immediately before dispatch. Compare the selected
/// control and a sparse grid covering the whole window. Small changes from
/// animated carets are tolerated. This cannot prove semantic equivalence.
pub fn unchanged(before: &[u8], after: &[u8], step: &Step) -> Result<()> {
    fn decode(bytes: &[u8]) -> Result<(png::OutputInfo, Vec<u8>)> {
        let mut decoder = png::Decoder::new(std::io::Cursor::new(bytes));
        decoder.set_transformations(png::Transformations::normalize_to_color8());
        let mut reader = decoder.read_info().map_err(|_| "bad_frame")?;
        let size = reader
            .output_buffer_size()
            .filter(|v| *v <= 64_000_000)
            .ok_or("window_too_large")?;
        let mut frame = vec![0; size];
        let info = reader.next_frame(&mut frame).map_err(|_| "bad_frame")?;
        Ok((info, frame))
    }
    let (a, img) = decode(before)?;
    let (b, new) = decode(after)?;
    if a.width != b.width
        || a.height != b.height
        || a.color_type != b.color_type
        || a.line_size != b.line_size
    {
        return Err("stale_frame".into());
    }
    let channels = a.color_type.samples();
    if channels < 3 {
        return Err("bad_frame".into());
    }
    let change = |x: usize, y: usize| {
        let p = y * a.line_size + x * channels;
        (0..3).any(|c| img[p + c].abs_diff(new[p + c]) > 35)
    };
    let (w, h) = (a.width as usize, a.height as usize);
    let mut total = 0;
    let mut changed = 0;
    for y in (0..h).step_by(7) {
        for x in (0..w).step_by(7) {
            total += 1;
            changed += usize::from(change(x, y));
        }
    }
    if changed * 100 > total * 2 {
        return Err("stale_frame".into());
    }
    if matches!(
        step.action,
        Gesture::Click | Gesture::DoubleClick | Gesture::Scroll
    ) {
        let (x, y) = step.point(Bounds {
            x: 0,
            y: 0,
            width: a.width,
            height: a.height,
        })?;
        let (x, y) = (x as usize, y as usize);
        let mut pixels = 0;
        for row in y.saturating_sub(24)..(y + 25).min(h) {
            for col in x.saturating_sub(24)..(x + 25).min(w) {
                pixels += usize::from(change(col, row));
            }
        }
        if pixels > 40 {
            return Err("stale_frame".into());
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_changed_image_under_click() {
        fn frame(patch: u8) -> Vec<u8> {
            let mut data = vec![0; 300 * 300 * 3];
            for y in 145..155 {
                data[(300 * y + 145) * 3..(300 * y + 155) * 3].fill(patch);
            }
            let mut png = Vec::new();
            let mut enc = png::Encoder::new(&mut png, 300, 300);
            enc.set_color(png::ColorType::Rgb);
            enc.write_header().unwrap().write_image_data(&data).unwrap();
            png
        }
        let step = Step {
            action: Gesture::Click,
            x: 500,
            y: 500,
            key: String::new(),
            text: String::new(),
            lines: 0,
            description: String::new(),
        };
        assert!(unchanged(&frame(0), &frame(0), &step).is_ok());
        assert_eq!(
            unchanged(&frame(0), &frame(255), &step).unwrap_err(),
            "stale_frame"
        );
        assert!(unchanged(b"bad", &frame(0), &step).is_err());
    }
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
