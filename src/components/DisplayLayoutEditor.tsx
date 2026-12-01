import React from "react";
import {
  ArrowDown,
  ArrowLeft,
  ArrowRight,
  ArrowUp,
  Laptop,
  Lock,
  Monitor,
  MousePointerClick,
  Unlock,
} from "lucide-react";
import type {
  AppConfig,
  DeviceProfile,
  EdgeDirection,
  PeerPlacement,
  SessionSnapshot,
} from "../types";

interface DisplayLayoutEditorProps {
  profile: DeviceProfile;
  config: AppConfig;
  session: SessionSnapshot;
  onUpdateConfig: (cfg: AppConfig) => Promise<void>;
  onForceSwitch: (edge: EdgeDirection) => Promise<void>;
}

const EDGES: { dir: EdgeDirection; label: string; icon: React.ComponentType<{ className?: string }> }[] = [
  { dir: "left", label: "Left", icon: ArrowLeft },
  { dir: "right", label: "Right", icon: ArrowRight },
  { dir: "top", label: "Above", icon: ArrowUp },
  { dir: "bottom", label: "Below", icon: ArrowDown },
];

export const DisplayLayoutEditor: React.FC<DisplayLayoutEditorProps> = ({
  profile,
  config,
  session,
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

  const currentPlacement: PeerPlacement =
    config.placements.find((p) => p.peer_device_id === activePeerId) ?? {
      peer_device_id: activePeerId,
      edge: "right",
      offset_ratio: 0,
    };

  const setPlacement = async (edge: EdgeDirection, offsetRatio = currentPlacement.offset_ratio) => {
    const others = config.placements.filter((p) => p.peer_device_id !== activePeerId);
    const updated: AppConfig = {
      ...config,
      placements: [
        ...others,
        {
          peer_device_id: activePeerId,
          edge,
          offset_ratio: offsetRatio,
        },
      ],
    };
    await onUpdateConfig(updated);
  };

  const updateEdgeConfig = async (patch: Partial<AppConfig["edge_switch"]>) => {
    await onUpdateConfig({
      ...config,
      edge_switch: { ...config.edge_switch, ...patch },
    });
  };

  return (
    <div className="space-y-6 max-w-5xl mx-auto">
      <div className="flex flex-wrap items-end justify-between gap-4">
        <div>
          <h2 className="text-2xl font-semibold tracking-tight text-slate-900">
            Universal Display Layout
          </h2>
          <p className="text-sm text-slate-500 mt-1">
            Arrange where your other screen sits physically — push your cursor past that edge to glide across.
          </p>
        </div>

        <div className="flex items-center gap-2">
          <button
            onClick={() => updateEdgeConfig({ locked: !config.edge_switch.locked })}
            className={`px-3.5 py-2 rounded-xl text-xs font-semibold flex items-center gap-1.5 border transition cursor-pointer ${
              config.edge_switch.locked
                ? "bg-amber-50 text-amber-800 border-amber-200"
                : "bg-white text-slate-700 border-slate-200 hover:bg-slate-50"
            }`}
          >
            {config.edge_switch.locked ? (
              <>
                <Lock className="w-3.5 h-3.5" /> Screen Locked
              </>
            ) : (
              <>
                <Unlock className="w-3.5 h-3.5" /> Lock to This Screen
              </>
            )}
          </button>

          {session.connected && (
            <button
              onClick={() => onForceSwitch(currentPlacement.edge)}
              className="px-4 py-2 rounded-xl bg-blue-600 hover:bg-blue-700 text-white text-xs font-semibold flex items-center gap-1.5 transition cursor-pointer"
            >
              <MousePointerClick className="w-3.5 h-3.5" />
              Test Cursor Handoff
            </button>
          )}
        </div>
      </div>

      {/* Apple-Style Spatial Canvas */}
      <section className="apple-card p-6">
        <div className="relative rounded-2xl bg-gradient-to-b from-slate-100/90 to-slate-200/50 border border-slate-200/80 h-[360px] flex items-center justify-center overflow-hidden">
          {/* Subtle dot grid */}
          <div
            className="absolute inset-0 opacity-40"
            style={{
              backgroundImage: "radial-gradient(#94a3b8 1px, transparent 1px)",
              backgroundSize: "20px 20px",
            }}
          />

          <div className="relative z-10 grid grid-cols-3 grid-rows-3 gap-4 items-center justify-items-center w-[580px]">
            {/* Top Slot */}
            <div className="col-start-2 row-start-1">
              <EdgeSlot
                dir="top"
                active={currentPlacement.edge === "top"}
                peerName={activePeerName}
                peerOs={activePeerOs}
                onSelect={() => setPlacement("top")}
              />
            </div>

            {/* Left Slot */}
            <div className="col-start-1 row-start-2">
              <EdgeSlot
                dir="left"
                active={currentPlacement.edge === "left"}
                peerName={activePeerName}
                peerOs={activePeerOs}
                onSelect={() => setPlacement("left")}
              />
            </div>

            {/* Center: Local Computer */}
            <div className="col-start-2 row-start-2">
              <div className="w-44 h-28 rounded-2xl bg-gradient-to-br from-blue-600 to-indigo-600 text-white shadow-lg border-2 border-white flex flex-col items-center justify-center p-3">
                {profile.os === "macos" ? (
                  <Laptop className="w-6 h-6 mb-1.5 text-white/90" />
                ) : (
                  <Monitor className="w-6 h-6 mb-1.5 text-white/90" />
                )}
                <span className="text-xs font-semibold truncate max-w-full">
                  {profile.name}
                </span>
                <span className="text-[10px] text-blue-100 mt-0.5">
                  This Device ({profile.displays[0]?.width ?? 1920}×
                  {profile.displays[0]?.height ?? 1080})
                </span>
              </div>
            </div>

            {/* Right Slot */}
            <div className="col-start-3 row-start-2">
              <EdgeSlot
                dir="right"
                active={currentPlacement.edge === "right"}
                peerName={activePeerName}
                peerOs={activePeerOs}
                onSelect={() => setPlacement("right")}
              />
            </div>

            {/* Bottom Slot */}
            <div className="col-start-2 row-start-3">
              <EdgeSlot
                dir="bottom"
                active={currentPlacement.edge === "bottom"}
                peerName={activePeerName}
                peerOs={activePeerOs}
                onSelect={() => setPlacement("bottom")}
              />
            </div>
          </div>
        </div>

        {/* Direction Pills & Fine Tuning */}
        <div className="mt-5 grid grid-cols-1 md:grid-cols-2 gap-6">
          <div className="space-y-3">
            <label className="text-xs font-semibold text-slate-700">
              Peer Position Relative to This Screen
            </label>
            <div className="grid grid-cols-4 gap-2">
              {EDGES.map(({ dir, label, icon: Icon }) => {
                const active = currentPlacement.edge === dir;
                return (
                  <button
                    key={dir}
                    onClick={() => setPlacement(dir)}
                    className={`py-2 px-3 rounded-xl text-xs font-semibold flex items-center justify-center gap-1.5 border transition cursor-pointer ${
                      active
                        ? "bg-blue-600 text-white border-blue-600 shadow-sm"
                        : "bg-white text-slate-600 border-slate-200 hover:bg-slate-50"
                    }`}
                  >
                    <Icon className="w-3.5 h-3.5" />
                    {label}
                  </button>
                );
              })}
            </div>

            <div className="pt-2">
              <div className="flex justify-between text-xs text-slate-600 mb-1">
                <span>Edge Alignment Offset</span>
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
                  setPlacement(currentPlacement.edge, Number(e.target.value) / 100)
                }
                className="w-full accent-blue-600"
              />
            </div>
          </div>

          <div className="space-y-4">
            <div className="flex items-center justify-between">
              <div>
                <div className="text-xs font-semibold text-slate-800">
                  Seamless Edge Switching
                </div>
                <div className="text-[11px] text-slate-500">
                  Glide mouse across the configured edge to control the other PC
                </div>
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
                <span>Edge Resistance Delay (prevents accidental crosses)</span>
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
                <span>Corner Dead-Zone (protects window close buttons)</span>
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
            <strong>Emergency Cursor Return:</strong> Press{" "}
            <kbd className="px-1.5 py-0.5 rounded bg-white border border-blue-200 font-mono-code text-[11px]">
              {profile.os === "macos" ? "⌘ + ⌥ + Esc" : "Ctrl + Alt + Esc"}
            </kbd>{" "}
            anytime to immediately reclaim your mouse & keyboard locally.
          </span>
        </div>
      </section>
    </div>
  );
};

