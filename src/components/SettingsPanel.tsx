import React, { useState } from "react";
import {
  AppWindow,
  CheckCircle2,
  Download,
  ExternalLink,
  Globe,
  Keyboard,
  Network,
  RefreshCw,
  ShieldAlert,
  ShieldCheck,
  Sparkles,
  Trash2,
} from "lucide-react";
import type { Translations } from "../i18n";
import type {
  AppConfig,
  LanguagePref,
  PermissionStatus,
  UpdateInfo,
  UpdateProgress,
} from "../types";

interface SettingsPanelProps {
  config: AppConfig;
  permissions: PermissionStatus;
  appVersion: string;
  updateInfo: UpdateInfo | null;
  updateProgress: UpdateProgress | null;
  checkingUpdate: boolean;
  t: Translations;
  onUpdateConfig: (cfg: AppConfig) => Promise<void>;
  onUntrustPeer: (deviceId: string) => Promise<void>;
  onRefreshPermissions: () => Promise<void>;
  onOpenPermissionSettings: (kind: "accessibility" | "screen_recording") => Promise<void>;
  onCheckForUpdates: () => Promise<void>;
  onInstallUpdate: (info: UpdateInfo) => Promise<void>;
  onReplayOnboarding: () => void;
}

export const SettingsPanel: React.FC<SettingsPanelProps> = ({
  config,
  permissions,
  appVersion,
  updateInfo,
  updateProgress,
  checkingUpdate,
  t,
  onUpdateConfig,
  onUntrustPeer,
  onRefreshPermissions,
  onOpenPermissionSettings,
  onCheckForUpdates,
  onInstallUpdate,
  onReplayOnboarding,
}) => {
  const [deviceName, setDeviceName] = useState(config.device_name);
  const [p2pRelayUrl, setP2pRelayUrl] = useState(config.p2p_relay_url ?? "");
  const [relayServer, setRelayServer] = useState(config.relay_server_addr);
  const [savedNotice, setSavedNotice] = useState(false);

  const saveGeneral = async () => {
    await onUpdateConfig({
      ...config,
      device_name: deviceName.trim() || config.device_name,
      p2p_relay_url: p2pRelayUrl.trim(),
      relay_server_addr: relayServer.trim() || config.relay_server_addr,
    });
    setSavedNotice(true);
    setTimeout(() => setSavedNotice(false), 1800);
  };

  const langOptions: { id: LanguagePref; label: string }[] = [
    { id: "auto", label: t.settings.langAuto },
    { id: "ko", label: t.settings.langKo },
    { id: "en", label: t.settings.langEn },
  ];

  const renderProgressStage = (p: UpdateProgress) => {
    switch (p.stage) {
      case "downloading":
        return `${t.settings.stageDownloading} (${p.percent}%)`;
      case "verifying":
        return t.settings.stageVerifying;
      case "installing":
        return t.settings.stageInstalling;
      case "restarting":
        return t.settings.stageRestarting;
      default:
        return p.message;
    }
  };

  const isInstalling =
    updateProgress !== null && updateProgress.stage !== "error";

  return (
    <div className="space-y-6 max-w-4xl mx-auto">
      <div className="flex flex-wrap items-end justify-between gap-3">
        <div>
          <h2 className="font-display text-[22px] font-bold tracking-tight text-[#12161F]">
            {t.settings.title}
          </h2>
          <p className="text-[13px] text-[#4B5566] mt-0.5">{t.settings.subtitle}</p>
        </div>
        <button
          onClick={onReplayOnboarding}
          className="px-3.5 py-2 rounded-lg border border-[#D5DBE4] bg-white hover:bg-[#F5F7FA] text-xs font-semibold text-[#12161F] flex items-center gap-1.5 transition-colors cursor-pointer"
        >
          <Sparkles className="w-3.5 h-3.5 text-[#1E4BFF]" />
          {t.settings.replayTutorialBtn}
        </button>
      </div>

      {/* Automatic Software Updates Card */}
      <section className="apple-card p-5 space-y-4">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div className="flex items-center gap-3">
            <div className="w-9 h-9 rounded-xl bg-indigo-50 text-indigo-600 flex items-center justify-center">
              <Sparkles className="w-4 h-4" />
            </div>
            <div>
              <h3 className="text-sm font-semibold text-slate-900">
                {t.settings.updateTitle}
              </h3>
              <p className="text-xs text-slate-500">
                {t.settings.currentVersion}:{" "}
                <span className="font-mono-code font-semibold text-slate-700">
                  v{appVersion}
                </span>
              </p>
            </div>
          </div>

          <button
            disabled={checkingUpdate || isInstalling}
            onClick={onCheckForUpdates}
            className="px-3.5 py-2 rounded-xl border border-slate-200 bg-white hover:bg-slate-50 disabled:opacity-50 text-xs font-semibold text-slate-700 flex items-center gap-1.5 transition cursor-pointer"
          >
            <RefreshCw className={`w-3.5 h-3.5 ${checkingUpdate ? "animate-spin" : ""}`} />
            {checkingUpdate ? t.settings.checking : t.settings.checkNowBtn}
          </button>
        </div>

        <ToggleRow
          title={t.settings.autoCheckUpdatesTitle}
          description={t.settings.autoCheckUpdatesDesc}
          checked={config.auto_check_updates ?? true}
          onChange={(v) => onUpdateConfig({ ...config, auto_check_updates: v })}
        />

        {updateInfo && (
          <div
            className={`p-4 rounded-xl border space-y-3 ${
              updateInfo.update_available
                ? "bg-blue-50/70 border-blue-200"
                : "bg-emerald-50/60 border-emerald-200/70"
            }`}
          >
            <div className="flex flex-wrap items-center justify-between gap-3">
              <div className="text-xs font-semibold text-slate-900">
                {updateInfo.update_available
                  ? t.settings.newVersionReady(updateInfo.latest_version)
                  : t.settings.upToDate}
              </div>
              {updateInfo.update_available && (
                <button
                  disabled={isInstalling}
                  onClick={() => onInstallUpdate(updateInfo)}
                  className="px-4 py-2 rounded-xl bg-blue-600 hover:bg-blue-700 disabled:opacity-50 text-white text-xs font-semibold flex items-center gap-1.5 transition cursor-pointer shadow-sm"
                >
                  <Download className="w-3.5 h-3.5" />
                  {t.settings.installUpdateBtn}
                </button>
              )}
            </div>

            {updateProgress && (
              <div className="space-y-1.5">
                <div className="flex justify-between text-[11px] font-medium text-slate-700">
                  <span>{renderProgressStage(updateProgress)}</span>
                  <span className="font-mono-code">{updateProgress.percent}%</span>
                </div>
                <div className="h-2 rounded-full bg-white/80 overflow-hidden border border-blue-200/60">
                  <div
                    className={`h-full transition-all ${
                      updateProgress.stage === "error" ? "bg-red-500" : "bg-blue-600"
                    }`}
                    style={{ width: `${updateProgress.percent}%` }}
                  />
                </div>
              </div>
            )}
          </div>
        )}
      </section>

      {/* Language Selector Card */}
      <section className="apple-card p-5 flex flex-wrap items-center justify-between gap-4">
        <div className="flex items-center gap-3">
          <div className="w-9 h-9 rounded-xl bg-blue-50 text-blue-600 flex items-center justify-center">
            <Globe className="w-4 h-4" />
          </div>
          <div>
            <h3 className="text-sm font-semibold text-slate-900">
              {t.settings.languageTitle}
            </h3>
            <p className="text-xs text-slate-500">{t.settings.languageDesc}</p>
          </div>
        </div>

        <div className="inline-flex rounded-xl bg-slate-100 p-1 gap-1">
          {langOptions.map((opt) => {
            const active = (config.language ?? "auto") === opt.id;
            return (
              <button
                key={opt.id}
                onClick={() => onUpdateConfig({ ...config, language: opt.id })}
                className={`px-3.5 py-1.5 rounded-lg text-xs font-semibold transition cursor-pointer ${
                  active
                    ? "bg-white text-slate-900 shadow-sm"
                    : "text-slate-600 hover:text-slate-900"
                }`}
              >
                {opt.label}
              </button>
            );
          })}
        </div>
      </section>

      {/* Permissions Diagnostic Card */}
      <section className="apple-card p-5 space-y-4">
        <div className="flex items-center justify-between">
          <div className="flex items-center gap-2">
            <ShieldCheck className="w-4 h-4 text-blue-600" />
            <h3 className="text-sm font-semibold text-slate-900">
              {t.settings.permissionsTitle} ({permissions.platform === "macos" ? "macOS" : "Windows"})
            </h3>
          </div>
          <button
            onClick={onRefreshPermissions}
            className="text-xs font-medium text-slate-600 hover:text-slate-900 flex items-center gap-1.5 px-2.5 py-1.5 rounded-lg border border-slate-200 cursor-pointer"
          >
            <RefreshCw className="w-3.5 h-3.5" />
            {t.settings.recheck}
          </button>
        </div>

        <p className="text-xs text-slate-500">{permissions.notes}</p>

        <div className="grid grid-cols-1 md:grid-cols-2 gap-3">
          <PermissionRow
            title={t.settings.accessibilityTitle}
            granted={permissions.accessibility_granted}
            grantedLabel={t.settings.granted}
            requiredLabel={t.settings.actionRequired}
            openLabel={t.settings.openSettings}
            showOpen={permissions.platform === "macos"}
            onOpen={() => onOpenPermissionSettings("accessibility")}
          />
          <PermissionRow
            title={t.settings.screenRecordingTitle}
            granted={permissions.screen_recording_granted}
            grantedLabel={t.settings.granted}
            requiredLabel={t.settings.actionRequired}
            openLabel={t.settings.openSettings}
            showOpen={permissions.platform === "macos"}
            onOpen={() => onOpenPermissionSettings("screen_recording")}
          />
        </div>
      </section>

      {/* Tray, Autostart & Global Hotkeys */}
      <section className="apple-card p-5 space-y-4">
        <div className="flex items-center gap-2">
          <AppWindow className="w-4 h-4 text-blue-600" />
          <h3 className="text-sm font-semibold text-slate-900">
            {t.settings.startupTrayTitle}
          </h3>
        </div>

        <ToggleRow
          title={t.settings.minimizeToTrayTitle}
          description={t.settings.minimizeToTrayDesc}
          checked={config.minimize_to_tray_on_close ?? true}
          onChange={(v) => onUpdateConfig({ ...config, minimize_to_tray_on_close: v })}
        />

        <ToggleRow
          title={t.settings.showTrayIconTitle}
          description={t.settings.showTrayIconDesc}
          checked={config.show_tray_icon ?? true}
          onChange={(v) => onUpdateConfig({ ...config, show_tray_icon: v })}
        />

        <ToggleRow
          title={t.settings.showTrayTrafficTitle}
          description={t.settings.showTrayTrafficDesc}
          checked={config.show_tray_traffic ?? true}
          onChange={(v) => onUpdateConfig({ ...config, show_tray_traffic: v })}
        />

        <ToggleRow
          title={t.settings.launchAtLoginTitle}
          description={t.settings.launchAtLoginDesc}
          checked={config.launch_at_login ?? false}
          onChange={(v) => onUpdateConfig({ ...config, launch_at_login: v })}
        />

        <ToggleRow
          title={t.settings.globalShortcutsTitle}
          description={t.settings.globalShortcutsDesc}
          checked={config.global_shortcuts_enabled ?? true}
          onChange={(v) => onUpdateConfig({ ...config, global_shortcuts_enabled: v })}
        />
      </section>

      {/* Smart Keymap & Behavior */}
      <section className="apple-card p-5 space-y-4">
        <div className="flex items-center gap-2">
          <Keyboard className="w-4 h-4 text-blue-600" />
          <h3 className="text-sm font-semibold text-slate-900">{t.settings.behaviorTitle}</h3>
        </div>

        <ToggleRow
          title={t.settings.smartKeymapTitle}
          description={t.settings.smartKeymapDesc}
          checked={config.smart_keymap.swap_cmd_ctrl_across_os}
          onChange={(v) =>
            onUpdateConfig({
              ...config,
              smart_keymap: { ...config.smart_keymap, swap_cmd_ctrl_across_os: v },
            })
          }
        />

        <div className="flex flex-wrap items-center justify-between gap-3 py-1">
          <div className="min-w-0 flex-1">
            <div className="text-xs font-medium text-slate-900">{t.settings.imeToggleTitle}</div>
            <div className="text-[11px] text-slate-500 mt-0.5">{t.settings.imeToggleDesc}</div>
          </div>
          <select
            value={config.smart_keymap.ime_toggle_mode ?? "auto"}
            onChange={(e) =>
              onUpdateConfig({
                ...config,
                smart_keymap: {
                  ...config.smart_keymap,
                  ime_toggle_mode: e.target.value as NonNullable<
                    AppConfig["smart_keymap"]["ime_toggle_mode"]
                  >,
                },
              })
            }
            className="px-3 py-1.5 rounded-lg border border-slate-300 bg-slate-50 text-xs font-medium text-slate-800 focus:outline-none focus:border-blue-500 cursor-pointer max-w-[280px]"
          >
            <option value="auto">{t.settings.imeModeAuto}</option>
            <option value="caps_lock">{t.settings.imeModeCapsLock}</option>
            <option value="right_cmd">{t.settings.imeModeRightCmd}</option>
            <option value="left_cmd">{t.settings.imeModeLeftCmd}</option>
            <option value="both_cmd">{t.settings.imeModeBothCmd}</option>
            <option value="off">{t.settings.imeModeOff}</option>
          </select>
        </div>

        <div className="space-y-2 py-1">
          <div className="flex items-center justify-between gap-3">
            <div className="min-w-0">
              <div className="text-xs font-medium text-slate-900">
                {t.settings.cursorSpeedTitle}
              </div>
              <div className="text-[11px] text-slate-500 mt-0.5">
                {t.settings.cursorSpeedDesc}
              </div>
            </div>
            <span className="font-mono-code text-xs font-semibold text-blue-600 shrink-0">
              {Math.abs((config.cursor_sensitivity ?? 0.7) - 0.7) < 0.005
                ? t.settings.cursorSpeedDefault("0.70")
                : `${(config.cursor_sensitivity ?? 0.7).toFixed(2)}×`}
            </span>
          </div>
          <input
            type="range"
            min={0.25}
            max={2.0}
            step={0.05}
            value={config.cursor_sensitivity ?? 0.7}
            onChange={(e) =>
              onUpdateConfig({
                ...config,
                cursor_sensitivity: Number(e.target.value),
              })
            }
            className="w-full accent-blue-600 cursor-pointer"
          />
        </div>

        <ToggleRow
          title={t.settings.preferWiredTitle}
          description={t.settings.preferWiredDesc}
          checked={config.prefer_wired}
          onChange={(v) => onUpdateConfig({ ...config, prefer_wired: v })}
        />

        <ToggleRow
          title={t.settings.clipboardSyncTitle}
          description={t.settings.clipboardSyncDesc}
          checked={config.clipboard_sync_enabled}
          onChange={(v) => onUpdateConfig({ ...config, clipboard_sync_enabled: v })}
        />

        <ToggleRow
          title={t.settings.autoReconnectTitle}
          description={t.settings.autoReconnectDesc}
          checked={config.auto_reconnect}
          onChange={(v) => onUpdateConfig({ ...config, auto_reconnect: v })}
        />
      </section>

      {/* Identity & Network */}
      <section className="apple-card p-5 space-y-4">
        <div className="flex items-center gap-2">
          <Network className="w-4 h-4 text-blue-600" />
          <h3 className="text-sm font-semibold text-slate-900">{t.settings.identityTitle}</h3>
        </div>

        <ToggleRow
          title={t.settings.p2pEnabledTitle}
          description={t.settings.p2pEnabledDesc}
          checked={config.p2p_enabled ?? true}
          onChange={(v) => onUpdateConfig({ ...config, p2p_enabled: v })}
        />

        <div>
          <label className="text-xs font-medium text-slate-700">
            {t.settings.p2pRelayUrlLabel}
          </label>
          <input
            type="text"
            value={p2pRelayUrl}
            onChange={(e) => setP2pRelayUrl(e.target.value)}
            placeholder={t.settings.p2pRelayUrlPlaceholder}
            className="mt-1.5 w-full px-3 py-2 rounded-xl border border-slate-200 text-xs font-mono-code bg-slate-50/50 focus:outline-none focus:border-blue-500"
          />
        </div>

        <div className="grid grid-cols-1 md:grid-cols-2 gap-4">
          <div>
            <label className="text-xs font-medium text-slate-700">
              {t.settings.deviceNameLabel}
            </label>
            <input
              type="text"
              value={deviceName}
              onChange={(e) => setDeviceName(e.target.value)}
              className="mt-1.5 w-full px-3 py-2 rounded-xl border border-slate-200 text-xs bg-slate-50/50 focus:outline-none focus:border-blue-500"
            />
          </div>
          <div>
            <label className="text-xs font-medium text-slate-700">
              {t.settings.relayServerLabel}
            </label>
            <input
              type="text"
              value={relayServer}
              onChange={(e) => setRelayServer(e.target.value)}
              className="mt-1.5 w-full px-3 py-2 rounded-xl border border-slate-200 text-xs font-mono-code bg-slate-50/50 focus:outline-none focus:border-blue-500"
            />
          </div>
        </div>

        <div className="flex items-center justify-end gap-3">
          {savedNotice && (
            <span className="text-xs text-emerald-600 font-medium">{t.settings.saved}</span>
          )}
          <button
            onClick={saveGeneral}
            className="px-4 py-2 rounded-xl bg-slate-900 hover:bg-slate-800 text-white text-xs font-semibold transition cursor-pointer"
          >
            {t.settings.saveChanges}
          </button>
        </div>
      </section>

      {/* Trusted Devices */}
      <section className="apple-card p-5 space-y-3">
        <h3 className="text-sm font-semibold text-slate-900">
          {t.settings.trustedTitle(config.trusted_peers.length)}
        </h3>
        {config.trusted_peers.length === 0 ? (
          <p className="text-xs text-slate-500">{t.settings.trustedEmpty}</p>
        ) : (
          <div className="space-y-2">
            {config.trusted_peers.map((tp) => (
              <div
                key={tp.device_id}
                className="flex items-center justify-between px-3.5 py-2.5 rounded-xl bg-slate-50 border border-slate-200/70"
              >
                <div>
                  <div className="text-xs font-semibold text-slate-800">
                    {tp.name}{" "}
                    <span className="text-[11px] font-normal text-slate-500 capitalize">
                      ({tp.os})
                    </span>
                  </div>
                  <div className="font-mono-code text-[10px] text-slate-400 truncate max-w-md">
                    Key: {tp.public_key_b64.slice(0, 24)}…
                  </div>
                </div>
                <button
                  onClick={() => onUntrustPeer(tp.device_id)}
                  className="text-slate-400 hover:text-red-600 p-1.5 rounded-lg hover:bg-red-50 transition cursor-pointer"
                  title={t.settings.removeTrust}
                >
                  <Trash2 className="w-4 h-4" />
                </button>
              </div>
            ))}
          </div>
        )}
      </section>
    </div>
  );
};

