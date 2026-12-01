use serde::{Deserialize, Serialize};
use std::time::{Duration, Instant};

use crate::protocol::{DisplayInfo, EdgeDirection};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PeerPlacement {
    pub peer_device_id: String,
    pub edge: EdgeDirection,
    /// Relative alignment offset (-0.5..=0.5) along the shared edge.
    pub offset_ratio: f32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EdgeSwitchConfig {
    /// Enabled state for seamless cursor switching across edges.
    pub enabled: bool,
    /// Milliseconds to press against edge before switching (prevents accidental crosses).
    pub edge_delay_ms: u64,
    /// Pixels from screen corners where edge switching is ignored (protects close buttons & hot corners).
    pub corner_guard_px: u32,
    /// Lock cursor to the current screen temporarily.
    pub locked: bool,
}

impl Default for EdgeSwitchConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            edge_delay_ms: 80,
            corner_guard_px: 36,
            locked: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ScreenBounds {
    pub min_x: i32,
    pub min_y: i32,
    pub max_x: i32,
    pub max_y: i32,
}

impl ScreenBounds {
    pub fn from_displays(displays: &[DisplayInfo]) -> Self {
        if displays.is_empty() {
            return Self {
                min_x: 0,
                min_y: 0,
                max_x: 1920,
                max_y: 1080,
            };
        }
        let mut min_x = i32::MAX;
        let mut min_y = i32::MAX;
        let mut max_x = i32::MIN;
        let mut max_y = i32::MIN;
        for d in displays {
            min_x = min_x.min(d.x);
            min_y = min_y.min(d.y);
            max_x = max_x.max(d.x + d.width as i32);
            max_y = max_y.max(d.y + d.height as i32);
        }
        Self { min_x, min_y, max_x, max_y }
    }

    pub fn width(&self) -> f64 {
        (self.max_x - self.min_x).max(1) as f64
    }

    pub fn height(&self) -> f64 {
        (self.max_y - self.min_y).max(1) as f64
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct EdgeCrossTrigger {
    pub peer_device_id: String,
    pub edge: EdgeDirection,
    pub edge_pos_norm: f64,
}

/// Stateful hysteresis detector that turns raw local cursor positions into
/// smooth, accidental-cross-resistant screen handoffs.
pub struct EdgeSwitchDetector {
    bounds: ScreenBounds,
    placements: Vec<PeerPlacement>,
    config: EdgeSwitchConfig,
    hovering_edge: Option<(EdgeDirection, Instant)>,
    cooldown_until: Option<Instant>,
}

impl EdgeSwitchDetector {
    pub fn new(bounds: ScreenBounds, placements: Vec<PeerPlacement>, config: EdgeSwitchConfig) -> Self {
        Self {
            bounds,
            placements,
            config,
            hovering_edge: None,
            cooldown_until: None,
        }
    }

    pub fn update_bounds(&mut self, bounds: ScreenBounds) {
        self.bounds = bounds;
    }

    pub fn update_placements(&mut self, placements: Vec<PeerPlacement>) {
        self.placements = placements;
    }

    pub fn update_config(&mut self, config: EdgeSwitchConfig) {
        self.config = config;
    }

    pub fn set_cooldown(&mut self, duration: Duration) {
        self.cooldown_until = Some(Instant::now() + duration);
        self.hovering_edge = None;
    }

    /// Evaluate cursor position `(x, y)` in virtual desktop coordinates.
    pub fn evaluate(&mut self, x: f64, y: f64, now: Instant) -> Option<EdgeCrossTrigger> {
        if !self.config.enabled || self.config.locked || self.placements.is_empty() {
            self.hovering_edge = None;
            return None;
        }

        if let Some(until) = self.cooldown_until {
            if now < until {
                return None;
            }
            self.cooldown_until = None;
        }

        let guard = self.config.corner_guard_px as f64;
        let threshold = 2.0;

        let candidate = if x <= self.bounds.min_x as f64 + threshold {
            if y >= self.bounds.min_y as f64 + guard && y <= self.bounds.max_y as f64 - guard {
                let norm = ((y - self.bounds.min_y as f64) / self.bounds.height()).clamp(0.0, 1.0);
                Some((EdgeDirection::Left, norm))
            } else {
                None
            }
        } else if x >= self.bounds.max_x as f64 - 1.0 - threshold {
            if y >= self.bounds.min_y as f64 + guard && y <= self.bounds.max_y as f64 - guard {
                let norm = ((y - self.bounds.min_y as f64) / self.bounds.height()).clamp(0.0, 1.0);
                Some((EdgeDirection::Right, norm))
            } else {
                None
            }
        } else if y <= self.bounds.min_y as f64 + threshold {
            if x >= self.bounds.min_x as f64 + guard && x <= self.bounds.max_x as f64 - guard {
                let norm = ((x - self.bounds.min_x as f64) / self.bounds.width()).clamp(0.0, 1.0);
                Some((EdgeDirection::Top, norm))
            } else {
                None
            }
        } else if y >= self.bounds.max_y as f64 - 1.0 - threshold {
            if x >= self.bounds.min_x as f64 + guard && x <= self.bounds.max_x as f64 - guard {
                let norm = ((x - self.bounds.min_x as f64) / self.bounds.width()).clamp(0.0, 1.0);
                Some((EdgeDirection::Bottom, norm))
            } else {
                None
            }
        } else {
            None
        };

        let Some((edge, raw_norm)) = candidate else {
            self.hovering_edge = None;
            return None;
        };

        let Some(placement) = self.placements.iter().find(|p| p.edge == edge) else {
            self.hovering_edge = None;
            return None;
        };

        match self.hovering_edge {
            Some((prev_edge, started)) if prev_edge == edge => {
                if now.duration_since(started) >= Duration::from_millis(self.config.edge_delay_ms) {
                    self.hovering_edge = None;
                    let adjusted = (raw_norm - placement.offset_ratio as f64).clamp(0.02, 0.98);
                    return Some(EdgeCrossTrigger {
                        peer_device_id: placement.peer_device_id.clone(),
                        edge,
                        edge_pos_norm: adjusted,
                    });
                }
            }
            _ => {
                if self.config.edge_delay_ms == 0 {
                    let adjusted = (raw_norm - placement.offset_ratio as f64).clamp(0.02, 0.98);
                    return Some(EdgeCrossTrigger {
                        peer_device_id: placement.peer_device_id.clone(),
                        edge,
                        edge_pos_norm: adjusted,
                    });
                }
                self.hovering_edge = Some((edge, now));
            }
        }

        None
    }
}

/// Converts an incoming edge-entry event into pixel coordinates on the local desktop.
pub fn compute_entry_coordinates(
    bounds: ScreenBounds,
    from_edge: EdgeDirection,
    edge_pos_norm: f64,
) -> (f64, f64) {
    let norm = edge_pos_norm.clamp(0.02, 0.98);
    let inset = 8.0;
    match from_edge {
        // Controller crossed its Right edge -> cursor enters Peer's Left edge
        EdgeDirection::Right => (
            bounds.min_x as f64 + inset,
            bounds.min_y as f64 + norm * bounds.height(),
        ),
        EdgeDirection::Left => (
            bounds.max_x as f64 - inset,
            bounds.min_y as f64 + norm * bounds.height(),
        ),
        EdgeDirection::Bottom => (
            bounds.min_x as f64 + norm * bounds.width(),
            bounds.min_y as f64 + inset,
        ),
        EdgeDirection::Top => (
            bounds.min_x as f64 + norm * bounds.width(),
            bounds.max_y as f64 - inset,
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_edge_cross_after_delay_and_respects_corner_guard() {
        let bounds = ScreenBounds { min_x: 0, min_y: 0, max_x: 1920, max_y: 1080 };
        let placements = vec![PeerPlacement {
            peer_device_id: "win-desktop".into(),
            edge: EdgeDirection::Right,
            offset_ratio: 0.0,
        }];
        let mut detector = EdgeSwitchDetector::new(
            bounds,
            placements,
            EdgeSwitchConfig {
                enabled: true,
                edge_delay_ms: 50,
                corner_guard_px: 40,
                locked: false,
            },
        );

        let t0 = Instant::now();
        // Corner should be guarded
        assert!(detector.evaluate(1919.0, 10.0, t0).is_none());
        // Mid-edge starts timer
        assert!(detector.evaluate(1919.0, 540.0, t0).is_none());
        // Before delay expires
        assert!(detector.evaluate(1919.0, 540.0, t0 + Duration::from_millis(20)).is_none());
        // After delay expires -> triggers!
        let trigger = detector.evaluate(1919.0, 540.0, t0 + Duration::from_millis(60)).unwrap();
        assert_eq!(trigger.peer_device_id, "win-desktop");
        assert_eq!(trigger.edge, EdgeDirection::Right);
        assert!((trigger.edge_pos_norm - 0.5).abs() < 0.01);
    }
}
