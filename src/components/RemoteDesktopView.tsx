import React, { useEffect, useMemo, useRef, useState } from "react";
import {
  AlertTriangle,
  Cable,
  Keyboard,
  Laptop,
  Maximize2,
  Minimize2,
  Monitor,
  Play,
  Plus,
  Radio,
  Settings,
  Settings2,
  Square,
  Wifi,
} from "lucide-react";
import { api, isTauriRuntime, transportBadgeStyle } from "../api";
import type { ResolvedLang, Translations } from "../i18n";
import type {
  AppConfig,
  DiscoveredPeer,
  MouseButton,
  OsType,
  RemoteDesktopSettings,
  RemoteDesktopSettingsOverride,
  RemoteFrameMeta,
  RemoteVideoConfig,
  SavedDevice,
  SessionSnapshot,
} from "../types";
import {
  cleanRemoteOverrides,
  DEFAULT_REMOTE_DESKTOP_SETTINGS,
  resolveRemoteSettings,
  toWireVideoConfig,
} from "../utils/remoteSettings";
import { RemoteDesktopSettingsModal } from "./RemoteDesktopSettingsModal";

interface RemoteDesktopViewProps {
  config: AppConfig;
  peers: DiscoveredPeer[];
  session: SessionSnapshot;
  busy: boolean;
  t: Translations;
  lang: ResolvedLang;
  onStart: (cfg: RemoteVideoConfig) => Promise<void>;
  onUpdateVideo: (cfg: RemoteVideoConfig) => Promise<void>;
  onStop: () => Promise<void>;
  onUpdateConfig: (cfg: AppConfig) => Promise<void>;
  onConnectSavedDevice: (id: string) => Promise<SessionSnapshot | null>;
  onConnectPeer: (deviceId: string) => Promise<SessionSnapshot | null>;
  onGoToDevices: () => void;
}

