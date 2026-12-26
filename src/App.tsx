import { useEffect, useRef, useState } from "react";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { AlertCircle, CheckCircle2, Download, FileUp, Info, Sparkles, X } from "lucide-react";
import { api, isTauriRuntime } from "./api";
import { DeviceList } from "./components/DeviceList";
import { DiagnosticsPanel } from "./components/DiagnosticsPanel";
import { DisplayLayoutEditor } from "./components/DisplayLayoutEditor";
import { OnboardingModal } from "./components/OnboardingModal";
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
  ToastNotice,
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
  p2p_endpoint_id: "",
  p2p_online: false,
  p2p_custom_relay: false,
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
    p2p_enabled: true,
    p2p_relay_url: "",
    relay_server_addr: "127.0.0.1:24802",
    relay_room_code: "CR-4829-1034",
    prefer_wired: true,
    auto_reconnect: true,
    auto_check_updates: true,
    minimize_to_tray_on_close: true,
    show_tray_icon: true,
    show_tray_traffic: true,
    launch_at_login: false,
    global_shortcuts_enabled: true,
    onboarding_completed: true,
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
    transport_protocol: null,
    transport_label: "Disconnected",
    is_wired: false,
    rtt_ms: null,
    jitter_ms: null,
    link_quality: null,
    sas_pin: null,
    controlling_peer: false,
    peer_controlling_us: false,
    remote_desktop_active: false,
    relay_hosting: false,
    reconnecting: false,
    reconnect_attempt: 0,
  },
  discovered_peers: [],
  clipboard_history: [],
  transfers: [],
};

interface ActiveToast {
  id: number;
  kind: "info" | "success" | "warning";
  text: string;
}

