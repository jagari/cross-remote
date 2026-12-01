use serde::{Deserialize, Serialize};
use std::time::{Duration, Instant};

use crate::protocol::{DisplayInfo, EdgeDirection};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PeerPlacement {
    pub peer_device_id: String,
    pub edge: EdgeDirection,
    /// Relative alignment offset (-0.5..=0.5) along the shared edge.
    pub offset_ratio: f32,
    /// Which local monitor's edge triggers the transition (`None` = auto/outermost or primary).
    #[serde(default)]
    pub local_display_id: Option<u32>,
    /// Which monitor on the remote peer to enter onto (`None` = peer's primary monitor).
    #[serde(default)]
    pub target_display_id: Option<u32>,
}

impl PeerPlacement {
    /// Computes the mirrored placement from the receiving peer's perspective.
    pub fn mirrored_for(&self, sender_device_id: String) -> Self {
        Self {
            peer_device_id: sender_device_id,
            edge: self.edge.opposite(),
            offset_ratio: -self.offset_ratio,
            local_display_id: self.target_display_id,
            target_display_id: self.local_display_id,
        }
    }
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
    pub fn from_display(d: &DisplayInfo) -> Self {
        Self {
            min_x: d.x,
            min_y: d.y,
            max_x: d.x + d.width as i32,
            max_y: d.y + d.height as i32,
        }
    }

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
        Self {
            min_x,
            min_y,
            max_x,
            max_y,
        }
    }

    /// Resolves bounds for a specific display ID, falling back to the primary display
    /// (preferred for multi-monitor setups so cursor doesn't land unexpectedly on a sub-monitor),
    /// and finally the combined virtual desktop bounds.
    pub fn resolve_display_bounds(displays: &[DisplayInfo], display_id: Option<u32>) -> Self {
        if let Some(id) = display_id {
            if let Some(found) = displays.iter().find(|d| d.id == id) {
                return Self::from_display(found);
            }
        }
        if let Some(primary) = displays.iter().find(|d| d.is_primary) {
            return Self::from_display(primary);
        }
        if let Some(first) = displays.first() {
            return Self::from_display(first);
        }
        Self::from_displays(displays)
    }

    /// Resolves the edge bounds for switching OUT of this computer along `edge`.
    /// - If `local_display_id` is explicitly selected, uses that monitor's bounds.
    /// - Otherwise (`None`), uses the primary display when available if no other monitor
    ///   blocks that edge, or falls back to the outermost display facing that edge.
    pub fn resolve_outgoing_edge_bounds(
        displays: &[DisplayInfo],
        edge: EdgeDirection,
        local_display_id: Option<u32>,
    ) -> Self {
        if let Some(id) = local_display_id {
            if let Some(found) = displays.iter().find(|d| d.id == id) {
                return Self::from_display(found);
            }
        }
        if displays.is_empty() {
            return Self::from_displays(displays);
        }
        // Check if primary monitor has an unobstructed outer edge in this direction
        if let Some(primary) = displays.iter().find(|d| d.is_primary) {
            if !has_neighbor_on_edge(displays, primary, edge) {
                return Self::from_display(primary);
            }
        }
        // Otherwise pick the monitor sitting furthest along `edge`
        let best = match edge {
            EdgeDirection::Left => displays.iter().min_by_key(|d| d.x),
            EdgeDirection::Right => displays.iter().max_by_key(|d| d.x + d.width as i32),
            EdgeDirection::Top => displays.iter().min_by_key(|d| d.y),
            EdgeDirection::Bottom => displays.iter().max_by_key(|d| d.y + d.height as i32),
        };
        best.map(Self::from_display)
            .unwrap_or_else(|| Self::from_displays(displays))
    }

    pub fn width(&self) -> f64 {
        (self.max_x - self.min_x).max(1) as f64
    }

    pub fn height(&self) -> f64 {
        (self.max_y - self.min_y).max(1) as f64
    }
}

