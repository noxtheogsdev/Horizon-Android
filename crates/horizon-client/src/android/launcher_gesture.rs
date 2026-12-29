//! Track total drag distance separately from per-event scroll deltas.
/// Scroll only enough to reveal the selected row, retaining the current offset.
pub(super) fn reveal(scroll: f32, row: [f32; 4], view: [f32; 3]) -> f32 {
    let [top, bottom, maximum] = view;
    let adjustment = if row[1] < top {
        row[1] - top
    } else if row[1] + row[3] > bottom {
        row[1] + row[3] - bottom
    } else {
        0.0
    };
    (scroll + adjustment).clamp(0.0, maximum.max(0.0))
}
pub(super) struct Drag {
    origin: [f64; 2],
    previous_y: f64,
    pub(super) moved: bool,
}

impl Drag {
    pub(super) fn new(x: f64, y: f64) -> Self {
        Self {
            origin: [x, y],
            previous_y: y,
            moved: false,
        }
    }

    pub(super) fn origin_x(&self) -> f64 {
        self.origin[0]
    }

    pub(super) fn origin_y(&self) -> f64 {
        self.origin[1]
    }

    pub(super) fn update(&mut self, x: f64, y: f64, density: f64) -> f32 {
        let density = density.max(0.01);
        self.moved |= (x - self.origin[0]).hypot(y - self.origin[1]) > 12.0 * density;
        let delta = if self.moved {
            ((self.previous_y - y) / density) as f32
        } else {
            0.0
        };
        self.previous_y = y;
        delta
    }
}

/// How fast a fling's speed decays: the velocity falls to about a third of
/// its release speed every 0.32 s, which reads as a firm but not slippery list.
const FLING_FRICTION: f32 = 0.32;
/// Below this speed (dp/s) a fling has come to rest.
const FLING_STOP: f32 = 24.0;
/// The release speed (dp/s) a drag needs before it flings at all; slower than
/// this and the list simply stops where the finger left it.
const FLING_START: f32 = 240.0;

/// The scroll a finger left behind: the list keeps moving after the touch ends
/// and eases to rest, the way a phone list does.
pub(super) struct Fling {
    velocity: f32,
    at: std::time::Instant,
}

impl Fling {
    /// A fling worth starting, or `None` for a release too slow to carry.
    pub(super) fn new(velocity: f32) -> Option<Self> {
        (velocity.abs() >= FLING_START).then(|| Self {
            velocity,
            at: std::time::Instant::now(),
        })
    }

    /// Advances `scroll` by this frame's travel and says whether the fling is
    /// still moving: false once it has come to rest or reached either end.
    pub(super) fn step(&mut self, scroll: &mut f32, maximum: f32) -> bool {
        let now = std::time::Instant::now();
        let dt = (now - self.at).as_secs_f32().clamp(0.0, 0.05);
        self.at = now;
        if maximum <= 0.0 {
            return false;
        }
        let next = (*scroll + self.velocity * dt).clamp(0.0, maximum);
        let at_end = (next <= 0.0 && self.velocity < 0.0) || (next >= maximum && self.velocity > 0.0);
        *scroll = next;
        self.velocity *= (-dt / FLING_FRICTION).exp();
        !at_end && self.velocity.abs() >= FLING_STOP
    }
}

/// The speed a drag is moving at in dp/s, smoothed so one jittery touch event
/// does not decide the fling.
pub(super) struct Velocity {
    dp_per_second: f32,
    at: std::time::Instant,
}

impl Velocity {
    pub(super) fn new() -> Self {
        Self {
            dp_per_second: 0.0,
            at: std::time::Instant::now(),
        }
    }

    /// Feeds one touch event's travel (dp) and returns the speed so far.
    pub(super) fn sample(&mut self, delta: f32) -> f32 {
        let now = std::time::Instant::now();
        let dt = (now - self.at).as_secs_f32();
        self.at = now;
        // A gap longer than a quarter second is a pause, not a fast flick.
        if dt > 0.0 && dt < 0.25 {
            self.dp_per_second += (delta / dt - self.dp_per_second) * 0.5;
        }
        self.dp_per_second
    }

    pub(super) fn speed(&self) -> f32 {
        self.dp_per_second
    }

    pub(super) fn stop(&mut self) {
        self.dp_per_second = 0.0;
        self.at = std::time::Instant::now();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn focus_scroll_reveals_rows_in_both_directions_and_stops_at_bounds() {
        assert_eq!(
            reveal(0.0, [0.0, 350.0, 100.0, 60.0], [100.0, 400.0, 500.0]),
            10.0
        );
        assert_eq!(
            reveal(200.0, [0.0, 80.0, 100.0, 60.0], [100.0, 400.0, 500.0]),
            180.0
        );
        assert_eq!(
            reveal(20.0, [0.0, 150.0, 100.0, 60.0], [100.0, 400.0, 500.0]),
            20.0
        );
        assert_eq!(
            reveal(490.0, [0.0, 700.0, 100.0, 60.0], [100.0, 400.0, 500.0]),
            500.0
        );
    }

    #[test]
    fn slow_vertical_drag_crosses_the_total_threshold() {
        let mut drag = Drag::new(100.0, 300.0);
        for y in [297.0, 294.0, 291.0, 288.0] {
            assert_eq!(drag.update(100.0, y, 1.0), 0.0);
        }
        assert_eq!(drag.update(100.0, 285.0, 1.0), 3.0);
        assert!(drag.moved);
        assert_eq!(drag.origin_y(), 300.0);
        assert_eq!(drag.update(100.0, 290.0, 1.0), -5.0);
    }

    #[test]
    fn density_scales_threshold_and_scroll_together() {
        let mut drag = Drag::new(200.0, 600.0);
        assert_eq!(drag.update(200.0, 580.0, 2.0), 0.0);
        assert_eq!(drag.update(200.0, 570.0, 2.0), 5.0);
        assert!(drag.moved);
    }
}
