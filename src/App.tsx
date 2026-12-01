import { useEffect, useState } from "react";
import { AlertCircle, Download, Sparkles, X } from "lucide-react";
import { api, isTauriRuntime } from "./api";
import { DeviceList } from "./components/DeviceList";
import { DisplayLayoutEditor } from "./components/DisplayLayoutEditor";
import { PairingModal } from "./components/PairingModal";
import { RemoteDesktopView } from "./components/RemoteDesktopView";
import { Sidebar } from "./components/Sidebar";
import { SettingsPanel } from "./components/SettingsPanel";
import { TransferPanel } from "./components/TransferPanel";
import { useTranslations } from "./i18n";
import type {
  AppConfig,
  ClipboardHistoryItem,
  DeviceProfile,
  DiscoveredPeer,
  EdgeDirection,
  LanguagePref,
  LocalStatus,
  NavTab,
  OutboundPinEvent,
  PairingPrompt,
  RemoteVideoConfig,
  SavedDevice,
  SessionSnapshot,
  TransferItem,
  UpdateInfo,
  UpdateProgress,
} from "./types";

const FALLBACK_STATUS: LocalStatus = {
  profile: {
    device_id: "preview-mac",
    name: "MacBook Pro (Preview)",
    os: "macos",
    protocol_version: 1,
    displays: [
      {
        id: 1,
        name: "Built-in Retina Display",
        x: 0,
        y: 0,
        width: 1728,
        height: 1117,
        scale_factor: 2,
        is_primary: true,
      },
    ],
    control_port: 24800,
    public_key_b64: "PREVIEW_KEY",
  },
  interfaces: [
    { name: "bridge0", ip: "169.254.12.4", broadcast: "169.254.255.255", transport: "usb_direct" },
    { name: "en0", ip: "192.168.1.15", broadcast: "192.168.1.255", transport: "wifi" },
  ],
  permissions: {
    platform: "macos",
    accessibility_granted: true,
    screen_recording_granted: true,
    notes: "Preview mode",
  },
  config: {
    device_id: "preview-mac",
    device_name: "MacBook Pro",
    language: "auto",
    secret_key_b64: "",
    control_port: 24800,
    discovery_port: 24801,
    relay_server_addr: "127.0.0.1:24802",
    relay_room_code: "CR-4829-1034",
    prefer_wired: true,
    auto_reconnect: true,
    auto_check_updates: true,
    clipboard_sync_enabled: true,
    download_dir: "~/Downloads/CrossRemote",
    smart_keymap: { swap_cmd_ctrl_across_os: true },
    edge_switch: { enabled: true, edge_delay_ms: 80, corner_guard_px: 36, locked: false },
    placements: [
      {
        peer_device_id: "demo-win",
        edge: "right",
        offset_ratio: 0,
        local_display_id: null,
        target_display_id: null,
      },
    ],
    trusted_peers: [],
    saved_devices: [],
    remote_video: {
      display_index: 0,
      target_fps: 30,
      quality: 75,
      max_width: 1920,
      adaptive: true,
    },
  },
  session: {
    connected: false,
    peer: null,
    remote_addr: null,
    transport: null,
    transport_label: "Disconnected",
    is_wired: false,
    rtt_ms: null,
    sas_pin: null,
    controlling_peer: false,
    peer_controlling_us: false,
    remote_desktop_active: false,
    relay_hosting: false,
  },
  discovered_peers: [],
  clipboard_history: [],
  transfers: [],
};

