//! Plane geometry shared by measuring, layout, routing and the scene.

use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct Pt {
    pub x: f64,
    pub y: f64,
}

impl Pt {
    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }
}

impl std::ops::Add for Pt {
    type Output = Pt;
    fn add(self, o: Pt) -> Pt {
        Pt::new(self.x + o.x, self.y + o.y)
    }
}

impl std::ops::Sub for Pt {
    type Output = Pt;
    fn sub(self, o: Pt) -> Pt {
        Pt::new(self.x - o.x, self.y - o.y)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct Size {
    pub w: f64,
    pub h: f64,
}

impl Size {
    pub const fn new(w: f64, h: f64) -> Self {
        Self { w, h }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

impl Rect {
    pub const fn new(x: f64, y: f64, w: f64, h: f64) -> Self {
        Self { x, y, w, h }
    }

    pub fn at(origin: Pt, size: Size) -> Self {
        Self::new(origin.x, origin.y, size.w, size.h)
    }

    pub fn origin(&self) -> Pt {
        Pt::new(self.x, self.y)
    }

    pub fn size(&self) -> Size {
        Size::new(self.w, self.h)
    }

    pub fn center(&self) -> Pt {
        Pt::new(self.x + self.w / 2.0, self.y + self.h / 2.0)
    }

    pub fn right(&self) -> f64 {
        self.x + self.w
    }

    pub fn bottom(&self) -> f64 {
        self.y + self.h
    }

    /// The smallest rectangle holding both.
    pub fn union(&self, o: &Rect) -> Rect {
        let x = self.x.min(o.x);
        let y = self.y.min(o.y);
        Rect::new(
            x,
            y,
            self.right().max(o.right()) - x,
            self.bottom().max(o.bottom()) - y,
        )
    }

    pub fn inflate(&self, by: f64) -> Rect {
        Rect::new(
            self.x - by,
            self.y - by,
            self.w + 2.0 * by,
            self.h + 2.0 * by,
        )
    }

    pub fn overlaps(&self, o: &Rect) -> bool {
        self.x < o.right() && o.x < self.right() && self.y < o.bottom() && o.y < self.bottom()
    }
}

use crate::scene::Outline;

/// Corners of an upward-pointing isosceles triangle filling `rect`, apex first.
pub fn triangle_corners(rect: Rect) -> [Pt; 3] {
    let Rect { x, y, w, h } = rect;
    [
        Pt::new(x + w / 2.0, y),
        Pt::new(x + w, y + h),
        Pt::new(x, y + h),
    ]
}

/// Corners of the diamond inscribed in `rect`, starting at the top.
pub fn diamond_corners(rect: Rect) -> [Pt; 4] {
    let c = rect.center();
    [
        Pt::new(c.x, rect.y),
        Pt::new(rect.right(), c.y),
        Pt::new(c.x, rect.bottom()),
        Pt::new(rect.x, c.y),
    ]
}

/// The smallest `t > 0` where the ray `origin + t * dir` crosses the polygon's boundary.
pub fn ray_polygon_t(origin: Pt, dir: Pt, polygon: &[Pt]) -> Option<f64> {
    let mut best: Option<f64> = None;
    for (i, a) in polygon.iter().enumerate() {
        let b = polygon[(i + 1) % polygon.len()];
        let edge = b - *a;
        let denom = dir.x * edge.y - dir.y * edge.x;
        if denom == 0.0 {
            continue;
        }
        let to_a = *a - origin;
        let t = (to_a.x * edge.y - to_a.y * edge.x) / denom;
        let u = (to_a.x * dir.y - to_a.y * dir.x) / denom;
        if t > 0.0 && (0.0..=1.0).contains(&u) && best.is_none_or(|b| t < b) {
            best = Some(t);
        }
    }
    best
}

/// Where the ray from `origin` towards `toward` leaves a rectangle that contains `origin`.
/// Returns `origin` when the direction is zero or the ray never leaves.
pub fn rect_boundary(rect: Rect, origin: Pt, toward: Pt) -> Pt {
    let d = toward - origin;
    let c = rect.center();
    let axis_t = |delta: f64, half: f64, centre: f64, from: f64| {
        if delta > 0.0 {
            (centre + half - from) / delta
        } else if delta < 0.0 {
            (centre - half - from) / delta
        } else {
            f64::INFINITY
        }
    };
    let t = axis_t(d.x, rect.w / 2.0, c.x, origin.x).min(axis_t(d.y, rect.h / 2.0, c.y, origin.y));
    if t.is_finite() && t >= 0.0 {
        along(origin, d, t)
    } else {
        origin
    }
}

/// Where the ray from the centre of `rect` towards `toward` meets the inscribed ellipse.
pub fn ellipse_boundary(rect: Rect, toward: Pt) -> Pt {
    let c = rect.center();
    let d = toward - c;
    if d == Pt::default() {
        return c;
    }
    let angle = d.y.atan2(d.x);
    Pt::new(
        c.x + rect.w / 2.0 * angle.cos(),
        c.y + rect.h / 2.0 * angle.sin(),
    )
}

/// Where the ray from `origin` towards `toward` leaves the diamond inscribed in `rect`.
pub fn diamond_boundary(rect: Rect, origin: Pt, toward: Pt) -> Pt {
    polygon_boundary(&diamond_corners(rect), origin, toward)
}

/// Where the ray from `origin` towards `toward` leaves the triangle filling `rect`.
pub fn triangle_boundary(rect: Rect, origin: Pt, toward: Pt) -> Pt {
    polygon_boundary(&triangle_corners(rect), origin, toward)
}

/// Where the ray from `origin` towards `toward` leaves the outline drawn inside `rect`.
/// Round shapes ignore `origin` and aim from the centre of `rect`.
pub fn outline_boundary(outline: Outline, rect: Rect, origin: Pt, toward: Pt) -> Pt {
    match outline {
        Outline::Rect { .. } => rect_boundary(rect, origin, toward),
        Outline::Ellipse => ellipse_boundary(rect, toward),
        Outline::Diamond => diamond_boundary(rect, origin, toward),
        Outline::Triangle => triangle_boundary(rect, origin, toward),
    }
}

fn polygon_boundary(polygon: &[Pt], origin: Pt, toward: Pt) -> Pt {
    let d = toward - origin;
    if d == Pt::default() {
        return origin;
    }
    ray_polygon_t(origin, d, polygon).map_or(origin, |t| along(origin, d, t))
}

fn along(origin: Pt, dir: Pt, t: f64) -> Pt {
    Pt::new(origin.x + dir.x * t, origin.y + dir.y * t)
}
