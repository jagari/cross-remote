import type {
  RemoteDesktopSettings,
  RemoteDesktopSettingsOverride,
  RemoteVideoConfig,
} from "../types";

export const DEFAULT_REMOTE_DESKTOP_SETTINGS: RemoteDesktopSettings = {
  max_width: 1920,
  target_fps: 60,
  bitrate_mbps: 0,
  quality: 75,
  adaptive_fps: true,
  image_smoothing: true,
  scale_mode: "fit",
  mute_host_pc: false,
  audio_output: "client",
  invert_scroll: false,
  mouse_sensitivity: 1.0,
  capture_system_shortcuts: true,
  cursor_style: "crosshair",
  display_mode: "windowed",
  show_overlay: true,
  show_stats_overlay: true,
  show_warnings: true,
  show_toolbar_hints: true,
  video_decoder: "auto",
  video_codec: "auto",
  renderer: "canvas2d",
  show_perf_metrics: false,
};

/**
 * Merges the global Remote Desktop settings with optional per-device overrides.
 * Any explicitly configured per-device override takes priority over the global setting.
 */
export function resolveRemoteSettings(
  globalSettings?: Partial<RemoteDesktopSettings> | null,
  overrides?: RemoteDesktopSettingsOverride | null
): RemoteDesktopSettings {
  const base: RemoteDesktopSettings = {
    ...DEFAULT_REMOTE_DESKTOP_SETTINGS,
    ...(globalSettings ?? {}),
  };

  if (!overrides) return base;

  const resolved: RemoteDesktopSettings = { ...base };
  const target = resolved as unknown as Record<string, unknown>;
  (Object.keys(DEFAULT_REMOTE_DESKTOP_SETTINGS) as (keyof RemoteDesktopSettings)[]).forEach(
    (key) => {
      const val = overrides[key];
      if (val !== undefined && val !== null) {
        target[key] = val;
      }
    }
  );
  return resolved;
}

/** Counts how many individual fields are explicitly overridden for a device. */
export function countRemoteOverrides(overrides?: RemoteDesktopSettingsOverride | null): number {
  if (!overrides) return 0;
  return (Object.keys(DEFAULT_REMOTE_DESKTOP_SETTINGS) as (keyof RemoteDesktopSettings)[]).filter(
    (key) => overrides[key] !== undefined && overrides[key] !== null
  ).length;
}

/** Strips undefined/null keys so an empty override cleanly serializes as null. */
export function cleanRemoteOverrides(
  overrides?: RemoteDesktopSettingsOverride | null
): RemoteDesktopSettingsOverride | null {
  if (!overrides) return null;
  const cleaned: RemoteDesktopSettingsOverride = {};
  const target = cleaned as unknown as Record<string, unknown>;
  let count = 0;
  (Object.keys(DEFAULT_REMOTE_DESKTOP_SETTINGS) as (keyof RemoteDesktopSettings)[]).forEach(
    (key) => {
      const val = overrides[key];
      if (val !== undefined && val !== null) {
        target[key] = val;
        count += 1;
      }
    }
  );
  return count > 0 ? cleaned : null;
}

/**
 * Converts rich resolved Remote Desktop settings into the wire-compatible `RemoteVideoConfig`
 * (keeping PROTOCOL_VERSION = 2 compatibility while honoring target bitrate budgets).
 */
export function toWireVideoConfig(
  settings: RemoteDesktopSettings,
  displayIndex = 0
): RemoteVideoConfig {
  let effectiveQuality = settings.quality;

  // Map explicit target bitrate (Mbps) smoothly onto JPEG quality bounds so bandwidth
  // caps take effect immediately on the current SIMD JPEG pipeline.
  if (settings.bitrate_mbps > 0) {
    const fpsFactor = Math.max(15, settings.target_fps) / 30;
    const resFactor =
      settings.max_width === 0
        ? 1.5
        : settings.max_width >= 2560
        ? 1.35
        : settings.max_width >= 1920
        ? 1.0
        : 0.72;
    const normalizedBudget = settings.bitrate_mbps / (fpsFactor * resFactor);
    const bitrateDerivedQuality = Math.round(
      Math.min(92, Math.max(32, 28 + normalizedBudget * 3.1))
    );
    effectiveQuality = Math.min(effectiveQuality, bitrateDerivedQuality);
  }

  return {
    display_index: displayIndex,
    target_fps: settings.target_fps,
    quality: Math.min(95, Math.max(30, effectiveQuality)),
    max_width: settings.max_width,
    adaptive: settings.adaptive_fps,
  };
}

export function estimateDefaultBitrateMbps(maxWidth: number, targetFps: number): number {
  const baseAt30 =
    maxWidth === 0
      ? 24
      : maxWidth >= 2560
      ? 18
      : maxWidth >= 1920
      ? 12
      : maxWidth >= 1600
      ? 9
      : 6;
  const fpsMultiplier = targetFps >= 60 ? 1.65 : targetFps <= 15 ? 0.6 : 1.0;
  return Math.max(2, Math.min(50, Math.round(baseAt30 * fpsMultiplier)));
}

export function formatResolutionShort(maxWidth: number, nativeLabel: string): string {
  switch (maxWidth) {
    case 0:
      return nativeLabel;
    case 1280:
      return "720p";
    case 1600:
      return "HD+";
    case 1920:
      return "1080p";
    case 2560:
      return "QHD";
    default:
      return `${maxWidth}px`;
  }
}