export function App() {
  const [activeTab, setActiveTab] = useState<NavTab>("devices");
  const [status, setStatus] = useState<LocalStatus>(FALLBACK_STATUS);
  const [busy, setBusy] = useState(false);
  const [errorBanner, setErrorBanner] = useState<string | null>(null);
  const [inboundPairing, setInboundPairing] = useState<PairingPrompt | null>(null);
  const [outboundPin, setOutboundPin] = useState<OutboundPinEvent | null>(null);

  const [appVersion, setAppVersion] = useState("0.3.0");
  const [updateInfo, setUpdateInfo] = useState<UpdateInfo | null>(null);
  const [updateBannerDismissed, setUpdateBannerDismissed] = useState(false);
  const [updateProgress, setUpdateProgress] = useState<UpdateProgress | null>(null);
  const [checkingUpdate, setCheckingUpdate] = useState(false);

  const { t, lang } = useTranslations(status.config.language);

  const showError = (err: unknown) => {
    const msg = typeof err === "string" ? err : err instanceof Error ? err.message : String(err);
    setErrorBanner(msg);
  };

  useEffect(() => {
    if (!isTauriRuntime()) return;

    api
      .getStatus()
      .then((st) => setStatus(st))
      .catch(showError);

    api
      .getAppVersion()
      .then((v) => setAppVersion(v))
      .catch(() => {});

    const unlisteners: Promise<() => void>[] = [
      api.listenEvent<DiscoveredPeer[]>("peers-updated", (peers) => {
        setStatus((prev) => ({ ...prev, discovered_peers: peers }));
      }),
      api.listenEvent<SessionSnapshot>("session-updated", (session) => {
        if (session.connected) {
          setOutboundPin(null);
          setInboundPairing(null);
        }
        setStatus((prev) => ({ ...prev, session }));
      }),
      api.listenEvent<AppConfig>("config-updated", (config) => {
        setStatus((prev) => ({ ...prev, config }));
      }),
      api.listenEvent<DeviceProfile>("profile-updated", (profile) => {
        setStatus((prev) => ({ ...prev, profile }));
      }),
      api.listenEvent<PairingPrompt>("pairing-request", (prompt) => {
        setInboundPairing(prompt);
      }),
      api.listenEvent<OutboundPinEvent>("pairing-outbound-pin", (ev) => {
        setOutboundPin(ev);
      }),
      api.listenEvent<ClipboardHistoryItem[]>("clipboard-updated", (clipboard_history) => {
        setStatus((prev) => ({ ...prev, clipboard_history }));
      }),
      api.listenEvent<TransferItem[]>("transfers-updated", (transfers) => {
        setStatus((prev) => ({ ...prev, transfers }));
      }),
      api.listenEvent<UpdateInfo>("update-available", (info) => {
        setUpdateInfo(info);
        setUpdateBannerDismissed(false);
      }),
      api.listenEvent<UpdateProgress>("update-progress", (prog) => {
        setUpdateProgress(prog);
      }),
      api.listenEvent<string>("engine-error", (msg) => {
        setErrorBanner(msg);
      }),
    ];

    return () => {
      unlisteners.forEach((p) => p.then((fn) => fn()));
    };
  }, []);

  const runAction = async (fn: () => Promise<void>) => {
    setBusy(true);
    setErrorBanner(null);
    try {
      await fn();
    } catch (err) {
      setOutboundPin(null);
      showError(err);
    } finally {
      setBusy(false);
    }
  };

  const handleConnectPeer = (deviceId: string) =>
    runAction(async () => {
      const session = await api.connectPeer(deviceId);
      setStatus((prev) => ({ ...prev, session }));
      const refreshed = await api.getStatus();
      setStatus(refreshed);
    });

  const handleConnectSavedDevice = (id: string) =>
    runAction(async () => {
      const session = await api.connectSavedDevice(id);
      setStatus((prev) => ({ ...prev, session }));
      const refreshed = await api.getStatus();
      setStatus(refreshed);
    });

  const handleSaveDevice = async (device: SavedDevice) => {
    if (!isTauriRuntime()) {
      setStatus((prev) => ({
        ...prev,
        config: {
          ...prev.config,
          saved_devices: [
            device,
            ...prev.config.saved_devices.filter((d) => d.id !== device.id),
          ],
        },
      }));
      return;
    }
    try {
      const saved = await api.saveDevice(device);
      setStatus((prev) => ({ ...prev, config: saved }));
    } catch (err) {
      showError(err);
    }
  };

  const handleRemoveSavedDevice = async (id: string) => {
    try {
      const saved = await api.removeSavedDevice(id);
      setStatus((prev) => ({ ...prev, config: saved }));
    } catch (err) {
      showError(err);
    }
  };

  const handleConnectManualIp = (address: string) =>
    runAction(async () => {
      const session = await api.connectManualIp(address);
      setStatus((prev) => ({ ...prev, session }));
      const refreshed = await api.getStatus();
      setStatus(refreshed);
    });

  const handleConnectRelay = (relayAddr: string, roomCode: string) =>
    runAction(async () => {
      const session = await api.connectRelay(relayAddr, roomCode);
      setStatus((prev) => ({ ...prev, session }));
      const refreshed = await api.getStatus();
      setStatus(refreshed);
    });

  const handleToggleRelayHost = () =>
    runAction(async () => {
      if (status.session.relay_hosting) {
        await api.stopRelayHost();
      } else {
        await api.startRelayHost();
      }
    });

  const handleDisconnect = () =>
    runAction(async () => {
      await api.disconnectPeer();
    });

  const handleUpdateConfig = async (cfg: AppConfig) => {
    if (!isTauriRuntime()) {
      setStatus((prev) => ({ ...prev, config: cfg }));
      return;
    }
    try {
      const saved = await api.updateConfig(cfg);
      setStatus((prev) => ({ ...prev, config: saved }));
    } catch (err) {
      showError(err);
    }
  };

  const handleQuickToggleLanguage = (next: LanguagePref) => {
    handleUpdateConfig({ ...status.config, language: next });
  };

  const handleUntrustPeer = async (deviceId: string) => {
    try {
      const saved = await api.untrustPeer(deviceId);
      setStatus((prev) => ({ ...prev, config: saved }));
    } catch (err) {
      showError(err);
    }
  };

  const handleRespondPairing = async (requestId: string, accepted: boolean) => {
    setInboundPairing(null);
    try {
      await api.respondPairing(requestId, accepted);
      if (accepted) {
        const refreshed = await api.getStatus();
        setStatus(refreshed);
      }
    } catch (err) {
      showError(err);
    }
  };

  const handleForceSwitch = async (edge: EdgeDirection, targetDisplayId?: number | null) => {
    try {
      await api.forceSwitchToPeer(edge, targetDisplayId);
    } catch (err) {
      showError(err);
    }
  };

  const handleStartRemote = async (cfg: RemoteVideoConfig) => {
    try {
      await api.startRemoteDesktop(cfg);
    } catch (err) {
      showError(err);
    }
  };

  const handleUpdateRemoteVideo = async (cfg: RemoteVideoConfig) => {
    try {
      await api.updateRemoteVideo(cfg);
    } catch (err) {
      showError(err);
    }
  };

  const handleStopRemote = async () => {
    try {
      await api.stopRemoteDesktop();
    } catch (err) {
      showError(err);
    }
  };

  const handleSendFile = async (path: string) => {
    try {
      await api.sendFile(path);
    } catch (err) {
      showError(err);
    }
  };

  const handleRefreshPermissions = async () => {
    try {
      const permissions = await api.getPermissions();
      setStatus((prev) => ({ ...prev, permissions }));
    } catch (err) {
      showError(err);
    }
  };

  const handleOpenPermissionSettings = async (kind: "accessibility" | "screen_recording") => {
    try {
      await api.openPermissionPanel(kind);
    } catch (err) {
      showError(err);
    }
  };

  const handleCheckForUpdates = async () => {
    setCheckingUpdate(true);
    setErrorBanner(null);
    try {
      const info = await api.checkForUpdates();
      setUpdateInfo(info);
      if (info.update_available) {
        setUpdateBannerDismissed(false);
      }
    } catch (err) {
      showError(err);
    } finally {
      setCheckingUpdate(false);
    }
  };

  const handleInstallUpdate = async (info: UpdateInfo) => {
    setErrorBanner(null);
    try {
      await api.downloadAndInstallUpdate(info);
    } catch (err) {
      showError(err);
    }
  };

  const isInstallingUpdate =
    updateProgress !== null && updateProgress.stage !== "error";

  return (
    <div className="h-screen w-screen flex overflow-hidden bg-[#F5F5F7]">
      <Sidebar
        activeTab={activeTab}
        onSelectTab={setActiveTab}
        session={status.session}
        peerCount={status.discovered_peers.length}
        permissions={status.permissions}
        t={t}
        lang={lang}
        onQuickToggleLanguage={handleQuickToggleLanguage}
      />

      <main className="flex-1 flex flex-col min-w-0 overflow-hidden">
        {/* Global Auto-Update Banner */}
        {updateInfo?.update_available && !updateBannerDismissed && (
          <div className="mx-6 mt-4 px-4 py-2.5 rounded-xl bg-gradient-to-r from-blue-600 to-indigo-600 text-white text-xs flex flex-wrap items-center justify-between gap-3 shrink-0 shadow-sm">
            <div className="flex items-center gap-2">
              <Sparkles className="w-4 h-4 shrink-0 text-amber-200" />
              <span className="font-semibold">
                {t.settings.updatingBanner(updateInfo.latest_version)}
              </span>
              {updateProgress && (
                <span className="font-mono-code text-blue-100">
                  · {updateProgress.percent}% ({updateProgress.message})
                </span>
              )}
            </div>
            <div className="flex items-center gap-2">
              <button
                disabled={isInstallingUpdate}
                onClick={() => handleInstallUpdate(updateInfo)}
                className="px-3 py-1 rounded-lg bg-white text-blue-700 hover:bg-blue-50 disabled:opacity-60 text-[11px] font-semibold flex items-center gap-1 cursor-pointer"
              >
                <Download className="w-3.5 h-3.5" />
                {t.settings.installUpdateBtn}
              </button>
              <button
                onClick={() => setUpdateBannerDismissed(true)}
                className="px-2 py-1 rounded-lg bg-white/15 hover:bg-white/25 text-[11px] font-medium cursor-pointer"
              >
                {t.settings.laterBtn}
              </button>
            </div>
          </div>
        )}

        {errorBanner && (
          <div className="mx-6 mt-4 px-4 py-2.5 rounded-xl bg-red-50 border border-red-200 text-red-800 text-xs flex items-center justify-between gap-3 shrink-0">
            <span className="flex items-center gap-2">
              <AlertCircle className="w-4 h-4 shrink-0" />
              {errorBanner}
            </span>
            <button
              onClick={() => setErrorBanner(null)}
              className="text-red-500 hover:text-red-800 cursor-pointer"
            >
              <X className="w-4 h-4" />
            </button>
          </div>
        )}

        <div className="flex-1 overflow-y-auto p-6">
          {activeTab === "devices" && (
            <DeviceList
              profile={status.profile}
              interfaces={status.interfaces}
              peers={status.discovered_peers}
              config={status.config}
              session={status.session}
              busy={busy}
              t={t}
              onConnectPeer={handleConnectPeer}
              onConnectSavedDevice={handleConnectSavedDevice}
              onSaveDevice={handleSaveDevice}
              onRemoveSavedDevice={handleRemoveSavedDevice}
              onConnectManualIp={handleConnectManualIp}
              onConnectRelay={handleConnectRelay}
              onToggleRelayHost={handleToggleRelayHost}
              onDisconnect={handleDisconnect}
              onOpenRemote={() => setActiveTab("remote")}
              onForceSwitch={handleForceSwitch}
            />
          )}

          {activeTab === "layout" && (
            <DisplayLayoutEditor
              profile={status.profile}
              config={status.config}
              session={status.session}
              t={t}
              onUpdateConfig={handleUpdateConfig}
              onForceSwitch={handleForceSwitch}
            />
          )}

          {activeTab === "remote" && (
            <RemoteDesktopView
              session={status.session}
              videoConfig={status.config.remote_video}
              t={t}
              onStart={handleStartRemote}
              onUpdateVideo={handleUpdateRemoteVideo}
              onStop={handleStopRemote}
              onGoToDevices={() => setActiveTab("devices")}
            />
          )}

          {activeTab === "transfers" && (
            <TransferPanel
              session={status.session}
              downloadDir={status.config.download_dir}
              clipboardHistory={status.clipboard_history}
              transfers={status.transfers}
              t={t}
              onSendFile={handleSendFile}
            />
          )}

          {activeTab === "settings" && (
            <SettingsPanel
              config={status.config}
              permissions={status.permissions}
              appVersion={appVersion}
              updateInfo={updateInfo}
              updateProgress={updateProgress}
              checkingUpdate={checkingUpdate}
              t={t}
              onUpdateConfig={handleUpdateConfig}
              onUntrustPeer={handleUntrustPeer}
              onRefreshPermissions={handleRefreshPermissions}
              onOpenPermissionSettings={handleOpenPermissionSettings}
              onCheckForUpdates={handleCheckForUpdates}
              onInstallUpdate={handleInstallUpdate}
            />
          )}
        </div>
      </main>

      <PairingModal
        inbound={inboundPairing}
        outbound={outboundPin}
        t={t}
        onRespond={handleRespondPairing}
        onDismissOutbound={() => setOutboundPin(null)}
      />
    </div>
  );
}

export default App;
