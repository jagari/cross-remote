import React, { useState } from "react";
import {
  ArrowRightLeft,
  Bookmark,
  Cable,
  Check,
  ChevronDown,
  ChevronUp,
  Copy,
  Globe,
  Laptop,
  LayoutGrid,
  Lock,
  Monitor,
  Pencil,
  PlugZap,
  Plus,
  Radio,
  ShieldCheck,
  Star,
  Trash2,
  Unplug,
  Wifi,
  X,
} from "lucide-react";
import { transportBadgeStyle } from "../api";
import type { ResolvedLang, Translations } from "../i18n";
import type {
  AppConfig,
  DeviceProfile,
  DiscoveredPeer,
  EdgeDirection,
  LocalInterfaceInfo,
  OsType,
  SavedDevice,
  SessionSnapshot,
} from "../types";

interface DeviceListProps {
  profile: DeviceProfile;
  p2pEndpointId: string;
  p2pOnline: boolean;
  p2pCustomRelay: boolean;
  interfaces: LocalInterfaceInfo[];
  peers: DiscoveredPeer[];
  config: AppConfig;
  session: SessionSnapshot;
  busy: boolean;
  t: Translations;
  lang: ResolvedLang;
  onConnectPeer: (deviceId: string) => Promise<unknown>;
  onConnectSavedDevice: (id: string) => Promise<unknown>;
  onSaveDevice: (device: SavedDevice) => Promise<void>;
  onRemoveSavedDevice: (id: string) => Promise<void>;
  onConnectManualIp: (addr: string) => Promise<void>;
  onConnectP2p: (endpointId: string) => Promise<void>;
  onConnectRelay: (relayAddr: string, roomCode: string) => Promise<void>;
  onToggleRelayHost: () => Promise<void>;
  onDisconnect: () => Promise<void>;
  onOpenRemote: () => void;
  onOpenLayout: () => void;
  onForceSwitch: (edge: EdgeDirection, targetDisplayId?: number | null) => Promise<void>;
}

/** Tactile hardware bezel representing a physical MacBook or Windows Desktop display */
const HardwareScreenNode: React.FC<{
  os: OsType;
  name: string;
  subtitle: string;
  address?: string;
  activeCursor?: boolean;
  isLocal?: boolean;
  lang: ResolvedLang;
}> = ({ os, name, subtitle, address, activeCursor, isLocal, lang }) => {
  return (
    <div className="flex flex-col items-center min-w-0 w-full max-w-[230px]">
      <div
        className={`relative w-full rounded-xl display-bezel p-3.5 transition-all ${
          activeCursor ? "ring-2 ring-[#1E4BFF] ring-offset-2 ring-offset-[#E5E9F0]" : ""
        }`}
      >
        {/* Top bezel bar */}
        <div className="flex items-center justify-between gap-2 mb-3">
          <div className="flex items-center gap-1.5">
            <span
              className={`w-2 h-2 rounded-full ${
                activeCursor ? "bg-[#34D399]" : "bg-white/25"
              }`}
            />
            <span className="text-[11px] font-medium text-slate-300">
              {os === "macos" ? "macOS" : "Windows"}
            </span>
          </div>
          {isLocal && (
            <span className="text-[10px] font-semibold px-1.5 py-0.5 rounded bg-white/10 text-slate-200">
              {lang === "ko" ? "내 기기" : "This PC"}
            </span>
          )}
          {!isLocal && activeCursor && (
            <span className="text-[10px] font-semibold px-1.5 py-0.5 rounded bg-[#1E4BFF] text-white">
              {lang === "ko" ? "제어 중" : "Active"}
            </span>
          )}
        </div>

        {/* Screen center icon + name */}
        <div className="flex items-center gap-2.5">
          <div className="w-9 h-9 rounded-lg bg-white/10 flex items-center justify-center text-white shrink-0">
            {os === "macos" ? <Laptop className="w-4.5 h-4.5" /> : <Monitor className="w-4.5 h-4.5" />}
          </div>
          <div className="min-w-0">
            <div className="text-[13.5px] font-semibold text-white truncate leading-tight">
              {name}
            </div>
            <div className="text-[11px] text-slate-400 truncate mt-0.5">{subtitle}</div>
          </div>
        </div>

        {address && (
          <div className="mt-3 pt-2 border-t border-white/10 font-mono-code text-[10.5px] text-slate-400 truncate">
            {address}
          </div>
        )}
      </div>

      {/* Subtle hardware stand / base */}
      {os === "macos" ? (
        <div className="w-[86%] h-1.5 rounded-b-md bg-[#9AA4B4]" />
      ) : (
        <div className="flex flex-col items-center">
          <div className="w-7 h-2 bg-[#9AA4B4]" />
          <div className="w-16 h-1 rounded-full bg-[#8792A4]" />
        </div>
      )}
    </div>
  );
};