/// Returns true if another monitor sits immediately beyond `target`'s `edge`.
pub fn has_neighbor_on_edge(
    displays: &[DisplayInfo],
    target: &DisplayInfo,
    edge: EdgeDirection,
) -> bool {
    let tb = ScreenBounds::from_display(target);
    for other in displays {
        if other.id == target.id {
            continue;
        }
        let ob = ScreenBounds::from_display(other);
        let vertical_overlap = ob.min_y < tb.max_y && ob.max_y > tb.min_y;
        let horizontal_overlap = ob.min_x < tb.max_x && ob.max_x > tb.min_x;
        match edge {
            EdgeDirection::Left if vertical_overlap && ob.max_x <= tb.min_x + 4 => return true,
            EdgeDirection::Right if vertical_overlap && ob.min_x >= tb.max_x - 4 => return true,
            EdgeDirection::Top if horizontal_overlap && ob.max_y <= tb.min_y + 4 => return true,
            EdgeDirection::Bottom if horizontal_overlap && ob.min_y >= tb.max_y - 4 => return true,
            _ => {}
        }
    }
    false
}

#[derive(Debug, Clone, PartialEq)]
pub struct EdgeCrossTrigger {
    pub peer_device_id: String,
    pub edge: EdgeDirection,
    pub edge_pos_norm: f64,
    pub target_display_id: Option<u32>,
}

/// Stateful hysteresis detector that turns raw local cursor positions into
/// smooth, multi-monitor-aware screen handoffs.
pub struct EdgeSwitchDetector {
    displays: Vec<DisplayInfo>,
    placements: Vec<PeerPlacement>,
    config: EdgeSwitchConfig,
    hovering_edge: Option<(EdgeDirection, Instant)>,
    cooldown_until: Option<Instant>,
}

impl EdgeSwitchDetector {
    pub fn new(
        displays: Vec<DisplayInfo>,
        placements: Vec<PeerPlacement>,
        config: EdgeSwitchConfig,
    ) -> Self {
        Self {
            displays,
            placements,
            config,
            hovering_edge: None,
            cooldown_until: None,
        }
    }

    pub fn update_displays(&mut self, displays: Vec<DisplayInfo>) {
        self.displays = displays;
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

    /// Evaluate cursor position `(x, y)` in virtual desktop coordinates ONLY against
    /// the currently connected peer's placement (never phantom/disconnected peers).
    pub fn evaluate_for_peer(
        &mut self,
        active_peer_id: &str,
        x: f64,
        y: f64,
        now: Instant,
    ) -> Option<EdgeCrossTrigger> {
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
        let threshold = 3.0;

        let Some(placement) = self
            .placements
            .iter()
            .find(|p| p.peer_device_id == active_peer_id)
        else {
            self.hovering_edge = None;
            return None;
        };

        let bounds = ScreenBounds::resolve_outgoing_edge_bounds(
            &self.displays,
            placement.edge,
            placement.local_display_id,
        );

        let hit_norm = match placement.edge {
            EdgeDirection::Left => {
                if x <= bounds.min_x as f64 + threshold
                    && x >= bounds.min_x as f64 - threshold
                    && y >= bounds.min_y as f64 + guard
                    && y <= bounds.max_y as f64 - guard
                {
                    Some(((y - bounds.min_y as f64) / bounds.height()).clamp(0.0, 1.0))
                } else {
                    None
                }
            }
            EdgeDirection::Right => {
                if x >= bounds.max_x as f64 - 1.0 - threshold
                    && x <= bounds.max_x as f64 + threshold
                    && y >= bounds.min_y as f64 + guard
                    && y <= bounds.max_y as f64 - guard
                {
                    Some(((y - bounds.min_y as f64) / bounds.height()).clamp(0.0, 1.0))
                } else {
                    None
                }
            }
            EdgeDirection::Top => {
                if y <= bounds.min_y as f64 + threshold
                    && y >= bounds.min_y as f64 - threshold
                    && x >= bounds.min_x as f64 + guard
                    && x <= bounds.max_x as f64 - guard
                {
                    Some(((x - bounds.min_x as f64) / bounds.width()).clamp(0.0, 1.0))
                } else {
                    None
                }
            }
            EdgeDirection::Bottom => {
                if y >= bounds.max_y as f64 - 1.0 - threshold
                    && y <= bounds.max_y as f64 + threshold
                    && x >= bounds.min_x as f64 + guard
                    && x <= bounds.max_x as f64 - guard
                {
                    Some(((x - bounds.min_x as f64) / bounds.width()).clamp(0.0, 1.0))
                } else {
                    None
                }
            }
        };

        let Some(raw_norm) = hit_norm else {
            self.hovering_edge = None;
            return None;
        };

        let edge = placement.edge;
        match self.hovering_edge {
            Some((prev_edge, started)) if prev_edge == edge => {
                if now.duration_since(started) >= Duration::from_millis(self.config.edge_delay_ms) {
                    self.hovering_edge = None;
                    let adjusted = (raw_norm - placement.offset_ratio as f64).clamp(0.02, 0.98);
                    return Some(EdgeCrossTrigger {
                        peer_device_id: placement.peer_device_id.clone(),
                        edge,
                        edge_pos_norm: adjusted,
                        target_display_id: placement.target_display_id,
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
                        target_display_id: placement.target_display_id,
                    });
                }
                self.hovering_edge = Some((edge, now));
            }
        }

        None
    }

    pub fn evaluate(&mut self, x: f64, y: f64, now: Instant) -> Option<EdgeCrossTrigger> {
        let first_id = self.placements.first().map(|p| p.peer_device_id.clone())?;
        self.evaluate_for_peer(&first_id, x, y, now)
    }
}

/// Converts an incoming edge-entry event into pixel coordinates on the chosen target display.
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