export function App() {
  const [activeTab, setActiveTab] = useState<NavTab>("devices");
  const [status, setStatus] = useState<LocalStatus>(FALLBACK_STATUS);
  const [busy, setBusy] = useState(false);
  const [errorBanner, setErrorBanner] = useState<string | null>(null);
  const [inboundPairing, setInboundPairing] = useState<PairingPrompt | null>(null);
  const [outboundPin, setOutboundPin] = useState<OutboundPinEvent | null>(null);

  const [appVersion, setAppVersion] = useState("0.9.0");
  const [updateInfo, setUpdateInfo] = useState<UpdateInfo | null>(null);
  const [updateBannerDismissed, setUpdateBannerDismissed] = useState(false);
  const [updateProgress, setUpdateProgress] = useState<UpdateProgress | null>(null);
  const [checkingUpdate, setCheckingUpdate] = useState(false);
  const [showOnboarding, setShowOnboarding] = useState(false);

  const [isDraggingFiles, setIsDraggingFiles] = useState(false);
  const [toasts, setToasts] = useState<ActiveToast[]>([]);
  const toastSeq = useRef(0);

  const { t, lang } = useTranslations(status.config.language);
  const tRef = useRef(t);
  tRef.current = t;
  const connectedRef = useRef(status.session.connected);
  connectedRef.current = status.session.connected;

  const pushToast = (kind: "info" | "success" | "warning", text: string) => {
    const id = ++toastSeq.current;
    setToasts((prev) => [...prev.slice(-2), { id, kind, text }]);
    window.setTimeout(() => {
      setToasts((prev) => prev.filter((item) => item.id !== id));
    }, 3400);
  };

  const showError = (err: unknown) => {
    const msg = typeof err === "string" ? err : err instanceof Error ? err.message : String(err);
    setErrorBanner(msg);
  };

  useEffect(() => {
    if (!isTauriRuntime()) return;

    api
      .getStatus()
      .then((st) => {
        setStatus(st);
        if (!st.config.onboarding_completed) {
          setShowOnboarding(true);
        }
      })
      .catch(showError);

    api
      .getAppVersion()
      .then((v) => setAppVersion(v))
      .catch(() => {});

    const formatToast = (notice: ToastNotice): string => {
      const tr = tRef.current.toasts;
      switch (notice.code) {
        case "wired_upgraded":
          return tr.wired_upgraded(notice.detail);
        case "p2p_upgraded":
          return tr.p2p_upgraded(notice.detail);
        case "reconnected":
          return tr.reconnected(notice.detail);
        case "connection_lost":
          return tr.connection_lost;
        case "cursor_reclaimed":
          return tr.cursor_reclaimed;
        case "cursor_local":
          return tr.cursor_local;
        case "cursor_remote":
          return tr.cursor_remote(notice.detail);
        case "screen_locked":
          return tr.screen_locked;
        case "screen_unlocked":
          return tr.screen_unlocked;
        case "file_received":
          return tr.file_received(notice.detail);
        default:
          return notice.detail ?? notice.code;
      }
    };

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
      api.listenEvent<{ online: boolean; custom_relay: boolean; endpoint_id: string }>(
        "p2p-status-updated",
        (ev) => {
          setStatus((prev) => ({
            ...prev,
            p2p_online: ev.online,
            p2p_custom_relay: ev.custom_relay,
            p2p_endpoint_id: ev.endpoint_id || prev.p2p_endpoint_id,
          }));
        }
      ),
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
      api.listenEvent<ToastNotice>("toast-notice", (notice) => {
        pushToast(notice.kind, formatToast(notice));
      }),
      api.listenEvent<string>("engine-error", (msg) => {
        setErrorBanner(msg);
      }),
    ];

    // Native window drag-and-drop file transfer anywhere on the app window
    const dragUnlisten = getCurrentWebview().onDragDropEvent(async (event) => {
      if (event.payload.type === "over" || event.payload.type === "enter") {
        setIsDraggingFiles(true);
      } else if (event.payload.type === "leave") {
        setIsDraggingFiles(false);
      } else if (event.payload.type === "drop") {
        setIsDraggingFiles(false);
        const paths = event.payload.paths;
        if (!paths || paths.length === 0) return;
        if (!connectedRef.current) {
          pushToast("warning", tRef.current.dragDrop.subtitleDisconnected);
          return;
        }
        let sentCount = 0;
        for (const p of paths) {
          try {
            await api.sendFile(p);
            sentCount += 1;
          } catch (err) {
            showError(err);
          }
        }
        if (sentCount > 0) {
          pushToast("success", tRef.current.toasts.file_dropped(sentCount));
          setActiveTab("transfers");
        }
      }
    });

    return () => {
      unlisteners.forEach((p) => p.then((fn) => fn()));
      dragUnlisten.then((fn) => fn());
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

  const handleConnectPeer = async (deviceId: string): Promise<SessionSnapshot | null> => {
    let result: SessionSnapshot | null = null;
    await runAction(async () => {
      const session = await api.connectPeer(deviceId);
      result = session;
      setStatus((prev) => ({ ...prev, session }));
      const refreshed = await api.getStatus();
      setStatus(refreshed);
    });
    return result;
  };

  const handleConnectSavedDevice = async (id: string): Promise<SessionSnapshot | null> => {
    let result: SessionSnapshot | null = null;
    await runAction(async () => {
      const session = await api.connectSavedDevice(id);
      result = session;
      setStatus((prev) => ({ ...prev, session }));
      const refreshed = await api.getStatus();
      setStatus(refreshed);
    });
    return result;
  };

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

  const handleConnectP2p = (endpointId: string) =>
    runAction(async () => {
      const session = await api.connectP2p(endpointId);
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
    <div className="relative h-screen w-screen flex overflow-hidden bg-[#EEF1F5]">
      <Sidebar
        activeTab={activeTab}
        onSelectTab={setActiveTab}
        session={status.session}
        peerCount={status.discovered_peers.length}
        permissions={status.permissions}
        t={t}
      />

      <main className="flex-1 flex flex-col min-w-0 overflow-hidden">
        {/* Global Auto-Update Banner */}
        {updateInfo?.update_available && !updateBannerDismissed && (
          <div className="mx-6 mt-4 px-4 py-2.5 rounded-xl bg-[#12161F] text-white text-xs flex flex-wrap items-center justify-between gap-3 shrink-0 border border-[#232B3A]">
            <div className="flex items-center gap-2 min-w-0">
              <Sparkles className="w-4 h-4 shrink-0 text-[#4F74FF]" />
              <span className="font-semibold truncate">
                {t.settings.updatingBanner(updateInfo.latest_version)}
              </span>
              {updateProgress && (
                <span className="font-mono-code text-slate-300 shrink-0">
                  {updateProgress.percent}% ({updateProgress.message})
                </span>
              )}
            </div>
            <div className="flex items-center gap-2 shrink-0">
              <button
                disabled={isInstallingUpdate}
                onClick={() => handleInstallUpdate(updateInfo)}
                className="px-3 py-1 rounded-lg bg-[#1E4BFF] text-white hover:bg-[#143CE0] disabled:opacity-60 text-[11px] font-semibold flex items-center gap-1 cursor-pointer"
              >
                <Download className="w-3.5 h-3.5" />
                {t.settings.installUpdateBtn}
              </button>
              <button
                onClick={() => setUpdateBannerDismissed(true)}
                className="px-2 py-1 rounded-lg bg-white/10 hover:bg-white/20 text-[11px] font-medium cursor-pointer"
              >
                {t.settings.laterBtn}
              </button>
            </div>
          </div>
        )}

        {errorBanner && (
          <div className="mx-6 mt-4 px-4 py-2.5 rounded-xl bg-[#FEF2F2] border border-[#FECACA] text-[#991B1B] text-xs flex items-center justify-between gap-3 shrink-0">
            <span className="flex items-center gap-2 min-w-0 break-words">
              <AlertCircle className="w-4 h-4 shrink-0 text-[#DC2626]" />
              <span>{errorBanner}</span>
            </span>
            <button
              onClick={() => setErrorBanner(null)}
              className="text-[#DC2626] hover:text-[#7F1D1D] cursor-pointer shrink-0"
            >
              <X className="w-4 h-4" />
            </button>
          </div>
        )}

        <div className="flex-1 scroll-stable px-7 py-6 min-w-0">
          {activeTab === "devices" && (
            <DeviceList
              profile={status.profile}
              p2pEndpointId={status.p2p_endpoint_id}
              p2pOnline={status.p2p_online}
              p2pCustomRelay={status.p2p_custom_relay}
              interfaces={status.interfaces}
              peers={status.discovered_peers}
              config={status.config}
              session={status.session}
              busy={busy}
              t={t}
              lang={lang}
              onConnectPeer={handleConnectPeer}
              onConnectSavedDevice={handleConnectSavedDevice}
              onSaveDevice={handleSaveDevice}
              onRemoveSavedDevice={handleRemoveSavedDevice}
              onConnectManualIp={handleConnectManualIp}
              onConnectP2p={handleConnectP2p}
              onConnectRelay={handleConnectRelay}
              onToggleRelayHost={handleToggleRelayHost}
              onDisconnect={handleDisconnect}
              onOpenRemote={() => setActiveTab("remote")}
              onOpenLayout={() => setActiveTab("layout")}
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
              config={status.config}
              peers={status.discovered_peers}
              session={status.session}
              busy={busy}
              t={t}
              lang={lang}
              onStart={handleStartRemote}
              onUpdateVideo={handleUpdateRemoteVideo}
              onStop={handleStopRemote}
              onUpdateConfig={handleUpdateConfig}
              onConnectSavedDevice={handleConnectSavedDevice}
              onConnectPeer={handleConnectPeer}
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

          {activeTab === "diagnostics" && <DiagnosticsPanel t={t} />}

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
              onReplayOnboarding={() => setShowOnboarding(true)}
            />
          )}
        </div>
      </main>

      <OnboardingModal
        open={showOnboarding}
        permissions={status.permissions}
        t={t}
        lang={lang}
        onChangeLanguage={handleQuickToggleLanguage}
        onOpenPermissionSettings={handleOpenPermissionSettings}
        onRefreshPermissions={handleRefreshPermissions}
        onComplete={async () => {
          setShowOnboarding(false);
          if (!status.config.onboarding_completed) {
            await handleUpdateConfig({ ...status.config, onboarding_completed: true });
          }
        }}
      />

      {/* Drag & Drop File Transfer Overlay */}
      {isDraggingFiles && (
        <div className="fixed inset-0 z-40 bg-blue-600/15 backdrop-blur-sm flex items-center justify-center p-8 pointer-events-none">
          <div className="rounded-3xl bg-white/95 border-2 border-dashed border-blue-500 shadow-2xl px-12 py-10 text-center space-y-3 max-w-md">
            <div className="w-14 h-14 rounded-2xl bg-blue-50 text-blue-600 flex items-center justify-center mx-auto">
              <FileUp className="w-7 h-7" />
            </div>
            <h3 className="text-lg font-semibold text-slate-900">{t.dragDrop.title}</h3>
            <p className="text-xs text-slate-500">
              {status.session.connected && status.session.peer
                ? t.dragDrop.subtitleConnected(status.session.peer.name)
                : t.dragDrop.subtitleDisconnected}
            </p>
          </div>
        </div>
      )}

      {/* Floating HUD Toasts */}
      {toasts.length > 0 && (
        <div className="fixed bottom-5 right-5 z-50 flex flex-col gap-2 pointer-events-none max-w-sm">
          {toasts.map((toast) => (
            <div
              key={toast.id}
              className="px-4 py-2.5 rounded-xl bg-slate-900/92 backdrop-blur-md text-white text-xs font-medium shadow-lg border border-white/10 flex items-center gap-2.5"
            >
              {toast.kind === "success" ? (
                <CheckCircle2 className="w-4 h-4 text-emerald-400 shrink-0" />
              ) : toast.kind === "warning" ? (
                <AlertCircle className="w-4 h-4 text-amber-400 shrink-0" />
              ) : (
                <Info className="w-4 h-4 text-sky-400 shrink-0" />
              )}
              <span>{toast.text}</span>
            </div>
          ))}
        </div>
      )}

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
