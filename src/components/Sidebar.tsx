import React from "react";
import {
  Activity,
  Cable,
  FolderSync,
  LayoutGrid,
  Monitor,
  Radar,
  Settings,
  ShieldAlert,
  Wifi,
} from "lucide-react";
import type { Translations } from "../i18n";
import type { NavTab, PermissionStatus, SessionSnapshot } from "../types";

interface SidebarProps {
  activeTab: NavTab;
  onSelectTab: (tab: NavTab) => void;
  session: SessionSnapshot;
  peerCount: number;
  permissions: PermissionStatus;
  t: Translations;
}

export const Sidebar: React.FC<SidebarProps> = ({
  activeTab,
  onSelectTab,
  session,
  peerCount,
  permissions,
  t,
}) => {
  const navItems: {
    id: NavTab;
    label: string;
    icon: React.ComponentType<{ className?: string }>;
  }[] = [
    { id: "devices", label: t.nav.devices, icon: Radar },
    { id: "layout", label: t.nav.layout, icon: LayoutGrid },
    { id: "remote", label: t.nav.remote, icon: Monitor },
    { id: "transfers", label: t.nav.transfers, icon: FolderSync },
    { id: "diagnostics", label: t.nav.diagnostics, icon: Activity },
    { id: "settings", label: t.nav.settings, icon: Settings },
  ];

  const needsPermission =
    permissions.platform === "macos" &&
    (!permissions.accessibility_granted || !permissions.screen_recording_granted);

  const transportText = session.transport
    ? t.transport[session.transport]
    : session.transport_label;

  return (
    <aside className="w-[216px] shrink-0 border-r border-[#D5DBE4] bg-white flex flex-col justify-between">
      <div>
        {/* Brand Header */}
        <div className="px-4 pt-5 pb-4 border-b border-[#E3E7EE]">
          <div className="flex items-center gap-2.5">
            <div className="w-8 h-8 rounded-lg bg-[#12161F] flex items-center justify-center shrink-0">
              <svg width="18" height="18" viewBox="0 0 24 24" fill="none">
                <rect x="2.5" y="5" width="7.5" height="10" rx="1.5" stroke="#FFFFFF" strokeWidth="1.9" />
                <rect x="14" y="9" width="7.5" height="10" rx="1.5" stroke="#FFFFFF" strokeWidth="1.9" />
                <path d="M10 11.5H14" stroke="#4F74FF" strokeWidth="2.4" strokeLinecap="round" />
              </svg>
            </div>
            <div className="min-w-0">
              <h1 className="font-display text-[15px] font-bold tracking-tight text-[#12161F] leading-none">
                Cross Remote
              </h1>
              <p className="text-[11px] text-[#647084] mt-1 truncate">{t.nav.subtitle}</p>
            </div>
          </div>
        </div>

        {/* Navigation Rail */}
        <nav className="p-2.5 space-y-0.5" aria-label="Primary Navigation">
          {navItems.map((item) => {
            const Icon = item.icon;
            const active = activeTab === item.id;
            return (
              <button
                key={item.id}
                onClick={() => onSelectTab(item.id)}
                className={`relative w-full flex items-center justify-between px-3 py-2.5 rounded-lg text-[13.5px] transition-colors cursor-pointer focus-visible:outline-2 focus-visible:outline-[#1E4BFF] ${
                  active
                    ? "bg-[#EEF1F5] text-[#12161F] font-semibold"
                    : "text-[#4B5566] font-medium hover:bg-[#F5F7FA] hover:text-[#12161F]"
                }`}
              >
                {active && (
                  <span
                    aria-hidden="true"
                    className="absolute left-0 top-2 bottom-2 w-[3px] rounded-r bg-[#1E4BFF]"
                  />
                )}
                <span className="flex items-center gap-2.5 min-w-0">
                  <Icon
                    className={`w-4 h-4 shrink-0 ${
                      active ? "text-[#1E4BFF]" : "text-[#647084]"
                    }`}
                  />
                  <span className="truncate">{item.label}</span>
                </span>

                {item.id === "devices" && peerCount > 0 && (
                  <span
                    className={`font-mono-code text-[11px] font-semibold px-1.5 py-0.5 rounded ${
                      active
                        ? "bg-[#1E4BFF] text-white"
                        : "bg-[#EEF1F5] text-[#4B5566]"
                    }`}
                  >
                    {peerCount}
                  </span>
                )}
                {item.id === "remote" && session.remote_desktop_active && (
                  <span className="w-2 h-2 rounded-full bg-[#0D9F6E]" />
                )}
                {item.id === "settings" && needsPermission && (
                  <ShieldAlert className="w-4 h-4 text-[#D97706] shrink-0" />
                )}
              </button>
            );
          })}
        </nav>
      </div>

      {/* Bottom Link LED Module & Language Control */}
      <div className="p-3 border-t border-[#E3E7EE] space-y-2.5">
        {needsPermission && (
          <button
            onClick={() => onSelectTab("settings")}
            className="w-full text-left p-2.5 rounded-lg bg-[#FFFBEB] border border-[#FDE68A] hover:bg-[#FEF3C7] transition-colors cursor-pointer"
          >
            <div className="flex items-center gap-1.5 text-[#92400E] text-xs font-semibold">
              <ShieldAlert className="w-3.5 h-3.5 shrink-0" />
              {t.nav.permissionsNeeded}
            </div>
            <p className="text-[11px] text-[#B45309] mt-0.5 leading-snug">
              {t.nav.permissionsNeededDesc}
            </p>
          </button>
        )}

        {/* Hardware Link Status Readout */}
        <div
          className={`p-3 rounded-lg border ${
            session.connected
              ? "bg-[#F0FDF7] border-[#A7F3D0]"
              : session.reconnecting
              ? "bg-[#FFFBEB] border-[#FDE68A]"
              : "bg-[#F5F7FA] border-[#E3E7EE]"
          }`}
        >
          <div className="flex items-center justify-between gap-2">
            <span className="flex items-center gap-2 text-xs font-semibold text-[#12161F] truncate">
              <span
                className={`w-2 h-2 rounded-full shrink-0 ${
                  session.connected
                    ? "bg-[#0D9F6E] shadow-[0_0_0_3px_rgba(13,159,110,0.18)]"
                    : session.reconnecting
                    ? "bg-[#D97706] animate-pulse"
                    : "bg-[#94A3B8]"
                }`}
              />
              <span className="truncate">
                {session.connected
                  ? session.peer?.name ?? "Connected"
                  : session.reconnecting
                  ? t.nav.reconnecting(session.reconnect_attempt ?? 1)
                  : t.nav.standby}
              </span>
            </span>
            {session.connected && session.rtt_ms !== null && (
              <span className="font-mono-code text-[11px] font-semibold text-[#047857] shrink-0">
                {session.rtt_ms}ms
              </span>
            )}
          </div>
          <div className="mt-1.5 flex items-center justify-between gap-1.5 text-[11px] text-[#4B5566]">
            {session.connected ? (
              <>
                <span className="flex items-center gap-1.5 min-w-0">
                  {session.is_wired ? (
                    <Cable className="w-3.5 h-3.5 text-[#0D9F6E] shrink-0" />
                  ) : (
                    <Wifi className="w-3.5 h-3.5 text-[#1E4BFF] shrink-0" />
                  )}
                  <span className="truncate">{transportText}</span>
                </span>
                {session.transport_protocol && (
                  <span className="font-mono-code text-[10px] font-bold uppercase px-1.5 py-0.5 rounded bg-white/80 text-[#1E4BFF] border border-[#D5DBE4] shrink-0">
                    {session.transport_protocol}
                  </span>
                )}
              </>
            ) : (
              <span className="truncate text-[#647084]">{t.nav.listeningNearby}</span>
            )}
          </div>
        </div>
      </div>
    </aside>
  );
};