const EdgeSlot: React.FC<{
  dir: EdgeDirection;
  active: boolean;
  peerName: string;
  peerOs: string;
  onSelect: () => void;
}> = ({ dir, active, peerName, peerOs, onSelect }) => {
  if (active) {
    return (
      <button
        onClick={onSelect}
        className="w-40 h-24 rounded-2xl bg-white border-2 border-blue-500 shadow-md flex flex-col items-center justify-center p-2.5 cursor-pointer transition hover:scale-[1.02]"
      >
        {peerOs === "macos" ? (
          <Laptop className="w-5 h-5 text-blue-600 mb-1" />
        ) : (
          <Monitor className="w-5 h-5 text-blue-600 mb-1" />
        )}
        <span className="text-xs font-semibold text-slate-900 truncate max-w-full">
          {peerName}
        </span>
        <span className="text-[10px] text-blue-600 font-medium capitalize">
          Snapped {dir}
        </span>
      </button>
    );
  }

  return (
    <button
      onClick={onSelect}
      className="w-36 h-20 rounded-2xl border-2 border-dashed border-slate-300/90 hover:border-blue-400 hover:bg-blue-50/50 text-slate-400 hover:text-blue-600 flex flex-col items-center justify-center text-xs font-medium transition cursor-pointer"
    >
      <span className="capitalize">Place {dir}</span>
    </button>
  );
};