export const DeviceList: React.FC<DeviceListProps> = ({
  profile,
  p2pEndpointId,
  p2pOnline,
  p2pCustomRelay,
  interfaces,
  peers,
  config,
  session,
  busy,
  t,
  lang,
  onConnectPeer,
  onConnectSavedDevice,
  onSaveDevice,
  onRemoveSavedDevice,
  onConnectManualIp,
  onConnectP2p,
  onConnectRelay,
  onToggleRelayHost,
  onDisconnect,
  onOpenRemote,
  onOpenLayout,
  onForceSwitch,
}) => {
  const [manualAddr, setManualAddr] = useState("");
  const [p2pTargetId, setP2pTargetId] = useState("");
  const [relayAddr, setRelayAddr] = useState(config.relay_server_addr);
  const [relayCode, setRelayCode] = useState("");
  const [copiedText, setCopiedText] = useState<string | null>(null);
  const [showAdvanced, setShowAdvanced] = useState(false);

  // Add / Edit saved device modal state
  const [modalOpen, setModalOpen] = useState(false);
  const [editId, setEditId] = useState<string>("");
  const [formName, setFormName] = useState("");
  const [formOs, setFormOs] = useState<OsType>("windows");
  const [formAddresses, setFormAddresses] = useState("");
  const [formP2pId, setFormP2pId] = useState("");
  const [formRelayServer, setFormRelayServer] = useState("");
  const [formRelayCode, setFormRelayCode] = useState("");

  const copyText = (val: string) => {
    navigator.clipboard?.writeText(val);
    setCopiedText(val);
    setTimeout(() => setCopiedText(null), 1500);
  };

  const isTrusted = (deviceId: string) =>
    config.trusted_peers.some((tp) => tp.device_id === deviceId);

  const isSaved = (deviceId: string) =>
    config.saved_devices.some((sd) => sd.id === deviceId);

  const activePlacement = session.peer
    ? config.placements.find((p) => p.peer_device_id === session.peer?.device_id)
    : undefined;

  const primaryIface = interfaces[0];
  const primaryAddress = primaryIface ? `${primaryIface.ip}:${profile.control_port}` : null;
  const quickPeer = !session.connected && peers.length > 0 ? peers[0] : null;

  const openAddModal = () => {
    setEditId("");
    setFormName("");
    setFormOs(profile.os === "macos" ? "windows" : "macos");
    setFormAddresses("");
    setFormP2pId("");
    setFormRelayServer(config.relay_server_addr);
    setFormRelayCode("");
    setModalOpen(true);
  };

  const openEditModal = (sd: SavedDevice) => {
    setEditId(sd.id);
    setFormName(sd.name);
    setFormOs(sd.os);
    setFormAddresses(sd.addresses.join(", "));
    setFormP2pId(sd.p2p_endpoint_id ?? "");
    setFormRelayServer(sd.relay_server ?? "");
    setFormRelayCode(sd.relay_room_code ?? "");
    setModalOpen(true);
  };

  const submitDeviceForm = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!formName.trim()) return;
    const addresses = formAddresses
      .split(",")
      .map((s) => s.trim())
      .filter(Boolean);
    const existing = config.saved_devices.find((d) => d.id === editId);
    await onSaveDevice({
      id: editId,
      name: formName.trim(),
      os: formOs,
      addresses,
      p2p_endpoint_id: formP2pId.trim() || null,
      relay_server: formRelayServer.trim() || null,
      relay_room_code: formRelayCode.trim() ? formRelayCode.trim().toUpperCase() : null,
      public_key_b64: existing?.public_key_b64 ?? null,
      pinned: true,
      last_connected_ms: existing?.last_connected_ms ?? Date.now(),
      remote_overrides: existing?.remote_overrides ?? null,
    });
    setModalOpen(false);
  };

  const saveDiscoveredPeer = async (peer: DiscoveredPeer) => {
    await onSaveDevice({
      id: peer.device_id,
      name: peer.name,
      os: peer.os,
      addresses: peer.endpoints.map((e) => `${e.ip}:${e.port}`),
      relay_server: null,
      relay_room_code: null,
      public_key_b64: peer.public_key_b64,
      pinned: true,
      last_connected_ms: Date.now(),
    });
  };

  return (
    <div className="space-y-5 max-w-5xl mx-auto">
      {/* Compact Header */}
      <div className="flex flex-wrap items-end justify-between gap-3">
        <div>
          <h2 className="font-display text-[22px] font-bold tracking-tight text-[#12161F]">
            {t.devices.title}
          </h2>
          <p className="text-[13px] text-[#4B5566] mt-0.5">{t.devices.subtitle}</p>
        </div>
        <div className="inline-flex items-center gap-1.5 text-[11.5px] font-medium text-[#4B5566] bg-white px-3 py-1.5 rounded-lg border border-[#D5DBE4]">
          <Lock className="w-3.5 h-3.5 text-[#0D9F6E]" />
          <span>E2EE X25519</span>
        </div>
      </div>

      {/* CENTERPIECE: Live Spatial Desk Bridge Stage */}
      <section className="console-plate overflow-hidden">
        <div className="bg-[#E5E9F0] desk-grid px-6 py-6">
          <div className="flex flex-col md:flex-row items-center justify-between gap-5">
            {/* Left: This Computer */}
            <HardwareScreenNode
              os={profile.os}
              name={profile.name}
              subtitle={t.devices.displaysCount(profile.displays.length)}
              address={primaryAddress ?? `:${profile.control_port}`}
              activeCursor={!session.connected || !session.controlling_peer}
              isLocal
              lang={lang}
            />

            {/* Center: Signal Wire & Live Telemetry */}
            <div className="flex-1 w-full md:w-auto flex flex-col items-center justify-center min-w-[160px] px-2">
              {session.connected && session.peer ? (
                <>
                  <div className="inline-flex items-center gap-1.5 px-2.5 py-1 rounded-full bg-white border border-[#D5DBE4] text-[11.5px] font-semibold text-[#12161F] mb-2.5">
                    {session.is_wired ? (
                      <Cable className="w-3.5 h-3.5 text-[#0D9F6E]" />
                    ) : (
                      <Wifi className="w-3.5 h-3.5 text-[#1E4BFF]" />
                    )}
                    <span>
                      {session.transport
                        ? t.transport[session.transport]
                        : session.transport_label}
                    </span>
                    {session.transport_protocol && (
                      <span
                        className={`font-mono-code text-[10px] font-bold px-1.5 py-0.5 rounded uppercase ${
                          session.transport_protocol === "quic"
                            ? "bg-[#EEF2FF] text-[#1E4BFF]"
                            : "bg-[#F1F5F9] text-[#4B5566]"
                        }`}
                      >
                        {session.transport_protocol}
                      </span>
                    )}
                    {session.rtt_ms !== null && (
                      <span
                        className={`font-mono-code text-[11px] pl-1 border-l border-[#D5DBE4] ${
                          session.link_quality === "poor"
                            ? "text-[#DC2626]"
                            : session.link_quality === "fair"
                            ? "text-[#D97706]"
                            : "text-[#0D9F6E]"
                        }`}
                      >
                        {session.rtt_ms}ms
                        {session.jitter_ms != null && session.jitter_ms > 0
                          ? ` ±${session.jitter_ms}`
                          : ""}
                      </span>
                    )}
                  </div>

                  {/* Animated live signal bridge */}
                  <div className="w-full h-[3px] rounded-full bridge-wire-live" />

                  <div className="mt-2 text-[11px] font-medium text-[#4B5566]">
                    {session.controlling_peer
                      ? lang === "ko"
                        ? `${session.peer.name} 화면 제어 중`
                        : `Controlling ${session.peer.name}`
                      : lang === "ko"
                      ? "화면 가장자리로 커서를 넘겨 제어"
                      : "Move cursor past edge to switch"}
                  </div>
                </>
              ) : (
                <>
                  <div
                    className={`inline-flex items-center gap-1.5 px-2.5 py-1 rounded-full border text-[11.5px] font-medium mb-2.5 ${
                      session.reconnecting
                        ? "bg-[#FFFBEB] border-[#FCD34D] text-[#92400E]"
                        : "bg-white border-[#D5DBE4] text-[#4B5566]"
                    }`}
                  >
                    <Radio
                      className={`w-3.5 h-3.5 ${
                        session.reconnecting ? "text-[#D97706] animate-pulse" : "text-[#1E4BFF]"
                      }`}
                    />
                    <span>
                      {session.reconnecting
                        ? lang === "ko"
                          ? `재연결 시도 중 (#${session.reconnect_attempt ?? 1})`
                          : `Reconnecting (#${session.reconnect_attempt ?? 1})`
                        : peers.length > 0
                        ? lang === "ko"
                          ? `주변 기기 ${peers.length}대 발견됨`
                          : `${peers.length} nearby device${peers.length > 1 ? "s" : ""} ready`
                        : t.nav.listeningNearby}
                    </span>
                  </div>
                  <div className="w-full border-t-2 border-dashed border-[#B7C0CE]" />
                  <div className="mt-2 text-[11px] text-[#647084]">
                    {lang === "ko"
                      ? "같은 Wi-Fi 또는 USB-C 케이블 자동 탐색"
                      : "Auto-discovering on Wi-Fi or USB-C"}
                  </div>
                </>
              )}
            </div>

            {/* Right: Connected Peer OR Quick-Connect Target Slot */}
            {session.connected && session.peer ? (
              <HardwareScreenNode
                os={session.peer.os}
                name={session.peer.name}
                subtitle={t.devices.displaysCount(session.peer.displays.length)}
                address={session.remote_addr ?? undefined}
                activeCursor={session.controlling_peer}
                lang={lang}
              />
            ) : quickPeer ? (
              <div className="w-full max-w-[230px] rounded-xl bg-white border border-[#C7D2FE] p-4 flex flex-col justify-between gap-3">
                <div className="flex items-center gap-2.5 min-w-0">
                  <div className="w-9 h-9 rounded-lg bg-[#EEF2FF] text-[#1E4BFF] flex items-center justify-center shrink-0">
                    {quickPeer.os === "macos" ? (
                      <Laptop className="w-4.5 h-4.5" />
                    ) : (
                      <Monitor className="w-4.5 h-4.5" />
                    )}
                  </div>
                  <div className="min-w-0">
                    <div className="text-[13px] font-semibold text-[#12161F] truncate">
                      {quickPeer.name}
                    </div>
                    <div className="text-[11px] text-[#4B5566]">
                      {t.transport[quickPeer.best_transport]}
                    </div>
                  </div>
                </div>
                <button
                  disabled={busy}
                  onClick={() => onConnectPeer(quickPeer.device_id)}
                  className="w-full py-2 rounded-lg bg-[#1E4BFF] hover:bg-[#143CE0] disabled:opacity-50 text-white text-xs font-semibold transition-colors cursor-pointer flex items-center justify-center gap-1.5"
                >
                  <PlugZap className="w-3.5 h-3.5" />
                  {isTrusted(quickPeer.device_id)
                    ? t.devices.instantConnect
                    : t.devices.pairConnect}
                </button>
              </div>
            ) : (
              <div className="w-full max-w-[230px] rounded-xl border-2 border-dashed border-[#BDC6D4] bg-white/55 px-4 py-7 text-center">
                <Monitor className="w-5 h-5 text-[#7A8599] mx-auto mb-1.5" />
                <div className="text-xs font-semibold text-[#4B5566]">
                  {lang === "ko" ? "연결할 컴퓨터 대기 중" : "Waiting for a computer"}
                </div>
                <p className="text-[11px] text-[#647084] mt-1 leading-snug">
                  {lang === "ko"
                    ? "상대 PC에서 Cross Remote 실행 필요"
                    : "Open Cross Remote on your other PC"}
                </p>
              </div>
            )}
          </div>
        </div>

        {/* Integrated Primary Action Bar (when connected) */}
        {session.connected && session.peer && (
          <div className="px-5 py-3 bg-white border-t border-[#D5DBE4] flex flex-wrap items-center justify-between gap-2.5">
            <div className="flex flex-wrap items-center gap-2">
              <button
                onClick={onOpenRemote}
                className="px-4 py-2 rounded-lg bg-[#1E4BFF] hover:bg-[#143CE0] text-white text-xs font-semibold transition-colors cursor-pointer flex items-center gap-1.5"
              >
                <Monitor className="w-3.5 h-3.5" />
                {t.devices.remoteDesktop}
              </button>
              <button
                onClick={() =>
                  onForceSwitch(
                    activePlacement?.edge ?? "right",
                    activePlacement?.target_display_id
                  )
                }
                className="px-3.5 py-2 rounded-lg bg-[#EEF1F5] hover:bg-[#E2E7EF] text-[#12161F] border border-[#D5DBE4] text-xs font-semibold transition-colors cursor-pointer flex items-center gap-1.5"
              >
                <ArrowRightLeft className="w-3.5 h-3.5 text-[#1E4BFF]" />
                {t.devices.switchCursorNow}
              </button>
              <button
                onClick={onOpenLayout}
                className="px-3.5 py-2 rounded-lg bg-white hover:bg-[#F5F7FA] text-[#4B5566] border border-[#D5DBE4] text-xs font-semibold transition-colors cursor-pointer flex items-center gap-1.5"
              >
                <LayoutGrid className="w-3.5 h-3.5" />
                {t.nav.layout}
              </button>
            </div>

            <button
              onClick={onDisconnect}
              className="px-3 py-2 rounded-lg text-[#DC2626] hover:bg-[#FEF2F2] border border-transparent hover:border-[#FECACA] text-xs font-semibold transition-colors cursor-pointer flex items-center gap-1.5"
            >
              <Unplug className="w-3.5 h-3.5" />
              {t.devices.disconnect}
            </button>
          </div>
        )}
      </section>

      {/* TWO-COLUMN STREAMLINED DEVICE DOCK */}
      <div className="grid grid-cols-1 lg:grid-cols-2 gap-4">
        {/* Saved Devices */}
        <section className="console-plate flex flex-col">
          <div className="px-4 py-3.5 border-b border-[#E3E7EE] flex items-center justify-between gap-2">
            <div className="flex items-center gap-2 min-w-0">
              <Bookmark className="w-4 h-4 text-[#1E4BFF] shrink-0" />
              <h3 className="text-[13.5px] font-bold text-[#12161F] truncate">
                {t.devices.savedDevicesTitle}
              </h3>
              <span className="font-mono-code text-[11px] px-1.5 py-0.5 rounded bg-[#EEF1F5] text-[#4B5566]">
                {config.saved_devices.length}
              </span>
            </div>
            <button
              onClick={openAddModal}
              className="px-2.5 py-1.5 rounded-lg bg-[#12161F] hover:bg-[#232B3A] text-white text-[11.5px] font-semibold flex items-center gap-1 transition-colors cursor-pointer shrink-0"
            >
              <Plus className="w-3.5 h-3.5" />
              {t.devices.addDeviceBtn}
            </button>
          </div>

          <div className="p-3 flex-1">
            {config.saved_devices.length === 0 ? (
              <div className="rounded-lg border border-dashed border-[#D5DBE4] bg-[#F8FAFC] py-8 px-4 text-center">
                <p className="text-xs text-[#647084] leading-relaxed">
                  {t.devices.savedDevicesEmpty}
                </p>
              </div>
            ) : (
              <div className="divide-y divide-[#E3E7EE]">
                {config.saved_devices.map((sd) => {
                  const livePeer = peers.find((p) => p.device_id === sd.id);
                  const isOnline = Boolean(livePeer);
                  const connectedToThis = session.connected && session.peer?.device_id === sd.id;
                  const liveBadge = livePeer ? transportBadgeStyle(livePeer.best_transport) : null;

                  return (
                    <div
                      key={sd.id}
                      className="py-3 first:pt-1 last:pb-1 flex items-center justify-between gap-3"
                    >
                      <div className="flex items-center gap-3 min-w-0">
                        <div className="relative w-9 h-9 rounded-lg bg-[#EEF1F5] border border-[#D5DBE4] flex items-center justify-center text-[#12161F] shrink-0">
                          {sd.os === "macos" ? (
                            <Laptop className="w-4 h-4" />
                          ) : (
                            <Monitor className="w-4 h-4" />
                          )}
                          <span
                            className={`absolute -top-1 -right-1 w-2.5 h-2.5 rounded-full border-2 border-white ${
                              connectedToThis || isOnline ? "bg-[#0D9F6E]" : "bg-[#CBD5E1]"
                            }`}
                          />
                        </div>
                        <div className="min-w-0">
                          <div className="flex items-center gap-1.5">
                            <span className="text-[13px] font-semibold text-[#12161F] truncate">
                              {sd.name}
                            </span>
                            {liveBadge ? (
                              <span
                                className={`inline-flex items-center gap-1 text-[10px] font-semibold px-1.5 py-0.5 rounded border shrink-0 ${liveBadge.className}`}
                              >
                                {liveBadge.isWired
                                  ? t.devices.wiredShort
                                  : t.transport[livePeer!.best_transport]}
                              </span>
                            ) : sd.p2p_endpoint_id ? (
                              <span className="inline-flex items-center gap-1 text-[10px] font-semibold px-1.5 py-0.5 rounded border shrink-0 bg-[#ECFEFF] text-[#0E7490] border-[#A5F3FC]">
                                <Globe className="w-2.5 h-2.5" />
                                {t.devices.p2pReadyBadge}
                              </span>
                            ) : null}
                          </div>
                          <div className="text-[11px] text-[#647084] font-mono-code truncate mt-0.5">
                            {sd.addresses[0] ??
                              (sd.p2p_endpoint_id
                                ? `P2P ${sd.p2p_endpoint_id.slice(0, 10)}…${sd.p2p_endpoint_id.slice(-4)}`
                                : sd.relay_room_code
                                ? `${t.devices.relayConfigured} ${sd.relay_room_code}`
                                : sd.os === "macos"
                                ? "macOS"
                                : "Windows")}
                          </div>
                        </div>
                      </div>

                      <div className="flex items-center gap-1 shrink-0">
                        <button
                          onClick={() => openEditModal(sd)}
                          className="p-1.5 rounded-md text-[#647084] hover:text-[#12161F] hover:bg-[#EEF1F5] cursor-pointer"
                          title={t.devices.editDevice}
                        >
                          <Pencil className="w-3.5 h-3.5" />
                        </button>
                        <button
                          onClick={() => onRemoveSavedDevice(sd.id)}
                          className="p-1.5 rounded-md text-[#647084] hover:text-[#DC2626] hover:bg-[#FEF2F2] cursor-pointer"
                          title={t.devices.deleteDevice}
                        >
                          <Trash2 className="w-3.5 h-3.5" />
                        </button>
                        {connectedToThis ? (
                          <button
                            onClick={onOpenRemote}
                            className="ml-1 px-3 py-1.5 rounded-lg bg-[#0D9F6E] hover:bg-[#059669] text-white text-[11.5px] font-semibold transition-colors cursor-pointer"
                          >
                            {t.devices.remoteDesktop}
                          </button>
                        ) : (
                          <button
                            disabled={busy}
                            onClick={() => onConnectSavedDevice(sd.id)}
                            className="ml-1 px-3 py-1.5 rounded-lg bg-[#1E4BFF] hover:bg-[#143CE0] disabled:opacity-50 text-white text-[11.5px] font-semibold transition-colors cursor-pointer"
                          >
                            {t.devices.connect}
                          </button>
                        )}
                      </div>
                    </div>
                  );
                })}
              </div>
            )}
          </div>
        </section>

        {/* Nearby Auto-Discovered Devices */}
        <section className="console-plate flex flex-col">
          <div className="px-4 py-3.5 border-b border-[#E3E7EE] flex items-center justify-between gap-2">
            <div className="flex items-center gap-2 min-w-0">
              <Radio className="w-4 h-4 text-[#0D9F6E] shrink-0" />
              <h3 className="text-[13.5px] font-bold text-[#12161F] truncate">
                {t.devices.nearbyTitle}
              </h3>
              <span className="font-mono-code text-[11px] px-1.5 py-0.5 rounded bg-[#EEF1F5] text-[#4B5566]">
                {peers.length}
              </span>
            </div>
            <span className="text-[11px] text-[#647084] truncate">{t.devices.scanningHint}</span>
          </div>

          <div className="p-3 flex-1">
            {peers.length === 0 ? (
              <div className="rounded-lg border border-dashed border-[#D5DBE4] bg-[#F8FAFC] py-8 px-4 text-center">
                <p className="text-xs font-semibold text-[#4B5566]">{t.devices.lookingTitle}</p>
                <p className="text-[11px] text-[#647084] mt-1 leading-relaxed">
                  {t.devices.lookingDesc}
                </p>
              </div>
            ) : (
              <div className="divide-y divide-[#E3E7EE]">
                {peers.map((peer) => {
                  const badge = transportBadgeStyle(peer.best_transport);
                  const connectedToThis =
                    session.connected && session.peer?.device_id === peer.device_id;
                  const trusted = isTrusted(peer.device_id);
                  const saved = isSaved(peer.device_id);

                  return (
                    <div
                      key={peer.device_id}
                      className="py-3 first:pt-1 last:pb-1 flex items-center justify-between gap-3"
                    >
                      <div className="flex items-center gap-3 min-w-0">
                        <div className="w-9 h-9 rounded-lg bg-[#EEF1F5] border border-[#D5DBE4] flex items-center justify-center text-[#12161F] shrink-0">
                          {peer.os === "macos" ? (
                            <Laptop className="w-4 h-4" />
                          ) : (
                            <Monitor className="w-4 h-4" />
                          )}
                        </div>
                        <div className="min-w-0">
                          <div className="flex items-center gap-1.5">
                            <span className="text-[13px] font-semibold text-[#12161F] truncate">
                              {peer.name}
                            </span>
                            {trusted && (
                              <span title={t.devices.trustedTooltip}>
                                <ShieldCheck className="w-3.5 h-3.5 text-[#0D9F6E] shrink-0" />
                              </span>
                            )}
                            <span
                              className={`inline-flex items-center gap-1 text-[10px] font-semibold px-1.5 py-0.5 rounded border shrink-0 ${badge.className}`}
                            >
                              {badge.isWired ? (
                                <Cable className="w-2.5 h-2.5" />
                              ) : (
                                <Wifi className="w-2.5 h-2.5" />
                              )}
                              {t.transport[peer.best_transport]}
                            </span>
                          </div>
                          <div className="text-[11px] text-[#647084] font-mono-code truncate mt-0.5">
                            {peer.endpoints[0]?.ip ?? ""}
                          </div>
                        </div>
                      </div>

                      <div className="flex items-center gap-1.5 shrink-0">
                        <button
                          onClick={() => saveDiscoveredPeer(peer)}
                          title={saved ? t.devices.savedBadge : t.devices.saveDeviceBtn}
                          className={`p-1.5 rounded-md border transition-colors cursor-pointer ${
                            saved
                              ? "bg-[#FFFBEB] text-[#D97706] border-[#FDE68A]"
                              : "bg-white text-[#647084] border-[#D5DBE4] hover:text-[#12161F]"
                          }`}
                        >
                          <Star className={`w-3.5 h-3.5 ${saved ? "fill-[#F59E0B]" : ""}`} />
                        </button>
                        {connectedToThis ? (
                          <button
                            onClick={onOpenRemote}
                            className="px-3 py-1.5 rounded-lg bg-[#0D9F6E] hover:bg-[#059669] text-white text-[11.5px] font-semibold transition-colors cursor-pointer"
                          >
                            {t.devices.remoteDesktop}
                          </button>
                        ) : (
                          <button
                            disabled={busy}
                            onClick={() => onConnectPeer(peer.device_id)}
                            className="px-3 py-1.5 rounded-lg bg-[#1E4BFF] hover:bg-[#143CE0] disabled:opacity-50 text-white text-[11.5px] font-semibold transition-colors cursor-pointer"
                          >
                            {trusted ? t.devices.instantConnect : t.devices.pairConnect}
                          </button>
                        )}
                      </div>
                    </div>
                  );
                })}
              </div>
            )}
          </div>
        </section>
      </div>

      {/* COLLAPSIBLE UTILITY DOCK: Direct IP, Relay & Local Addresses */}
      <section className="console-plate overflow-hidden">
        <div className="px-4 py-3 flex flex-wrap items-center justify-between gap-3 bg-[#F8FAFC]">
          <div className="flex flex-wrap items-center gap-2.5 min-w-0">
            <span className="text-xs font-semibold text-[#4B5566]">{t.devices.thisComputer}</span>
            {primaryAddress && (
              <button
                onClick={() => copyText(primaryAddress)}
                className="inline-flex items-center gap-1.5 px-2.5 py-1 rounded-md bg-white border border-[#D5DBE4] hover:border-[#1E4BFF] text-xs font-mono-code text-[#12161F] transition-colors cursor-pointer"
                title={t.devices.copyAddr}
              >
                <span>{primaryAddress}</span>
                {copiedText === primaryAddress ? (
                  <Check className="w-3.5 h-3.5 text-[#0D9F6E]" />
                ) : (
                  <Copy className="w-3.5 h-3.5 text-[#647084]" />
                )}
              </button>
            )}
            {p2pEndpointId && (
              <button
                onClick={() => copyText(p2pEndpointId)}
                className="inline-flex items-center gap-1.5 px-2.5 py-1 rounded-md bg-white border border-[#A5F3FC] hover:border-[#0E7490] text-xs font-mono-code text-[#0E7490] transition-colors cursor-pointer"
                title={t.devices.p2pCopyId}
              >
                <span
                  className={`w-2 h-2 rounded-full ${
                    p2pOnline ? "bg-[#0D9F6E]" : "bg-[#94A3B8]"
                  }`}
                />
                <span className="font-sans text-[11px] font-semibold">P2P</span>
                <span>
                  {p2pEndpointId.slice(0, 6)}…{p2pEndpointId.slice(-4)}
                </span>
                {copiedText === p2pEndpointId ? (
                  <Check className="w-3.5 h-3.5 text-[#0D9F6E]" />
                ) : (
                  <Copy className="w-3.5 h-3.5 text-[#0E7490]/75" />
                )}
              </button>
            )}
            {session.relay_hosting && (
              <span className="text-[11px] font-semibold px-2 py-0.5 rounded bg-[#FFFBEB] text-[#B45309] border border-[#FDE68A]">
                {t.devices.waitingRelay}
              </span>
            )}
          </div>

          <button
            type="button"
            onClick={() => setShowAdvanced((v) => !v)}
            className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-white hover:bg-[#EEF1F5] border border-[#D5DBE4] text-xs font-semibold text-[#12161F] transition-colors cursor-pointer"
          >
            <Globe className="w-3.5 h-3.5 text-[#1E4BFF]" />
            <span>{t.devices.advancedDockBtn}</span>
            {showAdvanced ? (
              <ChevronUp className="w-3.5 h-3.5 text-[#647084]" />
            ) : (
              <ChevronDown className="w-3.5 h-3.5 text-[#647084]" />
            )}
          </button>
        </div>

        {showAdvanced && (
          <div className="p-5 border-t border-[#D5DBE4] space-y-5 bg-white">
            {/* Cross-Network Global P2P (Zero Port Forwarding) */}
            <div className="p-4 rounded-xl bg-[#F0FDFA] border border-[#99F6E4] space-y-3">
              <div className="flex flex-wrap items-center justify-between gap-2">
                <div>
                  <div className="flex items-center gap-2">
                    <Globe className="w-4 h-4 text-[#0E7490]" />
                    <h4 className="text-xs font-bold text-[#12161F]">{t.devices.p2pTitle}</h4>
                  </div>
                  <p className="text-[11.5px] text-[#4B5566] mt-0.5">{t.devices.p2pDesc}</p>
                </div>
                <span
                  className={`inline-flex items-center gap-1.5 px-2.5 py-1 rounded-full text-[11px] font-semibold border ${
                    p2pOnline
                      ? "bg-white text-[#047857] border-[#A7F3D0]"
                      : "bg-white text-[#647084] border-[#CBD5E1]"
                  }`}
                >
                  <span
                    className={`w-2 h-2 rounded-full ${
                      p2pOnline ? "bg-[#0D9F6E]" : "bg-[#94A3B8]"
                    }`}
                  />
                  {p2pOnline
                    ? `${t.devices.p2pOnlineTag} · ${
                        p2pCustomRelay
                          ? t.devices.p2pCustomRelayTag
                          : t.devices.p2pBuiltInRelayTag
                      }`
                    : t.devices.p2pOfflineTag}
                </span>
              </div>

              <div className="grid grid-cols-1 lg:grid-cols-2 gap-3">
                <div className="space-y-1">
                  <label className="text-[11px] font-semibold text-[#0E7490]">
                    {t.devices.p2pMyIdLabel}
                  </label>
                  <div className="flex items-center gap-2 px-3 py-2 rounded-lg bg-white border border-[#CCFBF1]">
                    <code className="flex-1 font-mono-code text-[11px] text-[#12161F] truncate">
                      {p2pEndpointId || "—"}
                    </code>
                    {p2pEndpointId && (
                      <button
                        type="button"
                        onClick={() => copyText(p2pEndpointId)}
                        className="text-[#0E7490] hover:text-[#12161F] cursor-pointer shrink-0"
                        title={t.devices.p2pCopyId}
                      >
                        {copiedText === p2pEndpointId ? (
                          <Check className="w-3.5 h-3.5 text-[#0D9F6E]" />
                        ) : (
                          <Copy className="w-3.5 h-3.5" />
                        )}
                      </button>
                    )}
                  </div>
                </div>

                <div className="space-y-1">
                  <label className="text-[11px] font-semibold text-[#0E7490]">
                    {t.devices.p2pConnectBtn}
                  </label>
                  <div className="flex gap-2">
                    <input
                      type="text"
                      value={p2pTargetId}
                      onChange={(e) => setP2pTargetId(e.target.value)}
                      placeholder={t.devices.p2pInputPlaceholder}
                      className="flex-1 px-3 py-2 rounded-lg border border-[#CCFBF1] text-xs font-mono-code focus:outline-none focus:border-[#0E7490] bg-white"
                    />
                    <button
                      type="button"
                      disabled={busy || !p2pTargetId.trim() || !p2pOnline}
                      onClick={() => onConnectP2p(p2pTargetId)}
                      className="px-4 py-2 rounded-lg bg-[#0E7490] hover:bg-[#155E75] disabled:opacity-40 text-white text-xs font-semibold transition-colors cursor-pointer shrink-0"
                    >
                      {t.devices.p2pConnectBtn}
                    </button>
                  </div>
                </div>
              </div>
            </div>

            <div className="grid grid-cols-1 lg:grid-cols-2 gap-6">
            {/* Manual IP & Relay Join */}
            <div className="space-y-4">
              <div>
                <h4 className="text-xs font-bold text-[#12161F]">{t.devices.directTitle}</h4>
                <p className="text-[11.5px] text-[#647084] mt-0.5">{t.devices.directDesc}</p>
              </div>

              <div className="space-y-1.5">
                <label className="text-xs font-medium text-[#4B5566]">
                  {t.devices.directAddrLabel}
                </label>
                <div className="flex gap-2">
                  <input
                    type="text"
                    value={manualAddr}
                    onChange={(e) => setManualAddr(e.target.value)}
                    placeholder={t.devices.directAddrPlaceholder}
                    className="flex-1 px-3 py-2 rounded-lg border border-[#D5DBE4] text-xs font-mono-code focus:outline-none focus:border-[#1E4BFF] bg-[#F8FAFC]"
                  />
                  <button
                    disabled={busy || !manualAddr.trim()}
                    onClick={() => onConnectManualIp(manualAddr)}
                    className="px-4 py-2 rounded-lg bg-[#12161F] hover:bg-[#232B3A] disabled:opacity-40 text-white text-xs font-semibold transition-colors cursor-pointer"
                  >
                    {t.devices.connect}
                  </button>
                </div>
              </div>

              <div className="space-y-2 pt-2 border-t border-[#E3E7EE]">
                <label className="text-xs font-medium text-[#4B5566]">
                  {t.devices.relayRoomLabel}
                </label>
                <input
                  type="text"
                  value={relayAddr}
                  onChange={(e) => setRelayAddr(e.target.value)}
                  placeholder={t.devices.relayServerPlaceholder}
                  className="w-full px-3 py-2 rounded-lg border border-[#D5DBE4] text-xs font-mono-code focus:outline-none focus:border-[#1E4BFF] bg-[#F8FAFC]"
                />
                <div className="flex gap-2">
                  <input
                    type="text"
                    value={relayCode}
                    onChange={(e) => setRelayCode(e.target.value.toUpperCase())}
                    placeholder={t.devices.relayCodePlaceholder}
                    className="flex-1 px-3 py-2 rounded-lg border border-[#D5DBE4] text-xs font-mono-code uppercase focus:outline-none focus:border-[#1E4BFF] bg-[#F8FAFC]"
                  />
                  <button
                    disabled={busy || !relayAddr.trim() || !relayCode.trim()}
                    onClick={() => onConnectRelay(relayAddr, relayCode)}
                    className="px-4 py-2 rounded-lg bg-[#1E4BFF] hover:bg-[#143CE0] disabled:opacity-40 text-white text-xs font-semibold transition-colors cursor-pointer"
                  >
                    {t.devices.joinRoom}
                  </button>
                </div>
              </div>
            </div>

            {/* Active Local Interfaces + Relay Host */}
            <div className="space-y-4">
              <div>
                <h4 className="text-xs font-bold text-[#12161F]">{t.devices.activeInterfaces}</h4>
                <p className="text-[11.5px] text-[#647084] mt-0.5">
                  {profile.name} (TCP {profile.control_port})
                </p>
              </div>

              <div className="space-y-1.5 max-h-36 overflow-y-auto pr-1">
                {interfaces.map((iface) => {
                  const badge = transportBadgeStyle(iface.transport);
                  const full = `${iface.ip}:${profile.control_port}`;
                  return (
                    <div
                      key={`${iface.name}-${iface.ip}`}
                      className="flex items-center justify-between px-3 py-2 rounded-lg bg-[#F8FAFC] border border-[#E3E7EE]"
                    >
                      <div className="flex items-center gap-2 min-w-0">
                        <span
                          className={`text-[10px] font-semibold px-1.5 py-0.5 rounded border shrink-0 ${badge.className}`}
                        >
                          {badge.isWired ? t.devices.wiredShort : t.transport[iface.transport]}
                        </span>
                        <span className="font-mono-code text-xs text-[#12161F] truncate">
                          {iface.ip}
                        </span>
                        <span className="text-[11px] text-[#647084] truncate">({iface.name})</span>
                      </div>
                      <button
                        onClick={() => copyText(full)}
                        className="text-[#647084] hover:text-[#12161F] p-1 cursor-pointer"
                        title={t.devices.copyAddr}
                      >
                        {copiedText === full ? (
                          <Check className="w-3.5 h-3.5 text-[#0D9F6E]" />
                        ) : (
                          <Copy className="w-3.5 h-3.5" />
                        )}
                      </button>
                    </div>
                  );
                })}
              </div>

              <div className="p-3.5 rounded-lg bg-[#F8FAFC] border border-[#D5DBE4] flex items-center justify-between gap-3">
                <div>
                  <div className="text-xs font-semibold text-[#12161F]">
                    {t.devices.relayHostCode}
                  </div>
                  <div className="flex items-center gap-2 mt-1">
                    <code className="font-mono-code text-sm font-bold text-[#1E4BFF] tracking-wider">
                      {config.relay_room_code}
                    </code>
                    <button
                      onClick={() => copyText(config.relay_room_code)}
                      className="text-[#647084] hover:text-[#12161F] cursor-pointer"
                      title={t.devices.copyCode}
                    >
                      {copiedText === config.relay_room_code ? (
                        <Check className="w-3.5 h-3.5 text-[#0D9F6E]" />
                      ) : (
                        <Copy className="w-3.5 h-3.5" />
                      )}
                    </button>
                  </div>
                </div>
                <button
                  onClick={onToggleRelayHost}
                  className={`px-3.5 py-2 rounded-lg text-xs font-semibold transition-colors cursor-pointer ${
                    session.relay_hosting
                      ? "bg-[#FEF3C7] text-[#92400E] hover:bg-[#FDE68A]"
                      : "bg-[#12161F] text-white hover:bg-[#232B3A]"
                  }`}
                >
                  {session.relay_hosting ? t.devices.waitingRelay : t.devices.hostOnRelay}
                </button>
              </div>
            </div>
            </div>
          </div>
        )}
      </section>

      {/* Add / Edit Saved Device Modal */}
      {modalOpen && (
        <div className="fixed inset-0 z-50 bg-[#12161F]/45 backdrop-blur-[2px] flex items-center justify-center p-4">
          <form
            onSubmit={submitDeviceForm}
            className="bg-white rounded-xl border border-[#D5DBE4] max-w-md w-full p-6 space-y-4 shadow-xl"
          >
            <div className="flex items-center justify-between">
              <h3 className="font-display text-base font-bold text-[#12161F]">
                {editId ? t.devices.editDeviceTitle : t.devices.addDeviceTitle}
              </h3>
              <button
                type="button"
                onClick={() => setModalOpen(false)}
                className="text-[#647084] hover:text-[#12161F] cursor-pointer"
              >
                <X className="w-4 h-4" />
              </button>
            </div>

            <div className="space-y-3">
              <div>
                <label className="text-xs font-semibold text-[#4B5566]">
                  {t.devices.deviceNameField}
                </label>
                <input
                  type="text"
                  required
                  value={formName}
                  onChange={(e) => setFormName(e.target.value)}
                  placeholder="My Windows Desktop"
                  className="mt-1 w-full px-3 py-2 rounded-lg border border-[#D5DBE4] text-xs bg-[#F8FAFC] focus:outline-none focus:border-[#1E4BFF]"
                />
              </div>

              <div>
                <label className="text-xs font-semibold text-[#4B5566]">{t.devices.osField}</label>
                <div className="mt-1 grid grid-cols-2 gap-2">
                  {(["windows", "macos"] as OsType[]).map((os) => (
                    <button
                      type="button"
                      key={os}
                      onClick={() => setFormOs(os)}
                      className={`py-2 rounded-lg text-xs font-semibold border transition-colors cursor-pointer ${
                        formOs === os
                          ? "bg-[#1E4BFF] text-white border-[#1E4BFF]"
                          : "bg-white text-[#4B5566] border-[#D5DBE4] hover:bg-[#F5F7FA]"
                      }`}
                    >
                      {os === "macos" ? "macOS" : "Windows"}
                    </button>
                  ))}
                </div>
              </div>

              <div>
                <label className="text-xs font-semibold text-[#4B5566]">
                  {t.devices.addressesField}
                </label>
                <input
                  type="text"
                  value={formAddresses}
                  onChange={(e) => setFormAddresses(e.target.value)}
                  placeholder={t.devices.addressesPlaceholder}
                  className="mt-1 w-full px-3 py-2 rounded-lg border border-[#D5DBE4] text-xs font-mono-code bg-[#F8FAFC] focus:outline-none focus:border-[#1E4BFF]"
                />
              </div>

              <div>
                <label className="text-xs font-semibold text-[#4B5566]">
                  {t.devices.p2pFieldOptional}
                </label>
                <input
                  type="text"
                  value={formP2pId}
                  onChange={(e) => setFormP2pId(e.target.value)}
                  placeholder={t.devices.p2pInputPlaceholder}
                  className="mt-1 w-full px-3 py-2 rounded-lg border border-[#D5DBE4] text-xs font-mono-code bg-[#F8FAFC] focus:outline-none focus:border-[#0E7490]"
                />
              </div>

              <div className="grid grid-cols-2 gap-2.5">
                <div>
                  <label className="text-xs font-semibold text-[#4B5566]">
                    {t.devices.relayServerOptional}
                  </label>
                  <input
                    type="text"
                    value={formRelayServer}
                    onChange={(e) => setFormRelayServer(e.target.value)}
                    placeholder="host:24802"
                    className="mt-1 w-full px-3 py-2 rounded-lg border border-[#D5DBE4] text-xs font-mono-code bg-[#F8FAFC] focus:outline-none focus:border-[#1E4BFF]"
                  />
                </div>
                <div>
                  <label className="text-xs font-semibold text-[#4B5566]">
                    {t.devices.relayCodeOptional}
                  </label>
                  <input
                    type="text"
                    value={formRelayCode}
                    onChange={(e) => setFormRelayCode(e.target.value.toUpperCase())}
                    placeholder="CR-XXXX-XXXX"
                    className="mt-1 w-full px-3 py-2 rounded-lg border border-[#D5DBE4] text-xs font-mono-code uppercase bg-[#F8FAFC] focus:outline-none focus:border-[#1E4BFF]"
                  />
                </div>
              </div>
            </div>

            <div className="flex justify-end gap-2 pt-2">
              <button
                type="button"
                onClick={() => setModalOpen(false)}
                className="px-4 py-2 rounded-lg border border-[#D5DBE4] text-xs font-semibold text-[#4B5566] hover:bg-[#F5F7FA] cursor-pointer"
              >
                {t.devices.cancel}
              </button>
              <button
                type="submit"
                className="px-4 py-2 rounded-lg bg-[#1E4BFF] hover:bg-[#143CE0] text-white text-xs font-semibold cursor-pointer"
              >
                {t.devices.save}
              </button>
            </div>
          </form>
        </div>
      )}
    </div>
  );
};