const PermissionRow: React.FC<{
  title: string;
  granted: boolean;
  grantedLabel: string;
  requiredLabel: string;
  openLabel: string;
  showOpen: boolean;
  onOpen: () => void;
}> = ({ title, granted, grantedLabel, requiredLabel, openLabel, showOpen, onOpen }) => (
  <div
    className={`p-3.5 rounded-xl border flex items-center justify-between gap-2 ${
      granted
        ? "bg-emerald-50/60 border-emerald-200/70"
        : "bg-amber-50/70 border-amber-200"
    }`}
  >
    <div className="flex items-center gap-2.5">
      {granted ? (
        <CheckCircle2 className="w-4 h-4 text-emerald-600 shrink-0" />
      ) : (
        <ShieldAlert className="w-4 h-4 text-amber-600 shrink-0" />
      )}
      <div>
        <div className="text-xs font-semibold text-slate-800">{title}</div>
        <div className={`text-[11px] ${granted ? "text-emerald-700" : "text-amber-700"}`}>
          {granted ? grantedLabel : requiredLabel}
        </div>
      </div>
    </div>
    {!granted && showOpen && (
      <button
        onClick={onOpen}
        className="px-2.5 py-1.5 rounded-lg bg-white border border-amber-300 text-amber-800 hover:bg-amber-100 text-[11px] font-semibold flex items-center gap-1 cursor-pointer shrink-0"
      >
        {openLabel}
        <ExternalLink className="w-3 h-3" />
      </button>
    )}
  </div>
);

const ToggleRow: React.FC<{
  title: string;
  description: string;
  checked: boolean;
  onChange: (val: boolean) => void;
}> = ({ title, description, checked, onChange }) => (
  <label className="flex items-center justify-between gap-4 py-1 cursor-pointer">
    <div>
      <div className="text-xs font-semibold text-slate-800">{title}</div>
      <div className="text-[11px] text-slate-500">{description}</div>
    </div>
    <input
      type="checkbox"
      checked={checked}
      onChange={(e) => onChange(e.target.checked)}
      className="w-4 h-4 accent-blue-600 cursor-pointer shrink-0"
    />
  </label>
);
