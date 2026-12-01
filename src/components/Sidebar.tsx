import React from "react";
import {
  Cable,
  FolderSync,
  LayoutGrid,
  Monitor,
  Radar,
  Settings,
  ShieldAlert,
  Wifi,
} from "lucide-react";
import type { NavTab, PermissionStatus, SessionSnapshot } from "../types";

interface SidebarProps {
  activeTab: NavTab;
  onSelectTab: (tab: NavTab) => void;
  session: SessionSnapshot;
  peerCount: number;
  permissions: PermissionStatus;
}

const NAV_ITEMS: { id: NavTab; label: string; icon: React.ComponentType<{ className?: string }> }[] = [
  { id: "devices", label: "Devices", icon: Radar },
  { id: "layout", label: "Display Layout", icon: LayoutGrid },
  { id: "remote", label: "Remote Desktop", icon: Monitor },
  { id: "transfers", label: "Clipboard & Files", icon: FolderSync },
  { id: "settings", label: "Settings", icon: Settings },
];

export const Sidebar: React.FC<SidebarProps> = ({
  activeTab,
  onSelectTab,
  session,
  peerCount,
  permissions,
}) => {
  const needsPermission =
    permissions.platform === "macos" &&
    (!permissions.accessibility_granted || !permissions.screen_recording_granted);

  return (
    <aside className="w-60 shrink-0 border-r border-slate-900/[0.07] bg-white/80 backdrop-blur-xl flex flex-col justify-between p-4">
      <div>
        {/* Brand Header */}
        <div className="flex items-center gap-3 px-2 py-2 mb-5">
          <div className="w-9 h-9 rounded-xl bg-gradient-to-br from-blue-600 via-indigo-500 to-sky-500 flex items-center justify-center shadow-sm">
            <svg width="20" height="20" viewBox="0 0 24 24" fill="none">
              <rect x="2.5" y="4.5" width="8.5" height="11" rx="2" stroke="white" strokeWidth="2" />
              <rect x="13" y="8.5" width="8.5" height="11" rx="2" stroke="white" strokeWidth="2" />
              <path d="M9.5 11.5H14.5" stroke="white" strokeWidth="2.2" strokeLinecap="round" />
            </svg>
          </div>
          <div>
            <h1 className="text-[15px] font-semibold tracking-tight text-slate-900 leading-tight">
              Cross Remote
            </h1>
            <p className="text-[11px] font-medium text-slate-500">
              Mac ↔ Windows Bridge
            </p>
          </div>
        </div>

        {/* Navigation */}
        <nav className="space-y-1" aria-label="Primary Navigation">
          {NAV_ITEMS.map((item) => {
            const Icon = item.icon;
            const active = activeTab === item.id;
            return (
              <button
                key={item.id}
                onClick={() => onSelectTab(item.id)}
                className={`w-full flex items-center justify-between px-3 py-2.5 rounded-xl text-[13.5px] font-medium transition-all cursor-pointer focus-visible:outline-2 focus-visible:outline-blue-500 ${
                  active
                    ? "bg-blue-600 text-white shadow-sm"
                    : "text-slate-600 hover:bg-slate-900/[0.045] hover:text-slate-900"
                }`}
              >
                <span className="flex items-center gap-2.5">
                  <Icon className="w-4 h-4 shrink-0" />
                  <span>{item.label}</span>
                </span>
                {item.id === "devices" && peerCount > 0 && (
                  <span
                    className={`text-[11px] font-semibold px-1.5 py-0.5 rounded-md ${
                      active ? "bg-white/20 text-white" : "bg-slate-100 text-slate-600"
                    }`}
                  >
                    {peerCount}
                  </span>
                )}
                {item.id === "remote" && session.remote_desktop_active && (
                  <span className="w-2 h-2 rounded-full bg-emerald-400 animate-pulse" />
                )}
                {item.id === "settings" && needsPermission && (
                  <ShieldAlert
                    className={`w-4 h-4 ${active ? "text-amber-200" : "text-amber-500"}`}
                  />
                )}
              </button>
            );
          })}
        </nav>
      </div>

      {/* Live Connection Status Pill */}
      <div className="space-y-2.5">
        {needsPermission && (
          <button
            onClick={() => onSelectTab("settings")}
            className="w-full text-left p-3 rounded-xl bg-amber-50 border border-amber-200/80 hover:bg-amber-100/70 transition cursor-pointer"
          >
            <div className="flex items-center gap-2 text-amber-800 text-xs font-semibold">
              <ShieldAlert className="w-3.5 h-3.5 shrink-0" />
              macOS Permissions Needed
            </div>
            <p className="text-[11px] text-amber-700 mt-1 leading-snug">
              Enable Accessibility & Screen Recording to share input and video.
            </p>
          </button>
        )}

        <div className="p-3 rounded-xl bg-slate-50 border border-slate-200/80">
          <div className="flex items-center justify-between">
            <span className="flex items-center gap-2 text-xs font-semibold text-slate-800">
              <span
                className={`w-2 h-2 rounded-full ${
                  session.connected ? "bg-emerald-500" : "bg-slate-300"
                }`}
              />
              {session.connected ? session.peer?.name ?? "Connected" : "Standby"}
            </span>
            {session.connected && session.rtt_ms !== null && (
              <span className="font-mono-code text-[11px] text-slate-500">
                {session.rtt_ms}ms
              </span>
            )}
          </div>
          <div className="mt-1.5 flex items-center gap-1.5 text-[11px] text-slate-500">
            {session.connected ? (
              <>
                {session.is_wired ? (
                  <Cable className="w-3.5 h-3.5 text-emerald-600" />
                ) : (
                  <Wifi className="w-3.5 h-3.5 text-blue-600" />
                )}
                <span className="truncate">{session.transport_label}</span>
              </>
            ) : (
              <span>Listening for nearby devices</span>
            )}
          </div>
        </div>
      </div>
    </aside>
  );
};
