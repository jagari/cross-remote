import React, { useRef, useState } from "react";
import {
  ArrowDown,
  ArrowLeft,
  ArrowRight,
  ArrowUp,
  Check,
  GripHorizontal,
  Laptop,
  Lock,
  Monitor,
  MousePointerClick,
  RefreshCw,
  Unlock,
} from "lucide-react";
import type { Translations } from "../i18n";
import type {
  AppConfig,
  DeviceProfile,
  DisplayInfo,
  EdgeDirection,
  PeerPlacement,
  SessionSnapshot,
} from "../types";

interface DisplayLayoutEditorProps {
  profile: DeviceProfile;
  config: AppConfig;
  session: SessionSnapshot;
  t: Translations;
  onUpdateConfig: (cfg: AppConfig) => Promise<void>;
  onForceSwitch: (edge: EdgeDirection, targetDisplayId?: number | null) => Promise<void>;
}

const EDGES: { dir: EdgeDirection; icon: React.ComponentType<{ className?: string }> }[] = [
  { dir: "left", icon: ArrowLeft },
  { dir: "right", icon: ArrowRight },
  { dir: "top", icon: ArrowUp },
  { dir: "bottom", icon: ArrowDown },
];

export const DisplayLayoutEditor: React.FC<DisplayLayoutEditorProps> = ({
  profile,
  config,
  session,
  t,
  onUpdateConfig,
  onForceSwitch,
}) => {
  const activePeerId =
    session.peer?.device_id ??
    config.trusted_peers[0]?.device_id ??
    "default-peer";
  const activePeerName =
    session.peer?.name ??
    config.trusted_peers[0]?.name ??
    "Windows Desktop";
  const activePeerOs =
    session.peer?.os ??
    config.trusted_peers[0]?.os ??
    (profile.os === "macos" ? "windows" : "macos");

  const localDisplays = profile.displays;
  const peerDisplays = session.peer?.displays ?? [];

  const currentPlacement: PeerPlacement =
    config.placements.find((p) => p.peer_device_id === activePeerId) ?? {
      peer_device_id: activePeerId,
      edge: "right",
      offset_ratio: 0,
      local_display_id: null,
      target_display_id: null,
    };

  const patchPlacement = async (patch: Partial<PeerPlacement>) => {
    const others = config.placements.filter((p) => p.peer_device_id !== activePeerId);
    const nextPlacement: PeerPlacement = {
      ...currentPlacement,
      ...patch,
      peer_device_id: activePeerId,
    };
    await onUpdateConfig({
      ...config,
      placements: [...others, nextPlacement],
    });
  };

  const updateEdgeConfig = async (patch: Partial<AppConfig["edge_switch"]>) => {
    await onUpdateConfig({
      ...config,
      edge_switch: { ...config.edge_switch, ...patch },
    });
  };

  const effectiveLocalId =
    currentPlacement.local_display_id ??
    localDisplays.find((d) => d.is_primary)?.id ??
    localDisplays[0]?.id ??
    null;

  const effectiveTargetId =
    currentPlacement.target_display_id ??
    peerDisplays.find((d) => d.is_primary)?.id ??
    peerDisplays[0]?.id ??
    null;

  // Pointer-event drag & drop state (conflict-free with Tauri native file drag-and-drop)
  const canvasRef = useRef<HTMLDivElement>(null);
  const [dragState, setDragState] = useState<{
    pointerId: number;
    startClientX: number;
    startClientY: number;
    x: number;
    y: number;
    dragging: boolean;
    hoverEdge: EdgeDirection;
  } | null>(null);

  const computeNearestEdge = (clientX: number, clientY: number): EdgeDirection => {
    const rect = canvasRef.current?.getBoundingClientRect();
    if (!rect) return currentPlacement.edge;
    const cx = rect.left + rect.width / 2;
    const cy = rect.top + rect.height / 2;
    // Normalize by canvas aspect ratio so diagonal quadrants match the 3x3 visual grid
    const nx = (clientX - cx) / Math.max(1, rect.width / 2);
    const ny = (clientY - cy) / Math.max(1, rect.height / 2);
    if (Math.abs(nx) >= Math.abs(ny)) {
      return nx >= 0 ? "right" : "left";
    }
    return ny >= 0 ? "bottom" : "top";
  };

  const handlePeerPointerDown = (e: React.PointerEvent) => {
    if (e.button !== 0) return;
    // Don't hijack clicks on inner multi-monitor sub-buttons
    if ((e.target as HTMLElement).closest("button")) return;
    const rect = canvasRef.current?.getBoundingClientRect();
    if (!rect) return;
    e.preventDefault();
    (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
    setDragState({
      pointerId: e.pointerId,
      startClientX: e.clientX,
      startClientY: e.clientY,
      x: e.clientX - rect.left,
      y: e.clientY - rect.top,
      dragging: false,
      hoverEdge: currentPlacement.edge,
    });
  };

  const handlePeerPointerMove = (e: React.PointerEvent) => {
    if (!dragState || e.pointerId !== dragState.pointerId) return;
    const rect = canvasRef.current?.getBoundingClientRect();
    if (!rect) return;
    const dist = Math.hypot(
      e.clientX - dragState.startClientX,
      e.clientY - dragState.startClientY
    );
    const dragging = dragState.dragging || dist > 6;
    if (!dragging) return;
    const hoverEdge = computeNearestEdge(e.clientX, e.clientY);
    setDragState((prev) =>
      prev
        ? {
            ...prev,
            dragging: true,
            x: Math.max(24, Math.min(rect.width - 24, e.clientX - rect.left)),
            y: Math.max(24, Math.min(rect.height - 24, e.clientY - rect.top)),
            hoverEdge,
          }
        : null
    );
  };

  const handlePeerPointerUp = (e: React.PointerEvent) => {
    if (!dragState || e.pointerId !== dragState.pointerId) return;
    if ((e.currentTarget as HTMLElement).hasPointerCapture(e.pointerId)) {
      (e.currentTarget as HTMLElement).releasePointerCapture(e.pointerId);
    }
    const finalEdge = computeNearestEdge(e.clientX, e.clientY);
    const wasDragging = dragState.dragging;
    setDragState(null);
    if (wasDragging && finalEdge !== currentPlacement.edge) {
      void patchPlacement({ edge: finalEdge });
    }
  };

  const isDraggingPeer = Boolean(dragState?.dragging);
  const dragHoverEdge = isDraggingPeer ? dragState!.hoverEdge : null;

  return (
    <div className="space-y-6 max-w-5xl mx-auto">
      <div className="flex flex-wrap items-end justify-between gap-4">
        <div>
          <div className="flex items-center gap-2.5">
            <h2 className="font-display text-[22px] font-bold tracking-tight text-[#12161F]">
              {t.layout.title}
            </h2>
            {session.connected && (
              <span className="inline-flex items-center gap-1 text-[11px] font-semibold px-2.5 py-0.5 rounded-md bg-[#ECFDF5] text-[#047857] border border-[#A7F3D0]">
                <RefreshCw className="w-3 h-3" />
                {t.layout.syncBadge}
              </span>
            )}
          </div>
          <p className="text-[13px] text-[#4B5566] mt-0.5">{t.layout.subtitle}</p>
        </div>

        <div className="flex items-center gap-2">
          <button
            onClick={() => updateEdgeConfig({ locked: !config.edge_switch.locked })}
            className={`px-3.5 py-2 rounded-lg text-xs font-semibold flex items-center gap-1.5 border transition-colors cursor-pointer ${
              config.edge_switch.locked
                ? "bg-[#FFFBEB] text-[#92400E] border-[#FDE68A]"
                : "bg-white text-[#4B5566] border-[#D5DBE4] hover:bg-[#F5F7FA]"
            }`}
          >
            {config.edge_switch.locked ? (
              <>
                <Lock className="w-3.5 h-3.5" /> {t.layout.screenLocked}
              </>
            ) : (
              <>
                <Unlock className="w-3.5 h-3.5" /> {t.layout.lockToScreen}
              </>
            )}
          </button>

          {session.connected && (
            <button
              onClick={() =>
                onForceSwitch(currentPlacement.edge, currentPlacement.target_display_id)
              }
              className="px-4 py-2 rounded-lg bg-[#1E4BFF] hover:bg-[#143CE0] text-white text-xs font-semibold flex items-center gap-1.5 transition-colors cursor-pointer"
            >
              <MousePointerClick className="w-3.5 h-3.5" />
              {t.layout.testHandoff}
            </button>
          )}
        </div>
      </div>

      {/* Spatial Desk Layout Canvas (Click OR Drag-and-Drop) */}
      <section className="console-plate p-4">
        <div
          ref={canvasRef}
          className={`relative rounded-lg bg-[#E5E9F0] desk-grid border border-[#D5DBE4] min-h-[348px] py-6 px-3 flex items-center justify-center overflow-hidden select-none ${
            isDraggingPeer ? "cursor-grabbing" : ""
          }`}
        >
          <div className="relative z-10 grid grid-cols-3 grid-rows-3 gap-3 items-center justify-items-center w-full max-w-[600px]">
            {/* Top Slot */}
            <div className="col-start-2 row-start-1 w-full flex justify-center">
              <EdgeSlot
                dir="top"
                dirLabel={t.layout.dirLabels.top}
                active={currentPlacement.edge === "top"}
                isDragOrigin={isDraggingPeer && currentPlacement.edge === "top"}
                isDropTarget={dragHoverEdge === "top"}
                peerName={activePeerName}
                peerOs={activePeerOs}
                peerDisplays={peerDisplays}
                selectedTargetId={effectiveTargetId}
                t={t}
                onSelect={() => patchPlacement({ edge: "top" })}
                onSelectPeerMonitor={(id) => patchPlacement({ target_display_id: id })}
                onPointerDown={handlePeerPointerDown}
                onPointerMove={handlePeerPointerMove}
                onPointerUp={handlePeerPointerUp}
              />
            </div>

            {/* Left Slot */}
            <div className="col-start-1 row-start-2 w-full flex justify-center">
              <EdgeSlot
                dir="left"
                dirLabel={t.layout.dirLabels.left}
                active={currentPlacement.edge === "left"}
                isDragOrigin={isDraggingPeer && currentPlacement.edge === "left"}
                isDropTarget={dragHoverEdge === "left"}
                peerName={activePeerName}
                peerOs={activePeerOs}
                peerDisplays={peerDisplays}
                selectedTargetId={effectiveTargetId}
                t={t}
                onSelect={() => patchPlacement({ edge: "left" })}
                onSelectPeerMonitor={(id) => patchPlacement({ target_display_id: id })}
                onPointerDown={handlePeerPointerDown}
                onPointerMove={handlePeerPointerMove}
                onPointerUp={handlePeerPointerUp}
              />
            </div>

            {/* Center: Local Computer with dark glass bezel */}
            <div className="col-start-2 row-start-2 w-full flex justify-center">
              <div className="w-full max-w-[184px] min-h-24 rounded-xl display-bezel text-white ring-2 ring-[#1E4BFF] ring-offset-2 ring-offset-[#E5E9F0] flex flex-col items-center justify-center p-3 gap-1.5">
                <div className="flex items-center gap-1.5">
                  {profile.os === "macos" ? (
                    <Laptop className="w-4 h-4 text-[#4F74FF]" />
                  ) : (
                    <Monitor className="w-4 h-4 text-[#4F74FF]" />
                  )}
                  <span className="text-xs font-semibold truncate max-w-[140px]">
                    {profile.name}
                  </span>
                </div>
                {localDisplays.length > 1 ? (
                  <MiniMonitorCluster
                    displays={localDisplays}
                    selectedId={effectiveLocalId}
                    inverted
                    onSelect={(id) => patchPlacement({ local_display_id: id })}
                  />
                ) : (
                  <span className="font-mono-code text-[10px] text-slate-400">
                    {localDisplays[0]?.width ?? 1920}×{localDisplays[0]?.height ?? 1080}
                  </span>
                )}
              </div>
            </div>

            {/* Right Slot */}
            <div className="col-start-3 row-start-2 w-full flex justify-center">
              <EdgeSlot
                dir="right"
                dirLabel={t.layout.dirLabels.right}
                active={currentPlacement.edge === "right"}
                isDragOrigin={isDraggingPeer && currentPlacement.edge === "right"}
                isDropTarget={dragHoverEdge === "right"}
                peerName={activePeerName}
                peerOs={activePeerOs}
                peerDisplays={peerDisplays}
                selectedTargetId={effectiveTargetId}
                t={t}
                onSelect={() => patchPlacement({ edge: "right" })}
                onSelectPeerMonitor={(id) => patchPlacement({ target_display_id: id })}
                onPointerDown={handlePeerPointerDown}
                onPointerMove={handlePeerPointerMove}
                onPointerUp={handlePeerPointerUp}
              />
            </div>

            {/* Bottom Slot */}
            <div className="col-start-2 row-start-3 w-full flex justify-center">
              <EdgeSlot
                dir="bottom"
                dirLabel={t.layout.dirLabels.bottom}
                active={currentPlacement.edge === "bottom"}
                isDragOrigin={isDraggingPeer && currentPlacement.edge === "bottom"}
                isDropTarget={dragHoverEdge === "bottom"}
                peerName={activePeerName}
                peerOs={activePeerOs}
                peerDisplays={peerDisplays}
                selectedTargetId={effectiveTargetId}
                t={t}
                onSelect={() => patchPlacement({ edge: "bottom" })}
                onSelectPeerMonitor={(id) => patchPlacement({ target_display_id: id })}
                onPointerDown={handlePeerPointerDown}
                onPointerMove={handlePeerPointerMove}
                onPointerUp={handlePeerPointerUp}
              />
            </div>
          </div>

          {/* Floating Drag Preview Ghost following cursor smoothly */}
          {isDraggingPeer && dragState && (
            <div
              style={{
                left: dragState.x,
                top: dragState.y,
                transform: "translate(-50%, -50%) scale(1.04)",
              }}
              className="pointer-events-none absolute z-30 w-[184px] min-h-24 rounded-xl bg-white/95 border-2 border-[#1E4BFF] shadow-2xl flex flex-col items-center justify-center p-3 gap-1"
            >
              <div className="flex items-center gap-1.5">
                {activePeerOs === "macos" ? (
                  <Laptop className="w-4 h-4 text-[#1E4BFF] shrink-0" />
                ) : (
                  <Monitor className="w-4 h-4 text-[#1E4BFF] shrink-0" />
                )}
                <span className="text-xs font-bold text-[#12161F] truncate max-w-[130px]">
                  {activePeerName}
                </span>
              </div>
              <span className="text-[10.5px] font-semibold text-[#1E4BFF]">
                {t.layout.dirLabels[dragState.hoverEdge]}
              </span>
            </div>
          )}
        </div>

        {/* Multi-Monitor Target Mapping Card */}
        <div className="mt-5 p-4 rounded-xl bg-slate-50 border border-slate-200/80 space-y-3">
          <div>
            <div className="text-xs font-semibold text-slate-800">
              {t.layout.monitorMappingTitle}
            </div>
            <p className="text-[11px] text-slate-500 mt-0.5">
              {t.layout.monitorMappingDesc}
            </p>
          </div>

          <div className="grid grid-cols-1 md:grid-cols-2 gap-4">
            {/* Local exit monitor */}
            <div className="space-y-1.5">
              <label className="text-[11.5px] font-medium text-slate-700">
                {t.layout.localMonitorLabel} ({profile.name})
              </label>
              <select
                value={
                  currentPlacement.local_display_id !== undefined &&
                  currentPlacement.local_display_id !== null
                    ? String(currentPlacement.local_display_id)
                    : "auto"
                }
                onChange={(e) =>
                  patchPlacement({
                    local_display_id:
                      e.target.value === "auto" ? null : Number(e.target.value),
                  })
                }
                className="w-full px-3 py-2 rounded-xl border border-slate-200 bg-white text-xs text-slate-800 focus:outline-none focus:border-blue-500"
              >
                <option value="auto">{t.layout.autoPrimary}</option>
                {localDisplays.map((d, idx) => (
                  <option key={d.id} value={String(d.id)}>
                    {d.is_primary ? `★ ${t.layout.primaryBadge}` : `${t.layout.subBadge} ${idx + 1}`} —{" "}
                    {d.name} ({d.width}×{d.height})
                  </option>
                ))}
              </select>
            </div>

            {/* Remote target monitor */}
            <div className="space-y-1.5">
              <label className="text-[11.5px] font-medium text-slate-700">
                {t.layout.targetMonitorLabel} ({activePeerName})
              </label>
              <select
                value={
                  currentPlacement.target_display_id !== undefined &&
                  currentPlacement.target_display_id !== null
                    ? String(currentPlacement.target_display_id)
                    : "auto"
                }
                onChange={(e) =>
                  patchPlacement({
                    target_display_id:
                      e.target.value === "auto" ? null : Number(e.target.value),
                  })
                }
                className="w-full px-3 py-2 rounded-xl border border-slate-200 bg-white text-xs text-slate-800 focus:outline-none focus:border-blue-500"
              >
                <option value="auto">{t.layout.autoPrimary}</option>
                {peerDisplays.map((d, idx) => (
                  <option key={d.id} value={String(d.id)}>
                    {d.is_primary ? `★ ${t.layout.primaryBadge}` : `${t.layout.subBadge} ${idx + 1}`} —{" "}
                    {d.name} ({d.width}×{d.height})
                  </option>
                ))}
              </select>
            </div>
          </div>

          <p className="text-[11px] text-emerald-700 flex items-center gap-1.5">
            <RefreshCw className="w-3 h-3 shrink-0" />
            <span>{t.layout.mirrorSyncNote}</span>
          </p>
        </div>

        {/* Direction Pills & Fine Tuning */}
        <div className="mt-5 grid grid-cols-1 md:grid-cols-2 gap-6">
          <div className="space-y-3">
            <label className="text-xs font-semibold text-slate-700">
              {t.layout.peerPositionLabel}
            </label>
            <div className="grid grid-cols-4 gap-2">
              {EDGES.map(({ dir, icon: Icon }) => {
                const active = currentPlacement.edge === dir;
                return (
                  <button
                    key={dir}
                    onClick={() => patchPlacement({ edge: dir })}
                    className={`py-2 px-2.5 rounded-xl text-xs font-semibold flex items-center justify-center gap-1.5 border transition cursor-pointer ${
                      active
                        ? "bg-blue-600 text-white border-blue-600 shadow-sm"
                        : "bg-white text-slate-600 border-slate-200 hover:bg-slate-50"
                    }`}
                  >
                    <Icon className="w-3.5 h-3.5" />
                    {t.layout.dirLabels[dir]}
                  </button>
                );
              })}
            </div>

            <div className="pt-2">
              <div className="flex justify-between text-xs text-slate-600 mb-1">
                <span>{t.layout.offsetLabel}</span>
                <span className="font-mono-code">
                  {Math.round(currentPlacement.offset_ratio * 100)}%
                </span>
              </div>
              <input
                type="range"
                min={-40}
                max={40}
                value={Math.round(currentPlacement.offset_ratio * 100)}
                onChange={(e) =>
                  patchPlacement({ offset_ratio: Number(e.target.value) / 100 })
                }
                className="w-full accent-blue-600"
              />
            </div>
          </div>

          <div className="space-y-4">
            <div className="flex items-center justify-between">
              <div>
                <div className="text-xs font-semibold text-slate-800">
                  {t.layout.seamlessTitle}
                </div>
                <div className="text-[11px] text-slate-500">{t.layout.seamlessDesc}</div>
              </div>
              <input
                type="checkbox"
                checked={config.edge_switch.enabled}
                onChange={(e) => updateEdgeConfig({ enabled: e.target.checked })}
                className="w-4 h-4 accent-blue-600 cursor-pointer"
              />
            </div>

            <div>
              <div className="flex justify-between text-xs text-slate-600 mb-1">
                <span>{t.layout.delayLabel}</span>
                <span className="font-mono-code">{config.edge_switch.edge_delay_ms} ms</span>
              </div>
              <input
                type="range"
                min={0}
                max={300}
                step={10}
                value={config.edge_switch.edge_delay_ms}
                onChange={(e) =>
                  updateEdgeConfig({ edge_delay_ms: Number(e.target.value) })
                }
                className="w-full accent-blue-600"
              />
            </div>

            <div>
              <div className="flex justify-between text-xs text-slate-600 mb-1">
                <span>{t.layout.cornerGuardLabel}</span>
                <span className="font-mono-code">{config.edge_switch.corner_guard_px} px</span>
              </div>
              <input
                type="range"
                min={0}
                max={120}
                step={4}
                value={config.edge_switch.corner_guard_px}
                onChange={(e) =>
                  updateEdgeConfig({ corner_guard_px: Number(e.target.value) })
                }
                className="w-full accent-blue-600"
              />
            </div>
          </div>
        </div>

        <div className="mt-5 p-3.5 rounded-xl bg-blue-50/70 border border-blue-200/60 flex items-center justify-between text-xs text-blue-900">
          <span>
            <strong>{t.layout.emergencyPrefix}</strong>{" "}
            <kbd className="px-1.5 py-0.5 rounded bg-white border border-blue-200 font-mono-code text-[11px]">
              {profile.os === "macos" ? "⌘ + ⌥ + Esc" : "Ctrl + Alt + Esc"}
            </kbd>{" "}
            {t.layout.emergencySuffix}
          </span>
        </div>
      </section>
    </div>
  );
};

/**
 * Draws a proportional mini layout of a computer's physical monitors so the user
 * can click directly on Primary vs Sub monitor right inside the spatial canvas.
 */
const MiniMonitorCluster: React.FC<{
  displays: DisplayInfo[];
  selectedId: number | null;
  inverted?: boolean;
  onSelect: (id: number) => void;
}> = ({ displays, selectedId, inverted, onSelect }) => {
  const minX = Math.min(...displays.map((d) => d.x));
  const minY = Math.min(...displays.map((d) => d.y));
  const maxX = Math.max(...displays.map((d) => d.x + d.width));
  const maxY = Math.max(...displays.map((d) => d.y + d.height));
  const totalW = Math.max(1, maxX - minX);
  const totalH = Math.max(1, maxY - minY);

  const boxW = 148;
  const boxH = 54;
  const scale = Math.min(boxW / totalW, boxH / totalH);
  const renderedW = totalW * scale;
  const renderedH = totalH * scale;
  const offsetX = (boxW - renderedW) / 2;
  const offsetY = (boxH - renderedH) / 2;

  return (
    <div
      className="relative shrink-0"
      style={{ width: `${boxW}px`, height: `${boxH}px` }}
      onClick={(e) => e.stopPropagation()}
    >
      {displays.map((d, idx) => {
        const isSelected = selectedId === d.id;
        const left = offsetX + (d.x - minX) * scale;
        const top = offsetY + (d.y - minY) * scale;
        const width = Math.max(22, d.width * scale - 2);
        const height = Math.max(16, d.height * scale - 2);
        return (
          <button
            key={d.id}
            type="button"
            title={`${d.name} (${d.width}×${d.height})`}
            onClick={() => onSelect(d.id)}
            style={{ left, top, width, height }}
            className={`absolute rounded-md text-[9px] font-bold flex items-center justify-center gap-0.5 transition cursor-pointer border ${
              inverted
                ? isSelected
                  ? "bg-white text-blue-700 border-white shadow"
                  : "bg-white/20 text-white border-white/40 hover:bg-white/30"
                : isSelected
                ? "bg-blue-600 text-white border-blue-600 shadow-sm"
                : "bg-slate-100 text-slate-600 border-slate-300 hover:border-blue-400"
            }`}
          >
            <span>{idx + 1}</span>
            {d.is_primary && <span className="text-[8px]">★</span>}
            {isSelected && <Check className="w-2.5 h-2.5" />}
          </button>
        );
      })}
    </div>
  );
};

const EdgeSlot: React.FC<{
  dir: EdgeDirection;
  dirLabel: string;
  active: boolean;
  isDragOrigin: boolean;
  isDropTarget: boolean;
  peerName: string;
  peerOs: string;
  peerDisplays: DisplayInfo[];
  selectedTargetId: number | null;
  t: Translations;
  onSelect: () => void;
  onSelectPeerMonitor: (id: number) => void;
  onPointerDown: (e: React.PointerEvent) => void;
  onPointerMove: (e: React.PointerEvent) => void;
  onPointerUp: (e: React.PointerEvent) => void;
}> = ({
  dirLabel,
  active,
  isDragOrigin,
  isDropTarget,
  peerName,
  peerOs,
  peerDisplays,
  selectedTargetId,
  t,
  onSelect,
  onSelectPeerMonitor,
  onPointerDown,
  onPointerMove,
  onPointerUp,
}) => {
  if (active) {
    return (
      <div
        onPointerDown={onPointerDown}
        onPointerMove={onPointerMove}
        onPointerUp={onPointerUp}
        onPointerCancel={onPointerUp}
        className={`w-full max-w-[184px] min-h-24 rounded-xl bg-white border-2 flex flex-col items-center justify-center p-2.5 gap-1 cursor-grab active:cursor-grabbing touch-none transition ${
          isDragOrigin
            ? "opacity-35 border-dashed border-[#1E4BFF]"
            : "border-[#1E4BFF] shadow-sm hover:border-[#143CE0]"
        }`}
      >
        <GripHorizontal className="w-4 h-3 text-[#94A3B8]" />
        <div className="flex items-center gap-1.5">
          {peerOs === "macos" ? (
            <Laptop className="w-4 h-4 text-[#1E4BFF] shrink-0" />
          ) : (
            <Monitor className="w-4 h-4 text-[#1E4BFF] shrink-0" />
          )}
          <span className="text-xs font-bold text-[#12161F] truncate max-w-[130px]">
            {peerName}
          </span>
        </div>

        {peerDisplays.length > 1 ? (
          <MiniMonitorCluster
            displays={peerDisplays}
            selectedId={selectedTargetId}
            onSelect={onSelectPeerMonitor}
          />
        ) : (
          <span className="text-[10px] text-[#1E4BFF] font-semibold">
            {t.layout.snapped(dirLabel)}
          </span>
        )}
      </div>
    );
  }

  return (
    <button
      onClick={onSelect}
      className={`w-full max-w-[164px] h-20 rounded-xl border-2 border-dashed flex flex-col items-center justify-center text-xs font-semibold transition cursor-pointer px-2 ${
        isDropTarget
          ? "border-[#1E4BFF] bg-[#1E4BFF]/12 text-[#1E4BFF] scale-[1.03]"
          : "border-[#BDC6D4] bg-white/45 hover:border-[#1E4BFF] hover:bg-[#EEF2FF]/70 text-[#647084] hover:text-[#1E4BFF]"
      }`}
    >
      <span>{t.layout.placeHere(dirLabel)}</span>
    </button>
  );
};