    fn sample_dual_monitor() -> Vec<DisplayInfo> {
        vec![
            DisplayInfo {
                id: 0,
                name: "Primary Monitor".into(),
                x: 0,
                y: 0,
                width: 2560,
                height: 1440,
                scale_factor: 1.0,
                is_primary: true,
            },
            DisplayInfo {
                id: 1,
                name: "Sub Monitor (Left)".into(),
                x: -1920,
                y: 180,
                width: 1920,
                height: 1080,
                scale_factor: 1.0,
                is_primary: false,
            },
        ]
    }

    #[test]
    fn detects_edge_cross_after_delay_and_respects_corner_guard() {
        let displays = vec![DisplayInfo {
            id: 0,
            name: "Main".into(),
            x: 0,
            y: 0,
            width: 1920,
            height: 1080,
            scale_factor: 1.0,
            is_primary: true,
        }];
        let placements = vec![PeerPlacement {
            peer_device_id: "win-desktop".into(),
            edge: EdgeDirection::Right,
            offset_ratio: 0.0,
            local_display_id: None,
            target_display_id: Some(0),
        }];
        let mut detector = EdgeSwitchDetector::new(
            displays,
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
        assert!(detector
            .evaluate(1919.0, 540.0, t0 + Duration::from_millis(20))
            .is_none());
        // After delay expires -> triggers!
        let trigger = detector
            .evaluate(1919.0, 540.0, t0 + Duration::from_millis(60))
            .unwrap();
        assert_eq!(trigger.peer_device_id, "win-desktop");
        assert_eq!(trigger.edge, EdgeDirection::Right);
        assert_eq!(trigger.target_display_id, Some(0));
        assert!((trigger.edge_pos_norm - 0.5).abs() < 0.01);
    }

    #[test]
    fn targets_primary_monitor_instead_of_sub_monitor_by_default() {
        let displays = sample_dual_monitor();
        // Default target_display_id = None -> must resolve to primary (0..2560), NOT sub (-1920..0)
        let bounds = ScreenBounds::resolve_display_bounds(&displays, None);
        assert_eq!(bounds.min_x, 0);
        assert_eq!(bounds.max_x, 2560);

        // Explicit sub monitor selection -> resolves to sub monitor (-1920..0)
        let sub_bounds = ScreenBounds::resolve_display_bounds(&displays, Some(1));
        assert_eq!(sub_bounds.min_x, -1920);
        assert_eq!(sub_bounds.max_x, 0);
    }

    #[test]
    fn mirrors_placement_symmetrically_across_peers() {
        let mac_placement = PeerPlacement {
            peer_device_id: "win-1".into(),
            edge: EdgeDirection::Right,
            offset_ratio: 0.15,
            local_display_id: Some(10),
            target_display_id: Some(0),
        };
        let win_mirror = mac_placement.mirrored_for("mac-1".into());
        assert_eq!(win_mirror.peer_device_id, "mac-1");
        assert_eq!(win_mirror.edge, EdgeDirection::Left);
        assert!((win_mirror.offset_ratio + 0.15).abs() < 1e-6);
        assert_eq!(win_mirror.local_display_id, Some(0));
        assert_eq!(win_mirror.target_display_id, Some(10));
    }
}
