import React, { useState } from "react";
import {
  ArrowRight,
  Bookmark,
  Cable,
  Check,
  Copy,
  Globe,
  Laptop,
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
import type { Translations } from "../i18n";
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
  interfaces: LocalInterfaceInfo[];
  peers: DiscoveredPeer[];
  config: AppConfig;
  session: SessionSnapshot;
  busy: boolean;
  t: Translations;
  onConnectPeer: (deviceId: string) => Promise<void>;
  onConnectSavedDevice: (id: string) => Promise<void>;
  onSaveDevice: (device: SavedDevice) => Promise<void>;
  onRemoveSavedDevice: (id: string) => Promise<void>;
  onConnectManualIp: (addr: string) => Promise<void>;
  onConnectRelay: (relayAddr: string, roomCode: string) => Promise<void>;
  onToggleRelayHost: () => Promise<void>;
  onDisconnect: () => Promise<void>;
  onOpenRemote: () => void;
  onForceSwitch: (edge: EdgeDirection, targetDisplayId?: number | null) => Promise<void>;
}

export const DeviceList: React.FC<DeviceListProps> = ({
  profile,
  interfaces,
  peers,
  config,
  session,
  busy,
  t,
  onConnectPeer,
  onConnectSavedDevice,
  onSaveDevice,
  onRemoveSavedDevice,
  onConnectManualIp,
  onConnectRelay,
  onToggleRelayHost,
  onDisconnect,
  onOpenRemote,
  onForceSwitch,
}) => {
  const [manualAddr, setManualAddr] = useState("");
  const [relayAddr, setRelayAddr] = useState(config.relay_server_addr);
  const [relayCode, setRelayCode] = useState("");
  const [copiedText, setCopiedText] = useState<string | null>(null);

  // Add / Edit saved device modal state
  const [modalOpen, setModalOpen] = useState(false);
  const [editId, setEditId] = useState<string>("");
  const [formName, setFormName] = useState("");
  const [formOs, setFormOs] = useState<OsType>("windows");
  const [formAddresses, setFormAddresses] = useState("");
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

  const openAddModal = () => {
    setEditId("");
    setFormName("");
    setFormOs(profile.os === "macos" ? "windows" : "macos");
    setFormAddresses("");
    setFormRelayServer(config.relay_server_addr);
    setFormRelayCode("");
    setModalOpen(true);
  };

  const openEditModal = (sd: SavedDevice) => {
    setEditId(sd.id);
    setFormName(sd.name);
    setFormOs(sd.os);
    setFormAddresses(sd.addresses.join(", "));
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
      relay_server: formRelayServer.trim() || null,
      relay_room_code: formRelayCode.trim() ? formRelayCode.trim().toUpperCase() : null,
      public_key_b64: existing?.public_key_b64 ?? null,
      pinned: true,
      last_connected_ms: existing?.last_connected_ms ?? Date.now(),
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
    <div className="space-y-6 max-w-5xl mx-auto">
      {/* Header */}
      <div className="flex items-end justify-between">
        <div>
          <h2 className="text-2xl font-semibold tracking-tight text-slate-900">
            {t.devices.title}
          </h2>
          <p className="text-sm text-slate-500 mt-1">{t.devices.subtitle}</p>
        </div>
        <div className="flex items-center gap-2 text-xs text-slate-500 bg-white px-3 py-1.5 rounded-full border border-slate-200/80">
          <Lock className="w-3.5 h-3.5 text-emerald-600" />
          <span>X25519 + ChaCha20-Poly1305</span>
        </div>
      </div>

      {/* Active Session Hero Banner */}
      {session.connected && session.peer && (
        <div className="rounded-2xl bg-gradient-to-r from-slate-900 via-slate-800 to-blue-950 text-white p-6 shadow-lg border border-slate-800">
          <div className="flex flex-wrap items-center justify-between gap-4">
            <div className="flex items-center gap-4">
              <div className="w-12 h-12 rounded-2xl bg-white/10 backdrop-blur flex items-center justify-center">
                {session.peer.os === "macos" ? (
                  <Laptop className="w-6 h-6 text-sky-300" />
                ) : (
                  <Monitor className="w-6 h-6 text-sky-300" />
                )}
              </div>
              <div>
                <div className="flex items-center gap-2.5">
                  <h3 className="text-lg font-semibold">{session.peer.name}</h3>
                  <span className="text-[11px] font-semibold px-2.5 py-0.5 rounded-full bg-emerald-500/20 text-emerald-300 border border-emerald-400/30">
                    {session.is_wired ? t.devices.wiredTag : t.devices.wirelessTag} ·{" "}
                    {session.transport ? t.transport[session.transport] : session.transport_label}
                  </span>
                </div>
                <div className="flex items-center gap-4 mt-1.5 text-xs text-slate-300">
                  <span className="font-mono-code">{session.remote_addr}</span>
                  <span>
                    RTT: {session.rtt_ms !== null ? `${session.rtt_ms} ms` : t.devices.measuring}
                  </span>
                  <span>{t.devices.displaysCount(session.peer.displays.length)}</span>
                  {session.controlling_peer && (
                    <span className="text-sky-300 font-semibold">
                      {t.devices.controllingRemote}
                    </span>
                  )}
                </div>
              </div>
            </div>

            <div className="flex items-center gap-2.5">
              <button
                onClick={() =>
                  onForceSwitch(
                    activePlacement?.edge ?? "right",
                    activePlacement?.target_display_id
                  )
                }
                className="px-3.5 py-2 rounded-xl bg-white/10 hover:bg-white/20 text-xs font-medium transition cursor-pointer flex items-center gap-1.5"
              >
                <ArrowRight className="w-3.5 h-3.5" />
                {t.devices.switchCursorNow}
              </button>
              <button
                onClick={onOpenRemote}
                className="px-4 py-2 rounded-xl bg-blue-500 hover:bg-blue-400 text-xs font-semibold transition cursor-pointer flex items-center gap-1.5 shadow-sm"
              >
                <Monitor className="w-3.5 h-3.5" />
                {t.devices.remoteDesktop}
              </button>
              <button
                onClick={onDisconnect}
                className="px-3 py-2 rounded-xl bg-red-500/20 hover:bg-red-500/30 text-red-200 text-xs font-medium transition cursor-pointer flex items-center gap-1.5"
              >
                <Unplug className="w-3.5 h-3.5" />
                {t.devices.disconnect}
              </button>
            </div>
          </div>
        </div>
      )}

      {/* My Saved Devices */}
      <section className="apple-card p-5">
        <div className="flex items-center justify-between gap-3 mb-4">
          <div>
            <div className="flex items-center gap-2">
              <Bookmark className="w-4 h-4 text-blue-600" />
              <h3 className="text-sm font-semibold text-slate-900">
                {t.devices.savedDevicesTitle}
              </h3>
            </div>
            <p className="text-xs text-slate-500 mt-0.5">{t.devices.savedDevicesSubtitle}</p>
          </div>
          <button
            onClick={openAddModal}
            className="px-3 py-1.5 rounded-xl bg-slate-900 hover:bg-slate-800 text-white text-xs font-semibold flex items-center gap-1.5 transition cursor-pointer shrink-0"
          >
            <Plus className="w-3.5 h-3.5" />
            {t.devices.addDeviceBtn}
          </button>
        </div>

        {config.saved_devices.length === 0 ? (
          <div className="rounded-xl border border-dashed border-slate-200 bg-slate-50/70 py-7 px-5 text-center">
            <p className="text-xs text-slate-500">{t.devices.savedDevicesEmpty}</p>
          </div>
        ) : (
          <div className="grid grid-cols-1 md:grid-cols-2 gap-3.5">
            {config.saved_devices.map((sd) => {
              const livePeer = peers.find((p) => p.device_id === sd.id);
              const isOnline = Boolean(livePeer);
              const connectedToThis = session.connected && session.peer?.device_id === sd.id;
              const liveBadge = livePeer ? transportBadgeStyle(livePeer.best_transport) : null;

              return (
                <div
                  key={sd.id}
                  className={`p-4 rounded-xl border transition flex flex-col justify-between gap-3 ${
                    connectedToThis
                      ? "border-blue-300 bg-blue-50/40"
                      : "border-slate-200/80 bg-white hover:border-slate-300"
                  }`}
                >
                  <div className="flex items-start justify-between gap-2">
                    <div className="flex items-center gap-3 min-w-0">
                      <div className="w-10 h-10 rounded-xl bg-slate-100 flex items-center justify-center text-slate-700 shrink-0">
                        {sd.os === "macos" ? (
                          <Laptop className="w-5 h-5" />
                        ) : (
                          <Monitor className="w-5 h-5" />
                        )}
                      </div>
                      <div className="min-w-0">
                        <div className="flex items-center gap-1.5">
                          <span
                            className={`w-2 h-2 rounded-full shrink-0 ${
                              connectedToThis || isOnline ? "bg-emerald-500" : "bg-slate-300"
                            }`}
                          />
                          <span className="text-sm font-semibold text-slate-900 truncate">
                            {sd.name}
                          </span>
                        </div>
                        <p className="text-[11px] text-slate-500 mt-0.5">
                          {sd.os === "macos" ? "macOS" : "Windows"} ·{" "}
                          {connectedToThis || isOnline
                            ? t.devices.onlineBadge
                            : t.devices.offlineBadge}
                        </p>
                      </div>
                    </div>

                    <div className="flex items-center gap-1 shrink-0">
                      {liveBadge && (
                        <span
                          className={`inline-flex items-center gap-1 text-[10px] font-medium px-2 py-0.5 rounded-full border ${liveBadge.className}`}
                        >
                          {liveBadge.isWired ? (
                            <Cable className="w-3 h-3" />
                          ) : (
                            <Wifi className="w-3 h-3" />
                          )}
                          {liveBadge.isWired
                            ? t.devices.wiredShort
                            : t.transport[livePeer!.best_transport]}
                        </span>
                      )}
                      <button
                        onClick={() => openEditModal(sd)}
                        className="p-1.5 rounded-lg text-slate-400 hover:text-slate-700 hover:bg-slate-100 cursor-pointer"
                        title={t.devices.editDevice}
                      >
                        <Pencil className="w-3.5 h-3.5" />
                      </button>
                      <button
                        onClick={() => onRemoveSavedDevice(sd.id)}
                        className="p-1.5 rounded-lg text-slate-400 hover:text-red-600 hover:bg-red-50 cursor-pointer"
                        title={t.devices.deleteDevice}
                      >
                        <Trash2 className="w-3.5 h-3.5" />
                      </button>
                    </div>
                  </div>

                  {/* Saved endpoints + Relay badge */}
                  <div className="flex flex-wrap gap-1.5">
                    {sd.addresses.slice(0, 3).map((addr) => (
                      <span
                        key={addr}
                        className="font-mono-code text-[11px] px-2 py-0.5 rounded-md bg-slate-100 text-slate-600"
                      >
                        {addr}
                      </span>
                    ))}
                    {sd.relay_room_code && (
                      <span className="font-mono-code text-[11px] px-2 py-0.5 rounded-md bg-amber-50 text-amber-700 border border-amber-200/70">
                        {t.devices.relayConfigured}: {sd.relay_room_code}
                      </span>
                    )}
                  </div>

                  <div className="flex justify-end">
                    {connectedToThis ? (
                      <button
                        onClick={onOpenRemote}
                        className="px-3.5 py-1.5 rounded-lg bg-emerald-600 hover:bg-emerald-700 text-white text-xs font-semibold transition cursor-pointer"
                      >
                        {t.devices.connectedOpenRemote}
                      </button>
                    ) : (
                      <button
                        disabled={busy}
                        onClick={() => onConnectSavedDevice(sd.id)}
                        className="px-4 py-1.5 rounded-lg bg-blue-600 hover:bg-blue-700 disabled:opacity-50 text-white text-xs font-semibold transition cursor-pointer flex items-center gap-1.5"
                      >
                        <PlugZap className="w-3.5 h-3.5" />
                        {t.devices.connect}
                      </button>
                    )}
                  </div>
                </div>
              );
            })}
          </div>
        )}
      </section>

      {/* Nearby Auto-Discovered Devices */}
      <section className="apple-card p-5">
        <div className="flex items-center justify-between mb-4">
          <div className="flex items-center gap-2">
            <Radio className="w-4 h-4 text-blue-600" />
            <h3 className="text-sm font-semibold text-slate-900">{t.devices.nearbyTitle}</h3>
          </div>
          <span className="text-xs text-slate-500">{t.devices.scanningHint}</span>
        </div>

        {peers.length === 0 ? (
          <div className="rounded-xl border border-dashed border-slate-200 bg-slate-50/70 py-10 px-6 text-center">
            <div className="w-10 h-10 rounded-full bg-blue-50 text-blue-600 flex items-center justify-center mx-auto mb-3">
              <Wifi className="w-5 h-5" />
            </div>
            <p className="text-sm font-medium text-slate-800">{t.devices.lookingTitle}</p>
            <p className="text-xs text-slate-500 mt-1 max-w-md mx-auto">
              {t.devices.lookingDesc}
            </p>
          </div>
        ) : (
          <div className="grid grid-cols-1 md:grid-cols-2 gap-3.5">
            {peers.map((peer) => {
              const badge = transportBadgeStyle(peer.best_transport);
              const connectedToThis =
                session.connected && session.peer?.device_id === peer.device_id;
              const trusted = isTrusted(peer.device_id);
              const saved = isSaved(peer.device_id);
              return (
                <div
                  key={peer.device_id}
                  className={`p-4 rounded-xl border transition flex flex-col justify-between gap-3 ${
                    connectedToThis
                      ? "border-blue-300 bg-blue-50/40"
                      : "border-slate-200/80 bg-white hover:border-slate-300"
                  }`}
                >
                  <div className="flex items-start justify-between gap-3">
                    <div className="flex items-center gap-3">
                      <div className="w-10 h-10 rounded-xl bg-slate-100 flex items-center justify-center text-slate-700">
                        {peer.os === "macos" ? (
                          <Laptop className="w-5 h-5" />
                        ) : (
                          <Monitor className="w-5 h-5" />
                        )}
                      </div>
                      <div>
                        <div className="flex items-center gap-1.5">
                          <span className="text-sm font-semibold text-slate-900">
                            {peer.name}
                          </span>
                          {trusted && (
                            <span title={t.devices.trustedTooltip}>
                              <ShieldCheck className="w-4 h-4 text-emerald-600" />
                            </span>
                          )}
                        </div>
                        <p className="text-xs text-slate-500 capitalize">
                          {peer.os === "macos" ? "macOS" : peer.os}
                        </p>
                      </div>
                    </div>

                    <span
                      className={`inline-flex items-center gap-1 text-[11px] font-medium px-2 py-0.5 rounded-full border ${badge.className}`}
                    >
                      {badge.isWired ? (
                        <Cable className="w-3 h-3" />
                      ) : (
                        <Wifi className="w-3 h-3" />
                      )}
                      {t.transport[peer.best_transport]}
                    </span>
                  </div>

                  {/* Multi-link endpoints */}
                  <div className="flex flex-wrap gap-1.5">
                    {peer.endpoints.slice(0, 3).map((ep) => (
                      <span
                        key={`${ep.ip}:${ep.port}`}
                        className="font-mono-code text-[11px] px-2 py-0.5 rounded-md bg-slate-100 text-slate-600"
                      >
                        {ep.ip}
                      </span>
                    ))}
                  </div>

                  <div className="flex items-center justify-between gap-2">
                    <button
                      onClick={() => saveDiscoveredPeer(peer)}
                      className={`px-2.5 py-1.5 rounded-lg text-[11px] font-medium border flex items-center gap-1 transition cursor-pointer ${
                        saved
                          ? "bg-amber-50 text-amber-700 border-amber-200"
                          : "bg-white text-slate-600 border-slate-200 hover:bg-slate-50"
                      }`}
                    >
                      <Star className={`w-3.5 h-3.5 ${saved ? "fill-amber-400 text-amber-500" : ""}`} />
                      {saved ? t.devices.savedBadge : t.devices.saveDeviceBtn}
                    </button>

                    {connectedToThis ? (
                      <button
                        onClick={onOpenRemote}
                        className="px-3.5 py-1.5 rounded-lg bg-emerald-600 hover:bg-emerald-700 text-white text-xs font-semibold transition cursor-pointer"
                      >
                        {t.devices.connectedOpenRemote}
                      </button>
                    ) : (
                      <button
                        disabled={busy}
                        onClick={() => onConnectPeer(peer.device_id)}
                        className="px-4 py-1.5 rounded-lg bg-blue-600 hover:bg-blue-700 disabled:opacity-50 text-white text-xs font-semibold transition cursor-pointer flex items-center gap-1.5"
                      >
                        <PlugZap className="w-3.5 h-3.5" />
                        {trusted ? t.devices.instantConnect : t.devices.pairConnect}
                      </button>
                    )}
                  </div>
                </div>
              );
            })}
          </div>
        )}
      </section>

      {/* Two-column Direct / Remote Access & This Device */}
      <div className="grid grid-cols-1 lg:grid-cols-2 gap-5">
        <section className="apple-card p-5 space-y-5">
          <div>
            <h3 className="text-sm font-semibold text-slate-900 flex items-center gap-2">
              <Globe className="w-4 h-4 text-blue-600" />
              {t.devices.directTitle}
            </h3>
            <p className="text-xs text-slate-500 mt-0.5">{t.devices.directDesc}</p>
          </div>

          <div className="space-y-2">
            <label className="text-xs font-medium text-slate-700">
              {t.devices.directAddrLabel}
            </label>
            <div className="flex gap-2">
              <input
                type="text"
                value={manualAddr}
                onChange={(e) => setManualAddr(e.target.value)}
                placeholder={t.devices.directAddrPlaceholder}
                className="flex-1 px-3 py-2 rounded-xl border border-slate-200 text-xs font-mono-code focus:outline-none focus:border-blue-500 bg-slate-50/50"
              />
              <button
                disabled={busy || !manualAddr.trim()}
                onClick={() => onConnectManualIp(manualAddr)}
                className="px-4 py-2 rounded-xl bg-slate-900 hover:bg-slate-800 disabled:opacity-40 text-white text-xs font-semibold transition cursor-pointer"
              >
                {t.devices.connect}
              </button>
            </div>
          </div>

          <hr className="border-slate-100" />

          <div className="space-y-2.5">
            <label className="text-xs font-medium text-slate-700">
              {t.devices.relayRoomLabel}
            </label>
            <input
              type="text"
              value={relayAddr}
              onChange={(e) => setRelayAddr(e.target.value)}
              placeholder={t.devices.relayServerPlaceholder}
              className="w-full px-3 py-2 rounded-xl border border-slate-200 text-xs font-mono-code focus:outline-none focus:border-blue-500 bg-slate-50/50"
            />
            <div className="flex gap-2">
              <input
                type="text"
                value={relayCode}
                onChange={(e) => setRelayCode(e.target.value.toUpperCase())}
                placeholder={t.devices.relayCodePlaceholder}
                className="flex-1 px-3 py-2 rounded-xl border border-slate-200 text-xs font-mono-code uppercase focus:outline-none focus:border-blue-500 bg-slate-50/50"
              />
              <button
                disabled={busy || !relayAddr.trim() || !relayCode.trim()}
                onClick={() => onConnectRelay(relayAddr, relayCode)}
                className="px-4 py-2 rounded-xl bg-blue-600 hover:bg-blue-700 disabled:opacity-40 text-white text-xs font-semibold transition cursor-pointer"
              >
                {t.devices.joinRoom}
              </button>
            </div>
          </div>
        </section>

        {/* This Device Card */}
        <section className="apple-card p-5 space-y-4">
          <div className="flex items-center justify-between">
            <div>
              <h3 className="text-sm font-semibold text-slate-900">{t.devices.thisComputer}</h3>
              <p className="text-xs text-slate-500 mt-0.5">
                {profile.name} · {t.devices.port} {profile.control_port} ·{" "}
                {t.devices.displaysCount(profile.displays.length)}
              </p>
            </div>
            <span className="text-[11px] font-semibold px-2.5 py-1 rounded-full bg-slate-100 text-slate-700">
              {profile.os === "macos" ? "macOS" : "Windows"}
            </span>
          </div>

          <div className="space-y-1.5">
            <div className="text-xs font-medium text-slate-600">
              {t.devices.activeInterfaces}
            </div>
            <div className="space-y-1.5 max-h-36 overflow-y-auto pr-1">
              {interfaces.map((iface) => {
                const badge = transportBadgeStyle(iface.transport);
                const full = `${iface.ip}:${profile.control_port}`;
                return (
                  <div
                    key={`${iface.name}-${iface.ip}`}
                    className="flex items-center justify-between px-3 py-2 rounded-xl bg-slate-50 border border-slate-200/60"
                  >
                    <div className="flex items-center gap-2 min-w-0">
                      <span
                        className={`text-[10px] font-semibold px-2 py-0.5 rounded-full border shrink-0 ${badge.className}`}
                      >
                        {badge.isWired ? t.devices.wiredShort : t.transport[iface.transport]}
                      </span>
                      <span className="font-mono-code text-xs text-slate-800 truncate">
                        {iface.ip}
                      </span>
                      <span className="text-[11px] text-slate-400 truncate">
                        ({iface.name})
                      </span>
                    </div>
                    <button
                      onClick={() => copyText(full)}
                      className="text-slate-400 hover:text-slate-700 p-1 cursor-pointer"
                      title={t.devices.copyAddr}
                    >
                      {copiedText === full ? (
                        <Check className="w-3.5 h-3.5 text-emerald-600" />
                      ) : (
                        <Copy className="w-3.5 h-3.5" />
                      )}
                    </button>
                  </div>
                );
              })}
            </div>
          </div>

          <div className="p-3.5 rounded-xl bg-slate-50 border border-slate-200/70 flex items-center justify-between gap-3">
            <div>
              <div className="text-xs font-semibold text-slate-800">
                {t.devices.relayHostCode}
              </div>
              <div className="flex items-center gap-2 mt-1">
                <code className="font-mono-code text-sm font-semibold text-blue-700 tracking-wider">
                  {config.relay_room_code}
                </code>
                <button
                  onClick={() => copyText(config.relay_room_code)}
                  className="text-slate-400 hover:text-slate-700 cursor-pointer"
                  title={t.devices.copyCode}
                >
                  {copiedText === config.relay_room_code ? (
                    <Check className="w-3.5 h-3.5 text-emerald-600" />
                  ) : (
                    <Copy className="w-3.5 h-3.5" />
                  )}
                </button>
              </div>
            </div>
            <button
              onClick={onToggleRelayHost}
              className={`px-3.5 py-2 rounded-xl text-xs font-semibold transition cursor-pointer ${
                session.relay_hosting
                  ? "bg-amber-100 text-amber-800 hover:bg-amber-200"
                  : "bg-slate-900 text-white hover:bg-slate-800"
              }`}
            >
              {session.relay_hosting ? t.devices.waitingRelay : t.devices.hostOnRelay}
            </button>
          </div>
        </section>
      </div>

      {/* Add / Edit Saved Device Modal */}
      {modalOpen && (
        <div className="fixed inset-0 z-50 bg-slate-900/40 backdrop-blur-sm flex items-center justify-center p-4">
          <form
            onSubmit={submitDeviceForm}
            className="bg-white rounded-2xl shadow-2xl border border-slate-200 max-w-md w-full p-6 space-y-4"
          >
            <div className="flex items-center justify-between">
              <h3 className="text-base font-semibold text-slate-900">
                {editId ? t.devices.editDeviceTitle : t.devices.addDeviceTitle}
              </h3>
              <button
                type="button"
                onClick={() => setModalOpen(false)}
                className="text-slate-400 hover:text-slate-700 cursor-pointer"
              >
                <X className="w-4 h-4" />
              </button>
            </div>

            <div className="space-y-3">
              <div>
                <label className="text-xs font-medium text-slate-700">
                  {t.devices.deviceNameField}
                </label>
                <input
                  type="text"
                  required
                  value={formName}
                  onChange={(e) => setFormName(e.target.value)}
                  placeholder="My Windows Desktop"
                  className="mt-1 w-full px-3 py-2 rounded-xl border border-slate-200 text-xs bg-slate-50/60 focus:outline-none focus:border-blue-500"
                />
              </div>

              <div>
                <label className="text-xs font-medium text-slate-700">
                  {t.devices.osField}
                </label>
                <div className="mt-1 grid grid-cols-2 gap-2">
                  {(["windows", "macos"] as OsType[]).map((os) => (
                    <button
                      type="button"
                      key={os}
                      onClick={() => setFormOs(os)}
                      className={`py-2 rounded-xl text-xs font-semibold border transition cursor-pointer ${
                        formOs === os
                          ? "bg-blue-600 text-white border-blue-600"
                          : "bg-white text-slate-700 border-slate-200 hover:bg-slate-50"
                      }`}
                    >
                      {os === "macos" ? "macOS" : "Windows"}
                    </button>
                  ))}
                </div>
              </div>

              <div>
                <label className="text-xs font-medium text-slate-700">
                  {t.devices.addressesField}
                </label>
                <input
                  type="text"
                  value={formAddresses}
                  onChange={(e) => setFormAddresses(e.target.value)}
                  placeholder={t.devices.addressesPlaceholder}
                  className="mt-1 w-full px-3 py-2 rounded-xl border border-slate-200 text-xs font-mono-code bg-slate-50/60 focus:outline-none focus:border-blue-500"
                />
              </div>

              <div className="grid grid-cols-2 gap-2.5">
                <div>
                  <label className="text-xs font-medium text-slate-700">
                    {t.devices.relayServerOptional}
                  </label>
                  <input
                    type="text"
                    value={formRelayServer}
                    onChange={(e) => setFormRelayServer(e.target.value)}
                    placeholder="host:24802"
                    className="mt-1 w-full px-3 py-2 rounded-xl border border-slate-200 text-xs font-mono-code bg-slate-50/60 focus:outline-none focus:border-blue-500"
                  />
                </div>
                <div>
                  <label className="text-xs font-medium text-slate-700">
                    {t.devices.relayCodeOptional}
                  </label>
                  <input
                    type="text"
                    value={formRelayCode}
                    onChange={(e) => setFormRelayCode(e.target.value.toUpperCase())}
                    placeholder="CR-XXXX-XXXX"
                    className="mt-1 w-full px-3 py-2 rounded-xl border border-slate-200 text-xs font-mono-code uppercase bg-slate-50/60 focus:outline-none focus:border-blue-500"
                  />
                </div>
              </div>
            </div>

            <div className="flex justify-end gap-2 pt-2">
              <button
                type="button"
                onClick={() => setModalOpen(false)}
                className="px-4 py-2 rounded-xl border border-slate-200 text-xs font-semibold text-slate-700 hover:bg-slate-50 cursor-pointer"
              >
                {t.devices.cancel}
              </button>
              <button
                type="submit"
                className="px-4 py-2 rounded-xl bg-blue-600 hover:bg-blue-700 text-white text-xs font-semibold cursor-pointer"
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