export const RemoteDesktopView: React.FC<RemoteDesktopViewProps> = ({
  config,
  peers,
  session,
  busy,
  t,
  lang,
  onStart,
  onUpdateVideo,
  onStop,
  onUpdateConfig,
  onConnectSavedDevice,
  onConnectPeer,
  onGoToDevices,
}) => {
  const isKo = lang === "ko";
  const [displayIndex, setDisplayIndex] = useState(config.remote_video.display_index ?? 0);
  const [isFullscreen, setIsFullscreen] = useState(false);
  const [hasFrame, setHasFrame] = useState(false);
  const [resolution, setResolution] = useState<{ w: number; h: number } | null>(null);
  const [fps, setFps] = useState(0);
  const [kbps, setKbps] = useState(0);
  const [decodeMs, setDecodeMs] = useState(0);
  const [captureFocused, setCaptureFocused] = useState(false);
  const [launchingDeviceId, setLaunchingDeviceId] = useState<string | null>(null);

  // Settings modal state: `null` = closed, `"global"` = global defaults, object = per-device override
  const [settingsModalTarget, setSettingsModalTarget] = useState<
    "global" | { id: string; name: string; os: OsType } | null
  >(null);

  const containerRef = useRef<HTMLDivElement>(null);
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const lastMoveAt = useRef(0);
  const frameCountRef = useRef(0);
  const byteCountRef = useRef(0);
  const smoothingRef = useRef(true);

  const globalSettings: RemoteDesktopSettings = useMemo(
    () => ({
      ...DEFAULT_REMOTE_DESKTOP_SETTINGS,
      ...(config.remote_desktop_settings ?? {}),
    }),
    [config.remote_desktop_settings]
  );

  // Find currently connected peer's saved device record (if any) to apply per-device overrides
  const activeSavedDevice = useMemo(() => {
    if (!session.peer) return null;
    return config.saved_devices.find((sd) => sd.id === session.peer?.device_id) ?? null;
  }, [config.saved_devices, session.peer]);

  const activeSettings = useMemo(
    () => resolveRemoteSettings(globalSettings, activeSavedDevice?.remote_overrides),
    [globalSettings, activeSavedDevice]
  );

  smoothingRef.current = activeSettings.image_smoothing;

  // Track browser/OS fullscreen state changes
  useEffect(() => {
    const onFsChange = () => {
      setIsFullscreen(Boolean(document.fullscreenElement));
    };
    document.addEventListener("fullscreenchange", onFsChange);
    return () => document.removeEventListener("fullscreenchange", onFsChange);
  }, []);

  // Automatically enter OS fullscreen if the active device's display_mode is "fullscreen"
  useEffect(() => {
    if (!session.remote_desktop_active) {
      if (document.fullscreenElement) {
        document.exitFullscreen?.().catch(() => {});
      }
      return;
    }
    if (activeSettings.display_mode === "fullscreen" && !document.fullscreenElement) {
      containerRef.current?.requestFullscreen?.().catch(() => {});
    } else if (activeSettings.display_mode !== "fullscreen" && document.fullscreenElement) {
      document.exitFullscreen?.().catch(() => {});
    }
  }, [session.remote_desktop_active, activeSettings.display_mode]);

  // Zero-Base64 binary frame pipeline with decode latency measurement & image smoothing control
  useEffect(() => {
    if (!isTauriRuntime()) return;
    let unlisten: (() => void) | undefined;
    let disposed = false;
    let inFlight = false;
    let pendingMeta: RemoteFrameMeta | null = null;

    const pump = async (meta: RemoteFrameMeta) => {
      if (disposed) return;
      if (inFlight) {
        pendingMeta = meta;
        return;
      }
      inFlight = true;
      let current: RemoteFrameMeta | null = meta;

      while (current && !disposed) {
        const activeMeta = current;
        pendingMeta = null;
        try {
          const t0 = performance.now();
          const buf = await api.getLatestRemoteFrame();
          if (disposed || !buf || buf.byteLength === 0) break;

          const blob = new Blob([buf], { type: "image/jpeg" });
          const bitmap = await createImageBitmap(blob);
          const canvas = canvasRef.current;
          if (canvas && !disposed) {
            if (canvas.width !== bitmap.width || canvas.height !== bitmap.height) {
              canvas.width = bitmap.width;
              canvas.height = bitmap.height;
            }
            const ctx = canvas.getContext("2d", { alpha: false });
            if (ctx) {
              ctx.imageSmoothingEnabled = smoothingRef.current;
              ctx.drawImage(bitmap, 0, 0);
            }
          }
          bitmap.close();
          const dt = performance.now() - t0;

          frameCountRef.current += 1;
          byteCountRef.current += buf.byteLength;
          setDecodeMs((prev) => Math.round(prev * 0.7 + dt * 0.3));
          setHasFrame(true);
          setResolution((prev) =>
            prev && prev.w === activeMeta.width && prev.h === activeMeta.height
              ? prev
              : { w: activeMeta.width, h: activeMeta.height }
          );
        } catch {
          // ignore transient decode error
        }
        current = pendingMeta;
      }

      inFlight = false;
    };

    api
      .listenEvent<RemoteFrameMeta>("remote-frame-meta", (meta) => {
        pump(meta);
      })
      .then((fn) => {
        unlisten = fn;
      });

    const timer = window.setInterval(() => {
      setFps(frameCountRef.current);
      setKbps(Math.round((byteCountRef.current * 8) / 1000));
      frameCountRef.current = 0;
      byteCountRef.current = 0;
    }, 1000);

    return () => {
      disposed = true;
      unlisten?.();
      window.clearInterval(timer);
    };
  }, []);

  const handleSaveGlobalSettings = async (nextGlobal: RemoteDesktopSettings) => {
    const nextConfig: AppConfig = {
      ...config,
      remote_desktop_settings: nextGlobal,
      remote_video: toWireVideoConfig(nextGlobal, displayIndex),
    };
    await onUpdateConfig(nextConfig);

    // If currently streaming, push updated effective video settings immediately!
    if (session.remote_desktop_active && session.peer) {
      const nextEffective = resolveRemoteSettings(nextGlobal, activeSavedDevice?.remote_overrides);
      await onUpdateVideo(toWireVideoConfig(nextEffective, displayIndex));
    }
  };

  const handleSaveDeviceOverrides = async (
    deviceId: string,
    nextOverrides: RemoteDesktopSettingsOverride | null
  ) => {
    const cleaned = cleanRemoteOverrides(nextOverrides);
    const exists = config.saved_devices.some((sd) => sd.id === deviceId);
    let nextSavedDevices: SavedDevice[];

    if (exists) {
      nextSavedDevices = config.saved_devices.map((sd) =>
        sd.id === deviceId ? { ...sd, remote_overrides: cleaned } : sd
      );
    } else {
      // If user configured overrides for a currently discovered/connected peer not yet saved, save it!
      const livePeer = peers.find((p) => p.device_id === deviceId);
      const activePeer = session.peer?.device_id === deviceId ? session.peer : null;
      const newDevice: SavedDevice = {
        id: deviceId,
        name: livePeer?.name ?? activePeer?.name ?? "Remote PC",
        os: livePeer?.os ?? activePeer?.os ?? "windows",
        addresses: livePeer ? livePeer.endpoints.map((e) => `${e.ip}:${e.port}`) : [],
        relay_server: null,
        relay_room_code: null,
        public_key_b64: livePeer?.public_key_b64 ?? activePeer?.public_key_b64 ?? null,
        pinned: true,
        last_connected_ms: Date.now(),
        remote_overrides: cleaned,
      };
      nextSavedDevices = [newDevice, ...config.saved_devices];
    }

    await onUpdateConfig({
      ...config,
      saved_devices: nextSavedDevices,
    });

    if (session.remote_desktop_active && session.peer?.device_id === deviceId) {
      const nextEffective = resolveRemoteSettings(globalSettings, cleaned);
      await onUpdateVideo(toWireVideoConfig(nextEffective, displayIndex));
    }
  };

  const launchRemoteForSavedDevice = async (sd: SavedDevice) => {
    setLaunchingDeviceId(sd.id);
    try {
      const effective = resolveRemoteSettings(globalSettings, sd.remote_overrides);
      const wireCfg = toWireVideoConfig(effective, 0);
      setDisplayIndex(0);
      setHasFrame(false);

      if (session.connected && session.peer?.device_id === sd.id) {
        await onStart(wireCfg);
      } else {
        const connectedSnap = await onConnectSavedDevice(sd.id);
        if (connectedSnap?.connected) {
          await onStart(wireCfg);
        }
      }
    } finally {
      setLaunchingDeviceId(null);
    }
  };

  const launchRemoteForNearbyPeer = async (peer: DiscoveredPeer) => {
    setLaunchingDeviceId(peer.device_id);
    try {
      const saved = config.saved_devices.find((sd) => sd.id === peer.device_id);
      const effective = resolveRemoteSettings(globalSettings, saved?.remote_overrides);
      const wireCfg = toWireVideoConfig(effective, 0);
      setDisplayIndex(0);
      setHasFrame(false);

      if (session.connected && session.peer?.device_id === peer.device_id) {
        await onStart(wireCfg);
      } else {
        const connectedSnap = await onConnectPeer(peer.device_id);
        if (connectedSnap?.connected) {
          await onStart(wireCfg);
        }
      }
    } finally {
      setLaunchingDeviceId(null);
    }
  };

  const switchDisplayIndex = async (idx: number) => {
    setDisplayIndex(idx);
    if (session.remote_desktop_active) {
      await onUpdateVideo(toWireVideoConfig(activeSettings, idx));
    }
  };

  const toggleFullscreen = async () => {
    if (!document.fullscreenElement) {
      await containerRef.current?.requestFullscreen?.();
      setIsFullscreen(true);
    } else {
      await document.exitFullscreen?.();
      setIsFullscreen(false);
    }
  };

  const computeNormalizedCoords = (e: React.MouseEvent<HTMLCanvasElement>) => {
    const canvas = canvasRef.current;
    if (!canvas) return null;
    const rect = canvas.getBoundingClientRect();
    if (rect.width <= 0 || rect.height <= 0) return null;
    const xNorm = Math.min(1, Math.max(0, (e.clientX - rect.left) / rect.width));
    const yNorm = Math.min(1, Math.max(0, (e.clientY - rect.top) / rect.height));
    return { xNorm, yNorm };
  };

  const mapMouseButton = (btn: number): MouseButton => {
    switch (btn) {
      case 0:
        return "left";
      case 1:
        return "middle";
      case 2:
        return "right";
      case 3:
        return "back";
      case 4:
        return "forward";
      default:
        return "left";
    }
  };

  const handleMouseMove = (e: React.MouseEvent<HTMLCanvasElement>) => {
    if (!session.remote_desktop_active) return;
    const now = performance.now();
    if (now - lastMoveAt.current < 14) return;
    lastMoveAt.current = now;
    const coords = computeNormalizedCoords(e);
    if (coords) {
      api.sendRemoteMouseAbs(coords.xNorm, coords.yNorm, displayIndex).catch(() => {});
    }
  };

  const handleMouseDown = (e: React.MouseEvent<HTMLCanvasElement>) => {
    if (!session.remote_desktop_active) return;
    e.preventDefault();
    containerRef.current?.focus();
    setCaptureFocused(true);
    const coords = computeNormalizedCoords(e);
    if (coords) {
      api.sendRemoteMouseAbs(coords.xNorm, coords.yNorm, displayIndex).catch(() => {});
    }
    api.sendRemoteMouseButton(mapMouseButton(e.button), true).catch(() => {});
  };

  const handleMouseUp = (e: React.MouseEvent<HTMLCanvasElement>) => {
    if (!session.remote_desktop_active) return;
    e.preventDefault();
    api.sendRemoteMouseButton(mapMouseButton(e.button), false).catch(() => {});
  };

  const handleWheel = (e: React.WheelEvent<HTMLCanvasElement>) => {
    if (!session.remote_desktop_active) return;
    e.preventDefault();
    const dir = activeSettings.invert_scroll ? -1 : 1;
    const sens = activeSettings.mouse_sensitivity;
    const dx = (-e.deltaX / 30) * dir * sens;
    const dy = (-e.deltaY / 30) * dir * sens;
    api.sendRemoteScroll(dx, dy).catch(() => {});
  };

  const handleKeyDown = (e: React.KeyboardEvent<HTMLDivElement>) => {
    if (!session.remote_desktop_active || !captureFocused) return;
    if (!activeSettings.capture_system_shortcuts && (e.metaKey || e.ctrlKey || e.altKey)) {
      return;
    }
    e.preventDefault();
    api.sendRemoteKey(e.code, true).catch(() => {});
  };

  const handleKeyUp = (e: React.KeyboardEvent<HTMLDivElement>) => {
    if (!session.remote_desktop_active || !captureFocused) return;
    if (!activeSettings.capture_system_shortcuts && (e.metaKey || e.ctrlKey || e.altKey)) {
      return;
    }
    e.preventDefault();
    api.sendRemoteKey(e.code, false).catch(() => {});
  };

  const modalOverrides: RemoteDesktopSettingsOverride | null =
    settingsModalTarget && settingsModalTarget !== "global"
      ? config.saved_devices.find((sd) => sd.id === settingsModalTarget.id)?.remote_overrides ??
        null
      : null;

  // =========================================================================
  // VIEW 1: ACTIVE REMOTE DESKTOP STREAMING VIEWER
  // =========================================================================
  if (session.connected && session.peer && session.remote_desktop_active) {
    const peerDisplays = session.peer.displays.length > 0 ? session.peer.displays : [];
    const isBorderless = activeSettings.display_mode === "borderless" && !isFullscreen;
    const cursorClass =
      activeSettings.cursor_style === "hidden"
        ? "cursor-none"
        : activeSettings.cursor_style === "default"
        ? "cursor-default"
        : "cursor-crosshair";
    const highLatencyWarning =
      activeSettings.show_warnings &&
      ((session.rtt_ms !== null && session.rtt_ms > 80) ||
        (hasFrame && fps > 0 && fps < Math.max(5, Math.floor(activeSettings.target_fps * 0.4))));

    return (
      <>
        <div
          ref={containerRef}
          tabIndex={0}
          onKeyDown={handleKeyDown}
          onKeyUp={handleKeyUp}
          onBlur={() => setCaptureFocused(false)}
          className={
            isBorderless
              ? "fixed inset-0 z-40 bg-[#0F141D] p-2.5 flex flex-col gap-2 outline-none"
              : "h-full flex flex-col gap-3 outline-none"
          }
        >
          {/* Slim Viewer Control Bar */}
          <div
            className={`px-3.5 py-2 rounded-xl flex flex-wrap items-center justify-between gap-2.5 shrink-0 border ${
              isBorderless
                ? "bg-[#161D2B] border-[#263145] text-white"
                : "bg-white border-[#D5DBE4] text-[#12161F]"
            }`}
          >
            <div className="flex items-center gap-2 flex-wrap">
              <button
                onClick={() => {
                  setHasFrame(false);
                  onStop();
                }}
                className="shrink-0 whitespace-nowrap px-3 py-1.5 rounded-lg bg-[#DC2626] hover:bg-[#B91C1C] text-white text-xs font-semibold flex items-center gap-1.5 transition-colors cursor-pointer"
              >
                <Square className="w-3.5 h-3.5" />
                {t.remote.stopStream}
              </button>

              {peerDisplays.length > 1 && (
                <select
                  value={displayIndex}
                  onChange={(e) => switchDisplayIndex(Number(e.target.value))}
                  className={`text-xs px-2.5 py-1.5 rounded-lg border ${
                    isBorderless
                      ? "border-[#2F3B52] bg-[#0F141D] text-slate-200"
                      : "border-[#D5DBE4] bg-[#F8FAFC] text-[#12161F]"
                  }`}
                >
                  {peerDisplays.map((d, idx) => (
                    <option key={d.id} value={idx}>
                      {d.is_primary ? "★ " : ""}
                      {d.name} ({d.width}×{d.height})
                    </option>
                  ))}
                </select>
              )}

              <button
                type="button"
                onClick={() =>
                  setSettingsModalTarget({
                    id: session.peer!.device_id,
                    name: session.peer!.name,
                    os: session.peer!.os,
                  })
                }
                className={`shrink-0 whitespace-nowrap px-3 py-1.5 rounded-lg border text-xs font-semibold flex items-center gap-1.5 transition-colors cursor-pointer ${
                  isBorderless
                    ? "border-[#2F3B52] bg-[#0F141D] text-slate-200 hover:bg-[#1E293B]"
                    : "border-[#D5DBE4] bg-[#F8FAFC] text-[#12161F] hover:bg-[#EEF1F5]"
                }`}
              >
                <Settings2 className="w-3.5 h-3.5 text-[#1E4BFF]" />
                <span>{isKo ? "이 기기 설정" : "Device Settings"}</span>
              </button>
            </div>

            <div className="flex items-center gap-2 flex-wrap">
              <div
                className={`flex items-center gap-1 rounded-lg p-1 ${
                  isBorderless ? "bg-[#0F141D]" : "bg-[#EEF1F5]"
                }`}
              >
                <Keyboard
                  className={`w-3.5 h-3.5 ml-1 ${
                    isBorderless ? "text-slate-400" : "text-[#647084]"
                  }`}
                />
                {[
                  { id: "ctrl_alt_del", label: "Ctrl+Alt+Del" },
                  { id: "alt_tab", label: "Alt+Tab" },
                  { id: "win_key", label: "Win/⌘" },
                  { id: "escape", label: "Esc" },
                ].map((k) => (
                  <button
                    key={k.id}
                    onClick={() => api.sendSpecialCombo(k.id).catch(() => {})}
                    className={`px-2 py-1 rounded text-[11px] font-medium transition-colors cursor-pointer ${
                      isBorderless
                        ? "text-slate-200 hover:bg-white/10"
                        : "text-[#4B5566] hover:bg-white hover:text-[#12161F]"
                    }`}
                  >
                    {k.label}
                  </button>
                ))}
              </div>

              <button
                onClick={toggleFullscreen}
                className={`p-1.5 rounded-lg border cursor-pointer ${
                  isBorderless
                    ? "border-[#2F3B52] text-slate-200 hover:bg-white/10"
                    : "border-[#D5DBE4] text-[#4B5566] hover:bg-[#F5F7FA]"
                }`}
                title={t.remote.fullscreen}
              >
                {isFullscreen ? (
                  <Minimize2 className="w-4 h-4" />
                ) : (
                  <Maximize2 className="w-4 h-4" />
                )}
              </button>
            </div>
          </div>

          {/* Stream Viewport */}
          <div
            className={`relative flex-1 rounded-xl display-bezel ${
              activeSettings.scale_mode === "fit" ? "overflow-hidden" : "overflow-auto"
            } flex items-center justify-center min-h-[420px]`}
          >
            {/* Left HUD Overlay */}
            {activeSettings.show_overlay && (
              <div className="absolute top-3 left-3 z-20 flex flex-wrap items-center gap-2 pointer-events-none">
                {activeSettings.show_stats_overlay && (
                  <div className="flex items-center gap-2.5 px-3 py-1.5 rounded-lg bg-[#0F141D]/85 backdrop-blur-md border border-white/12 text-[11px] text-slate-200 font-mono-code">
                    <span className="flex items-center gap-1.5 font-sans font-semibold text-white">
                      {session.is_wired ? (
                        <Cable className="w-3.5 h-3.5 text-[#34D399]" />
                      ) : (
                        <Wifi className="w-3.5 h-3.5 text-[#60A5FA]" />
                      )}
                      {session.peer.name}
                    </span>
                    <span className="text-white/20">|</span>
                    <span>{fps} FPS</span>
                    {kbps > 0 && (
                      <>
                        <span className="text-white/20">|</span>
                        <span>{(kbps / 1000).toFixed(1)} Mbps</span>
                      </>
                    )}
                    {session.transport_protocol && (
                      <>
                        <span className="text-white/20">|</span>
                        <span className="uppercase text-sky-300">{session.transport_protocol}</span>
                      </>
                    )}
                    {session.rtt_ms !== null && (
                      <>
                        <span className="text-white/20">|</span>
                        <span>
                          {session.rtt_ms} ms
                          {session.jitter_ms != null && session.jitter_ms > 0
                            ? ` ±${session.jitter_ms}`
                            : ""}
                        </span>
                      </>
                    )}
                    {resolution && (
                      <>
                        <span className="text-white/20">|</span>
                        <span>
                          {resolution.w}×{resolution.h}
                        </span>
                      </>
                    )}
                  </div>
                )}

                {activeSettings.show_toolbar_hints && captureFocused && (
                  <div className="px-2.5 py-1.5 rounded-lg bg-[#0D9F6E]/90 text-white text-[11px] font-semibold">
                    {t.remote.keyboardActive}
                  </div>
                )}

                {highLatencyWarning && (
                  <div className="px-2.5 py-1.5 rounded-lg bg-[#D97706]/90 text-white text-[11px] font-semibold flex items-center gap-1.5">
                    <AlertTriangle className="w-3.5 h-3.5" />
                    <span>
                      {isKo ? "네트워크 지연 / 프레임 저하 감지" : "High latency or low FPS"}
                    </span>
                  </div>
                )}
              </div>
            )}

            {/* Right Advanced Performance Metrics Panel */}
            {activeSettings.show_perf_metrics && (
              <div className="absolute top-3 right-3 z-20 px-3 py-2.5 rounded-lg bg-[#0F141D]/88 backdrop-blur-md border border-white/12 text-[11px] text-slate-200 font-mono-code space-y-1 pointer-events-none min-w-[190px]">
                <div className="text-[10px] font-sans font-bold text-slate-400 pb-1 border-b border-white/10">
                  {isKo ? "스트리밍 성능 지표" : "Streaming Telemetry"}
                </div>
                <div className="flex justify-between gap-4">
                  <span className="text-slate-400">FPS</span>
                  <span>
                    {fps} / {activeSettings.target_fps}
                  </span>
                </div>
                <div className="flex justify-between gap-4">
                  <span className="text-slate-400">Bitrate</span>
                  <span>
                    {(kbps / 1000).toFixed(1)} Mbps
                    {activeSettings.bitrate_mbps > 0 ? ` / ${activeSettings.bitrate_mbps}M` : ""}
                  </span>
                </div>
                <div className="flex justify-between gap-4">
                  <span className="text-slate-400">RTT / Jitter / Decode</span>
                  <span>
                    {session.rtt_ms ?? "—"}ms / ±{session.jitter_ms ?? 0}ms / {decodeMs}ms
                  </span>
                </div>
                <div className="flex justify-between gap-4">
                  <span className="text-slate-400">Transport</span>
                  <span className="uppercase">
                    {session.transport_protocol ?? "tcp"} · {session.link_quality ?? "—"}
                  </span>
                </div>
                <div className="flex justify-between gap-4">
                  <span className="text-slate-400">Pipeline</span>
                  <span>
                    {activeSettings.video_decoder} · {activeSettings.renderer}
                  </span>
                </div>
              </div>
            )}

            <canvas
              ref={canvasRef}
              onContextMenu={(e) => e.preventDefault()}
              onMouseMove={handleMouseMove}
              onMouseDown={handleMouseDown}
              onMouseUp={handleMouseUp}
              onWheel={handleWheel}
              className={`${
                activeSettings.scale_mode === "fit"
                  ? "max-w-full max-h-full object-contain"
                  : "max-w-none"
              } ${hasFrame ? "opacity-100" : "opacity-0"} select-none ${cursorClass}`}
            />

            {!hasFrame && (
              <div className="absolute inset-0 flex flex-col items-center justify-center text-slate-400 gap-2 pointer-events-none">
                <div className="w-6 h-6 border-2 border-[#4F74FF] border-t-transparent rounded-full animate-spin" />
                <span className="text-xs">{t.remote.waitingFrame}</span>
              </div>
            )}
          </div>
        </div>

        <RemoteDesktopSettingsModal
          open={settingsModalTarget !== null}
          lang={lang}
          targetDevice={settingsModalTarget === "global" ? null : settingsModalTarget}
          globalSettings={globalSettings}
          deviceOverrides={modalOverrides}
          onSaveGlobal={handleSaveGlobalSettings}
          onSaveDeviceOverrides={handleSaveDeviceOverrides}
          onClose={() => setSettingsModalTarget(null)}
        />
      </>
    );
  }

  // =========================================================================
  // VIEW 2: SAVED DEVICES HUB + GLOBAL/PER-DEVICE SETTINGS
  // =========================================================================
  const unsavedOnlinePeers = peers.filter(
    (p) => !config.saved_devices.some((sd) => sd.id === p.device_id)
  );

  return (
    <div className="space-y-5 max-w-5xl mx-auto">
      {/* Header */}
      <div className="flex flex-wrap items-end justify-between gap-3">
        <div>
          <h2 className="font-display text-[22px] font-bold tracking-tight text-[#12161F]">
            {t.remote.viewerTitle}
          </h2>
          <p className="text-[13px] text-[#4B5566] mt-0.5">
            {isKo
              ? "저장된 기기 선택 시 원격 데스크톱 즉시 시작, 기기별 개별 설정 지원"
              : "Launch Remote Desktop on any saved device or customize per-device settings"}
          </p>
        </div>

        <button
          type="button"
          onClick={() => setSettingsModalTarget("global")}
          title={isKo ? "원격 데스크톱 설정" : "Remote Desktop Settings"}
          aria-label={isKo ? "원격 데스크톱 설정" : "Remote Desktop Settings"}
          className="shrink-0 p-2.5 rounded-lg bg-white hover:bg-[#EEF1F5] border border-[#D5DBE4] text-[#12161F] transition-colors cursor-pointer"
        >
          <Settings className="w-4.5 h-4.5" />
        </button>
      </div>

      {/* Saved Devices Remote Hub Grid */}
      <section className="space-y-3">
        <div className="flex items-center justify-between">
          <h3 className="text-sm font-bold text-[#12161F]">
            {isKo
              ? `내 저장된 기기 (${config.saved_devices.length})`
              : `My Saved Devices (${config.saved_devices.length})`}
          </h3>
          <button
            type="button"
            onClick={onGoToDevices}
            className="text-xs font-semibold text-[#4B5566] hover:text-[#12161F] flex items-center gap-1 cursor-pointer"
          >
            <Plus className="w-3.5 h-3.5" />
            <span>{isKo ? "기기 추가 / 관리" : "Manage Devices"}</span>
          </button>
        </div>

        {config.saved_devices.length === 0 ? (
          <div className="console-plate py-12 px-6 text-center space-y-3">
            <div className="w-12 h-12 rounded-xl bg-[#EEF1F5] border border-[#D5DBE4] text-[#4B5566] flex items-center justify-center mx-auto">
              <Monitor className="w-6 h-6" />
            </div>
            <h4 className="font-display text-base font-bold text-[#12161F]">
              {isKo ? "저장된 기기 없음" : "No Saved Devices Yet"}
            </h4>
            <p className="text-xs text-[#647084] max-w-md mx-auto leading-relaxed">
              {isKo
                ? "기기 및 연결 탭에서 연결하거나 기기를 추가하면 이곳에 자동 표시"
                : "Connect to a PC once or add a device in the Devices tab to see it here."}
            </p>
            <button
              type="button"
              onClick={onGoToDevices}
              className="px-4 py-2 rounded-lg bg-[#1E4BFF] hover:bg-[#143CE0] text-white text-xs font-semibold transition-colors cursor-pointer"
            >
              {t.remote.goToDevices}
            </button>
          </div>
        ) : (
          <div className="grid grid-cols-1 md:grid-cols-2 gap-4">
            {config.saved_devices.map((sd) => {
              const livePeer = peers.find((p) => p.device_id === sd.id);
              const connectedToThis = session.connected && session.peer?.device_id === sd.id;
              const isOnline = connectedToThis || Boolean(livePeer);
              const liveBadge = livePeer ? transportBadgeStyle(livePeer.best_transport) : null;
              const isLaunching = launchingDeviceId === sd.id;

              return (
                <div
                  key={sd.id}
                  className={`console-plate overflow-hidden flex flex-col justify-between ${
                    connectedToThis ? "ring-1 ring-[#1E4BFF]" : ""
                  }`}
                >
                  {/* Dark-Glass Display Header */}
                  <div className="display-bezel px-4 py-3.5 flex items-center justify-between gap-3">
                    <div className="flex items-center gap-3 min-w-0">
                      <div className="relative w-10 h-10 rounded-lg bg-white/10 text-white flex items-center justify-center shrink-0">
                        {sd.os === "macos" ? (
                          <Laptop className="w-5 h-5" />
                        ) : (
                          <Monitor className="w-5 h-5" />
                        )}
                        <span
                          className={`absolute -top-1 -right-1 w-2.5 h-2.5 rounded-full border-2 border-[#0F141D] ${
                            isOnline ? "bg-[#34D399]" : "bg-slate-500"
                          }`}
                        />
                      </div>
                      <div className="min-w-0">
                        <div className="text-[14px] font-bold text-white truncate">{sd.name}</div>
                        <div className="text-[11px] text-slate-400 font-mono-code truncate mt-0.5">
                          {sd.addresses[0] ?? (sd.os === "macos" ? "macOS" : "Windows")}
                        </div>
                      </div>
                    </div>

                    <div className="flex flex-col items-end gap-1 shrink-0">
                      {connectedToThis ? (
                        <span className="text-[10.5px] font-semibold px-2 py-0.5 rounded bg-[#0D9F6E]/20 text-[#34D399] border border-[#0D9F6E]/40">
                          {isKo ? "연결됨" : "Connected"}
                        </span>
                      ) : liveBadge ? (
                        <span
                          className={`inline-flex items-center gap-1 text-[10px] font-semibold px-2 py-0.5 rounded border ${liveBadge.className}`}
                        >
                          {liveBadge.isWired ? (
                            <Cable className="w-2.5 h-2.5" />
                          ) : (
                            <Wifi className="w-2.5 h-2.5" />
                          )}
                          {liveBadge.isWired
                            ? t.devices.wiredShort
                            : t.transport[livePeer!.best_transport]}
                        </span>
                      ) : (
                        <span className="text-[10.5px] font-medium px-2 py-0.5 rounded bg-white/10 text-slate-400">
                          {t.devices.offlineBadge}
                        </span>
                      )}
                    </div>
                  </div>

                  {/* Clean Action Row */}
                  <div className="p-3.5 bg-white">
                    <div className="flex items-center gap-2">
                      <button
                        type="button"
                        onClick={() =>
                          setSettingsModalTarget({ id: sd.id, name: sd.name, os: sd.os })
                        }
                        title={isKo ? "개별 설정" : "Device Settings"}
                        aria-label={isKo ? "개별 설정" : "Device Settings"}
                        className="shrink-0 p-2 rounded-lg border border-[#D5DBE4] bg-white hover:bg-[#F5F7FA] text-[#4B5566] hover:text-[#12161F] transition-colors cursor-pointer"
                      >
                        <Settings className="w-4 h-4" />
                      </button>

                      <button
                        type="button"
                        disabled={busy || isLaunching}
                        onClick={() => launchRemoteForSavedDevice(sd)}
                        className="flex-1 whitespace-nowrap px-4 py-2 rounded-lg bg-[#1E4BFF] hover:bg-[#143CE0] disabled:opacity-50 text-white text-xs font-semibold flex items-center justify-center gap-1.5 transition-colors cursor-pointer"
                      >
                        <Play className="w-3.5 h-3.5" />
                        <span>
                          {isLaunching
                            ? isKo
                              ? "연결 중…"
                              : "Connecting…"
                            : isKo
                            ? "연결"
                            : "Connect"}
                        </span>
                      </button>
                    </div>
                  </div>
                </div>
              );
            })}
          </div>
        )}
      </section>

      {/* Nearby Unsaved Online Peers (Quick Launch & Per-Device Settings) */}
      {unsavedOnlinePeers.length > 0 && (
        <section className="space-y-3 pt-1">
          <div className="flex items-center gap-2">
            <Radio className="w-4 h-4 text-[#0D9F6E]" />
            <h3 className="text-sm font-bold text-[#12161F]">
              {isKo
                ? `주변에서 발견된 기기 (${unsavedOnlinePeers.length})`
                : `Nearby Discovered Devices (${unsavedOnlinePeers.length})`}
            </h3>
          </div>

          <div className="grid grid-cols-1 md:grid-cols-2 gap-3.5">
            {unsavedOnlinePeers.map((peer) => {
              const badge = transportBadgeStyle(peer.best_transport);
              const isLaunching = launchingDeviceId === peer.device_id;
              return (
                <div
                  key={peer.device_id}
                  className="console-plate p-4 flex items-center justify-between gap-3"
                >
                  <div className="flex items-center gap-3 min-w-0">
                    <div className="w-9 h-9 rounded-lg bg-[#EEF1F5] border border-[#D5DBE4] text-[#12161F] flex items-center justify-center shrink-0">
                      {peer.os === "macos" ? (
                        <Laptop className="w-4 h-4" />
                      ) : (
                        <Monitor className="w-4 h-4" />
                      )}
                    </div>
                    <div className="min-w-0">
                      <div className="flex items-center gap-1.5">
                        <span className="text-[13px] font-bold text-[#12161F] truncate">
                          {peer.name}
                        </span>
                        <span
                          className={`text-[10px] font-semibold px-1.5 py-0.5 rounded border shrink-0 ${badge.className}`}
                        >
                          {t.transport[peer.best_transport]}
                        </span>
                      </div>
                      <div className="text-[11px] font-mono-code text-[#647084] truncate mt-0.5">
                        {peer.endpoints[0]?.ip ?? ""}
                      </div>
                    </div>
                  </div>

                  <div className="flex items-center gap-1.5 shrink-0">
                    <button
                      type="button"
                      onClick={() =>
                        setSettingsModalTarget({
                          id: peer.device_id,
                          name: peer.name,
                          os: peer.os,
                        })
                      }
                      className="p-2 rounded-lg border border-[#D5DBE4] bg-white hover:bg-[#F5F7FA] text-[#4B5566] hover:text-[#12161F] cursor-pointer"
                      title={isKo ? "개별 설정" : "Device Settings"}
                      aria-label={isKo ? "개별 설정" : "Device Settings"}
                    >
                      <Settings className="w-4 h-4" />
                    </button>
                    <button
                      type="button"
                      disabled={busy || isLaunching}
                      onClick={() => launchRemoteForNearbyPeer(peer)}
                      className="px-3.5 py-2 rounded-lg bg-[#1E4BFF] hover:bg-[#143CE0] disabled:opacity-50 text-white text-xs font-semibold flex items-center gap-1 cursor-pointer"
                    >
                      <Play className="w-3.5 h-3.5" />
                      <span>{isKo ? "연결" : "Connect"}</span>
                    </button>
                  </div>
                </div>
              );
            })}
          </div>
        </section>
      )}

      {/* Global / Per-Device 6-Category Settings Modal */}
      <RemoteDesktopSettingsModal
        open={settingsModalTarget !== null}
        lang={lang}
        targetDevice={settingsModalTarget === "global" ? null : settingsModalTarget}
        globalSettings={globalSettings}
        deviceOverrides={modalOverrides}
        onSaveGlobal={handleSaveGlobalSettings}
        onSaveDeviceOverrides={handleSaveDeviceOverrides}
        onClose={() => setSettingsModalTarget(null)}
      />
    </div>
  );
};
