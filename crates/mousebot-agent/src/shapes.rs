//! Geometric stroke classifier translating drawn strokes into native shapes.

/// Recognized geometric primitive for a user or planner stroke.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShapeKind {
    Line,
    Rectangle,
    Circle,
}

impl ShapeKind {
    /// Short single-letter tool key (`l`, `r`, `o`) used in canvas apps.
    #[must_use]
    pub fn shortcut_key(self) -> &'static str {
        match self {
            ShapeKind::Line => "l",
            ShapeKind::Rectangle => "r",
            ShapeKind::Circle => "o",
        }
    }
}

/// Classifies a polyline of `(x, y)` points into a [`ShapeKind`], if geometric.
#[must_use]
pub fn classify_stroke(points: &[(i32, i32)]) -> Option<ShapeKind> {
    if points.len() < 2 {
        return None;
    }
    if points.len() == 2 {
        return Some(ShapeKind::Line);
    }
    if points.first() != points.last() {
        return None;
    }
    let left = points.iter().map(|p| p.0).min()?;
    let right = points.iter().map(|p| p.0).max()?;
    let top = points.iter().map(|p| p.1).min()?;
    let bottom = points.iter().map(|p| p.1).max()?;
    if left == right || top == bottom {
        return None;
    }

    if points.len() == 5
        && [(left, top), (left, bottom), (right, top), (right, bottom)]
            .iter()
            .all(|corner| points.contains(corner))
        && points
            .windows(2)
            .all(|w| w[0].0 == w[1].0 || w[0].1 == w[1].1)
    {
        return Some(ShapeKind::Rectangle);
    }

    if points.len() >= 12
        && points.iter().all(|&(x, y)| {
            let a = (2.0 * x as f64 - left as f64 - right as f64) / (right as f64 - left as f64);
            let b = (2.0 * y as f64 - top as f64 - bottom as f64) / (bottom as f64 - top as f64);
            (a * a + b * b - 1.0).abs() < 0.25
        })
    {
        return Some(ShapeKind::Circle);
    }

    (points.len() <= 7).then_some(ShapeKind::Line)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_line_and_rectangle() {
        assert_eq!(classify_stroke(&[(0, 0), (10, 10)]), Some(ShapeKind::Line));
        let rect = [(0, 0), (10, 0), (10, 10), (0, 10), (0, 0)];
        assert_eq!(classify_stroke(&rect), Some(ShapeKind::Rectangle));
        assert_eq!(ShapeKind::Rectangle.shortcut_key(), "r");
    }
}
