import React from "react";
import {
  Activity,
  Cable,
  FolderSync,
  Globe,
  LayoutGrid,
  Monitor,
  Radar,
  Settings,
  ShieldAlert,
  Wifi,
} from "lucide-react";
import type { ResolvedLang, Translations } from "../i18n";
import type { LanguagePref, NavTab, PermissionStatus, SessionSnapshot } from "../types";

interface SidebarProps {
  activeTab: NavTab;
  onSelectTab: (tab: NavTab) => void;
  session: SessionSnapshot;
  peerCount: number;
  permissions: PermissionStatus;
  t: Translations;
  lang: ResolvedLang;
  onQuickToggleLanguage: (next: LanguagePref) => void;
}

export const Sidebar: React.FC<SidebarProps> = ({
  activeTab,
  onSelectTab,
  session,
  peerCount,
  permissions,
  t,
  lang,
  onQuickToggleLanguage,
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
            <p className="text-[11px] font-medium text-slate-500">{t.nav.subtitle}</p>
          </div>
        </div>

        {/* Navigation */}
        <nav className="space-y-1" aria-label="Primary Navigation">
          {navItems.map((item) => {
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

      {/* Bottom Status + Quick Language Toggle */}
      <div className="space-y-2.5">
        {needsPermission && (
          <button
            onClick={() => onSelectTab("settings")}
            className="w-full text-left p-3 rounded-xl bg-amber-50 border border-amber-200/80 hover:bg-amber-100/70 transition cursor-pointer"
          >
            <div className="flex items-center gap-2 text-amber-800 text-xs font-semibold">
              <ShieldAlert className="w-3.5 h-3.5 shrink-0" />
              {t.nav.permissionsNeeded}
            </div>
            <p className="text-[11px] text-amber-700 mt-1 leading-snug">
              {t.nav.permissionsNeededDesc}
            </p>
          </button>
        )}

        <div className="p-3 rounded-xl bg-slate-50 border border-slate-200/80">
          <div className="flex items-center justify-between">
            <span className="flex items-center gap-2 text-xs font-semibold text-slate-800 truncate">
              <span
                className={`w-2 h-2 rounded-full shrink-0 ${
                  session.connected ? "bg-emerald-500" : "bg-slate-300"
                }`}
              />
              <span className="truncate">
                {session.connected ? session.peer?.name ?? "Connected" : t.nav.standby}
              </span>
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
                  <Cable className="w-3.5 h-3.5 text-emerald-600 shrink-0" />
                ) : (
                  <Wifi className="w-3.5 h-3.5 text-blue-600 shrink-0" />
                )}
                <span className="truncate">{transportText}</span>
              </>
            ) : (
              <span>{t.nav.listeningNearby}</span>
            )}
          </div>
        </div>

        {/* Quick Language Switcher */}
        <button
          onClick={() => onQuickToggleLanguage(lang === "ko" ? "en" : "ko")}
          className="w-full px-3 py-1.5 rounded-xl border border-slate-200/80 bg-white hover:bg-slate-50 text-[11.5px] font-medium text-slate-600 flex items-center justify-between transition cursor-pointer"
        >
          <span className="flex items-center gap-1.5">
            <Globe className="w-3.5 h-3.5 text-slate-400" />
            <span>{lang === "ko" ? "한국어" : "English"}</span>
          </span>
          <span className="text-[10px] font-semibold text-blue-600">
            {lang === "ko" ? "EN" : "한국어"}
          </span>
        </button>
      </div>
    </aside>
  );
};
