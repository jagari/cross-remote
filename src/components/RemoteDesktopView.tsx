import React, { useEffect, useRef, useState } from "react";
import {
  Cable,
  Keyboard,
  Maximize2,
  Minimize2,
  Monitor,
  Play,
  Square,
  Wifi,
} from "lucide-react";
import { api, isTauriRuntime } from "../api";
import type { Translations } from "../i18n";
import type {
  MouseButton,
  RemoteFrameMeta,
  RemoteVideoConfig,
  SessionSnapshot,
} from "../types";

interface RemoteDesktopViewProps {
  session: SessionSnapshot;
  videoConfig: RemoteVideoConfig;
  t: Translations;
  onStart: (cfg: RemoteVideoConfig) => Promise<void>;
  onUpdateVideo: (cfg: RemoteVideoConfig) => Promise<void>;
  onStop: () => Promise<void>;
  onGoToDevices: () => void;
}

export const RemoteDesktopView: React.FC<RemoteDesktopViewProps> = ({
  session,
  videoConfig,
  t,
  onStart,
  onUpdateVideo,
  onStop,
  onGoToDevices,
}) => {
  const [cfg, setCfg] = useState<RemoteVideoConfig>(videoConfig);
  const [scaleMode, setScaleMode] = useState<"fit" | "actual">("fit");
  const [isFullscreen, setIsFullscreen] = useState(false);
  const [hasFrame, setHasFrame] = useState(false);
  const [resolution, setResolution] = useState<{ w: number; h: number } | null>(null);
  const [fps, setFps] = useState(0);
  const [kbps, setKbps] = useState(0);
  const [captureFocused, setCaptureFocused] = useState(false);

  const containerRef = useRef<HTMLDivElement>(null);
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const lastMoveAt = useRef(0);
  const frameCountRef = useRef(0);
  const byteCountRef = useRef(0);

  useEffect(() => {
    setCfg(videoConfig);
  }, [videoConfig]);

  // Zero-Base64 binary frame pipeline:
  // 1) Receives tiny 40-byte `remote-frame-meta` event
  // 2) Fetches raw JPEG bytes directly as ArrayBuffer via Tauri binary IPC
  // 3) Decodes off-main-thread with `createImageBitmap` and paints to `<canvas>`
  // 4) Automatically skips stale frames if a newer one arrived during decode (zero backlog!)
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
            ctx?.drawImage(bitmap, 0, 0);
          }
          bitmap.close();

          frameCountRef.current += 1;
          byteCountRef.current += buf.byteLength;
          setHasFrame(true);
          setResolution((prev) =>
            prev && prev.w === activeMeta.width && prev.h === activeMeta.height
              ? prev
              : { w: activeMeta.width, h: activeMeta.height }
          );
        } catch {
          // ignore transient frame decode error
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

  const applyVideoPatch = async (patch: Partial<RemoteVideoConfig>) => {
    const next = { ...cfg, ...patch };
    setCfg(next);
    if (session.remote_desktop_active) {
      await onUpdateVideo(next);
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
      api.sendRemoteMouseAbs(coords.xNorm, coords.yNorm, cfg.display_index).catch(() => {});
    }
  };

  const handleMouseDown = (e: React.MouseEvent<HTMLCanvasElement>) => {
    if (!session.remote_desktop_active) return;
    e.preventDefault();
    containerRef.current?.focus();
    setCaptureFocused(true);
    const coords = computeNormalizedCoords(e);
    if (coords) {
      api.sendRemoteMouseAbs(coords.xNorm, coords.yNorm, cfg.display_index).catch(() => {});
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
    const dx = -e.deltaX / 30;
    const dy = -e.deltaY / 30;
    api.sendRemoteScroll(dx, dy).catch(() => {});
  };

  const handleKeyDown = (e: React.KeyboardEvent<HTMLDivElement>) => {
    if (!session.remote_desktop_active || !captureFocused) return;
    e.preventDefault();
    api.sendRemoteKey(e.code, true).catch(() => {});
  };

  const handleKeyUp = (e: React.KeyboardEvent<HTMLDivElement>) => {
    if (!session.remote_desktop_active || !captureFocused) return;
    e.preventDefault();
    api.sendRemoteKey(e.code, false).catch(() => {});
  };

  if (!session.connected || !session.peer) {
    return (
      <div className="max-w-3xl mx-auto mt-16 apple-card p-10 text-center space-y-4">
        <div className="w-14 h-14 rounded-2xl bg-blue-50 text-blue-600 flex items-center justify-center mx-auto">
          <Monitor className="w-7 h-7" />
        </div>
        <h2 className="text-xl font-semibold text-slate-900">{t.remote.viewerTitle}</h2>
        <p className="text-sm text-slate-500 max-w-md mx-auto">
          {t.remote.viewerEmptyDesc}
        </p>
        <button
          onClick={onGoToDevices}
          className="px-5 py-2.5 rounded-xl bg-blue-600 hover:bg-blue-700 text-white text-xs font-semibold transition cursor-pointer"
        >
          {t.remote.goToDevices}
        </button>
      </div>
    );
  }

  const peerDisplays = session.peer.displays.length > 0 ? session.peer.displays : [];

  return (
    <div
      ref={containerRef}
      tabIndex={0}
      onKeyDown={handleKeyDown}
      onKeyUp={handleKeyUp}
      onBlur={() => setCaptureFocused(false)}
      className="h-full flex flex-col gap-3 outline-none"
    >
      {/* Top Toolbar */}
      <div className="apple-card px-4 py-2.5 flex flex-wrap items-center justify-between gap-3 shrink-0">
        <div className="flex items-center gap-2.5 flex-wrap">
          {!session.remote_desktop_active ? (
            <button
              onClick={() => onStart(cfg)}
              className="px-3.5 py-1.5 rounded-lg bg-blue-600 hover:bg-blue-700 text-white text-xs font-semibold flex items-center gap-1.5 transition cursor-pointer"
            >
              <Play className="w-3.5 h-3.5" />
              {t.remote.startStream}
            </button>
          ) : (
            <button
              onClick={() => {
                setHasFrame(false);
                onStop();
              }}
              className="px-3.5 py-1.5 rounded-lg bg-red-600 hover:bg-red-700 text-white text-xs font-semibold flex items-center gap-1.5 transition cursor-pointer"
            >
              <Square className="w-3.5 h-3.5" />
              {t.remote.stopStream}
            </button>
          )}

          {peerDisplays.length > 1 && (
            <select
              value={cfg.display_index}
              onChange={(e) => applyVideoPatch({ display_index: Number(e.target.value) })}
              className="text-xs px-2.5 py-1.5 rounded-lg border border-slate-200 bg-slate-50 text-slate-700"
            >
              {peerDisplays.map((d, idx) => (
                <option key={d.id} value={idx}>
                  {d.is_primary ? "★ " : ""}
                  {d.name} ({d.width}×{d.height})
                </option>
              ))}
            </select>
          )}

          <select
            value={cfg.target_fps}
            onChange={(e) => applyVideoPatch({ target_fps: Number(e.target.value) })}
            className="text-xs px-2 py-1.5 rounded-lg border border-slate-200 bg-slate-50 text-slate-700"
          >
            <option value={15}>15 FPS</option>
            <option value={30}>30 FPS</option>
            <option value={60}>60 FPS</option>
          </select>

          <select
            value={cfg.quality}
            onChange={(e) => applyVideoPatch({ quality: Number(e.target.value) })}
            className="text-xs px-2 py-1.5 rounded-lg border border-slate-200 bg-slate-50 text-slate-700"
          >
            <option value={45}>{t.remote.fastQuality}</option>
            <option value={70}>{t.remote.balancedQuality}</option>
            <option value={88}>{t.remote.ultraQuality}</option>
          </select>

          <select
            value={cfg.max_width}
            onChange={(e) => applyVideoPatch({ max_width: Number(e.target.value) })}
            className="text-xs px-2 py-1.5 rounded-lg border border-slate-200 bg-slate-50 text-slate-700"
          >
            <option value={1280}>720p (1280px)</option>
            <option value={1600}>HD+ (1600px)</option>
            <option value={1920}>1080p (1920px)</option>
            <option value={2560}>QHD (2560px)</option>
            <option value={0}>{t.remote.nativeRes}</option>
          </select>
        </div>

        <div className="flex items-center gap-2">
          <div className="flex items-center gap-1 bg-slate-100 rounded-lg p-1">
            <Keyboard className="w-3.5 h-3.5 text-slate-500 ml-1" />
            {[
              { id: "ctrl_alt_del", label: "Ctrl+Alt+Del" },
              { id: "alt_tab", label: "Alt+Tab" },
              { id: "win_key", label: "Win/⌘" },
              { id: "escape", label: "Esc" },
            ].map((k) => (
              <button
                key={k.id}
                disabled={!session.remote_desktop_active}
                onClick={() => api.sendSpecialCombo(k.id).catch(() => {})}
                className="px-2 py-1 rounded-md text-[11px] font-medium text-slate-700 hover:bg-white disabled:opacity-40 transition cursor-pointer"
              >
                {k.label}
              </button>
            ))}
          </div>

          <button
            onClick={() => setScaleMode((m) => (m === "fit" ? "actual" : "fit"))}
            className="px-2.5 py-1.5 rounded-lg border border-slate-200 text-xs font-medium text-slate-700 hover:bg-slate-50 cursor-pointer"
          >
            {scaleMode === "fit" ? t.remote.fit : t.remote.actual}
          </button>

          <button
            onClick={toggleFullscreen}
            className="p-1.5 rounded-lg border border-slate-200 text-slate-700 hover:bg-slate-50 cursor-pointer"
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
          scaleMode === "fit" ? "overflow-hidden" : "overflow-auto"
        } flex items-center justify-center min-h-[440px]`}
      >
        <div className="absolute top-3 left-3 z-20 flex items-center gap-2.5 px-3 py-1.5 rounded-lg bg-[#0F141D]/85 backdrop-blur-md border border-white/12 text-[11px] text-slate-200 font-mono-code pointer-events-none">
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
          {session.rtt_ms !== null && (
            <>
              <span className="text-white/20">|</span>
              <span>{session.rtt_ms} ms</span>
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
          {captureFocused && (
            <>
              <span className="text-white/20">|</span>
              <span className="text-[#34D399] font-sans font-semibold">
                {t.remote.keyboardActive}
              </span>
            </>
          )}
        </div>

        {!session.remote_desktop_active ? (
          <div className="text-center space-y-3 p-8">
            <Monitor className="w-11 h-11 text-slate-500 mx-auto" />
            <p className="text-sm font-semibold text-slate-200">
              {t.remote.readyToStream(session.peer.name)}
            </p>
            <p className="text-xs text-slate-400 max-w-sm">{t.remote.readyDesc}</p>
            <button
              onClick={() => onStart(cfg)}
              className="px-5 py-2.5 rounded-lg bg-[#1E4BFF] hover:bg-[#143CE0] text-white text-xs font-semibold transition-colors cursor-pointer"
            >
              {t.remote.startRemoteBtn}
            </button>
          </div>
        ) : (
          <canvas
            ref={canvasRef}
            onContextMenu={(e) => e.preventDefault()}
            onMouseMove={handleMouseMove}
            onMouseDown={handleMouseDown}
            onMouseUp={handleMouseUp}
            onWheel={handleWheel}
            className={`${
              scaleMode === "fit" ? "max-w-full max-h-full object-contain" : "max-w-none"
            } ${hasFrame ? "opacity-100" : "opacity-0"} select-none cursor-crosshair`}
          />
        )}

        {session.remote_desktop_active && !hasFrame && (
          <div className="absolute inset-0 flex flex-col items-center justify-center text-slate-400 gap-2 pointer-events-none">
            <div className="w-6 h-6 border-2 border-blue-500 border-t-transparent rounded-full animate-spin" />
            <span className="text-xs">{t.remote.waitingFrame}</span>
          </div>
        )}
      </div>
    </div>
  );
};
