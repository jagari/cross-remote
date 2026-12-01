import React, { useState } from "react";
import {
  ArrowRight,
  Cable,
  Check,
  Copy,
  Globe,
  Laptop,
  Lock,
  Monitor,
  PlugZap,
  Radio,
  ShieldCheck,
  Unplug,
  Wifi,
} from "lucide-react";
import { transportBadgeStyle } from "../api";
import type {
  AppConfig,
  DeviceProfile,
  DiscoveredPeer,
  EdgeDirection,
  LocalInterfaceInfo,
  SessionSnapshot,
} from "../types";

interface DeviceListProps {
  profile: DeviceProfile;
  interfaces: LocalInterfaceInfo[];
  peers: DiscoveredPeer[];
  config: AppConfig;
  session: SessionSnapshot;
  busy: boolean;
  onConnectPeer: (deviceId: string) => Promise<void>;
  onConnectManualIp: (addr: string) => Promise<void>;
  onConnectRelay: (relayAddr: string, roomCode: string) => Promise<void>;
  onToggleRelayHost: () => Promise<void>;
  onDisconnect: () => Promise<void>;
  onOpenRemote: () => void;
  onForceSwitch: (edge: EdgeDirection) => Promise<void>;
}

export const DeviceList: React.FC<DeviceListProps> = ({
  profile,
  interfaces,
  peers,
  config,
  session,
  busy,
  onConnectPeer,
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

  const copyText = (val: string) => {
    navigator.clipboard?.writeText(val);
    setCopiedText(val);
    setTimeout(() => setCopiedText(null), 1500);
  };

  const isTrusted = (deviceId: string) =>
    config.trusted_peers.some((t) => t.device_id === deviceId);

  return (
    <div className="space-y-6 max-w-5xl mx-auto">
      {/* Header */}
      <div className="flex items-end justify-between">
        <div>
          <h2 className="text-2xl font-semibold tracking-tight text-slate-900">
            Devices & Connections
          </h2>
          <p className="text-sm text-slate-500 mt-1">
            Wired USB/Ethernet links are automatically prioritized over Wi-Fi with E2EE security.
          </p>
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
                    {session.is_wired ? "WIRED" : "WIRELESS"} · {session.transport_label}
                  </span>
                </div>
                <div className="flex items-center gap-4 mt-1.5 text-xs text-slate-300">
                  <span className="font-mono-code">{session.remote_addr}</span>
                  <span>RTT: {session.rtt_ms !== null ? `${session.rtt_ms} ms` : "measuring…"}</span>
                  <span>
                    {session.peer.displays.length} display
                    {session.peer.displays.length === 1 ? "" : "s"}
                  </span>
                  {session.controlling_peer && (
                    <span className="text-sky-300 font-semibold">
                      Controlling remote cursor
                    </span>
                  )}
                </div>
              </div>
            </div>

            <div className="flex items-center gap-2.5">
              <button
                onClick={() => onForceSwitch("right")}
                className="px-3.5 py-2 rounded-xl bg-white/10 hover:bg-white/20 text-xs font-medium transition cursor-pointer flex items-center gap-1.5"
              >
                <ArrowRight className="w-3.5 h-3.5" />
                Switch Cursor Now
              </button>
              <button
                onClick={onOpenRemote}
                className="px-4 py-2 rounded-xl bg-blue-500 hover:bg-blue-400 text-xs font-semibold transition cursor-pointer flex items-center gap-1.5 shadow-sm"
              >
                <Monitor className="w-3.5 h-3.5" />
                Remote Desktop
              </button>
              <button
                onClick={onDisconnect}
                className="px-3 py-2 rounded-xl bg-red-500/20 hover:bg-red-500/30 text-red-200 text-xs font-medium transition cursor-pointer flex items-center gap-1.5"
              >
                <Unplug className="w-3.5 h-3.5" />
                Disconnect
              </button>
            </div>
          </div>
        </div>
      )}

      {/* Nearby Auto-Discovered Devices */}
      <section className="apple-card p-5">
        <div className="flex items-center justify-between mb-4">
          <div className="flex items-center gap-2">
            <Radio className="w-4 h-4 text-blue-600" />
            <h3 className="text-sm font-semibold text-slate-900">
              Nearby Devices (Auto-Discovery)
            </h3>
          </div>
          <span className="text-xs text-slate-500">
            Scanning USB-C / Thunderbolt, Ethernet & Wi-Fi
          </span>
        </div>

        {peers.length === 0 ? (
          <div className="rounded-xl border border-dashed border-slate-200 bg-slate-50/70 py-10 px-6 text-center">
            <div className="w-10 h-10 rounded-full bg-blue-50 text-blue-600 flex items-center justify-center mx-auto mb-3">
              <Wifi className="w-5 h-5" />
            </div>
            <p className="text-sm font-medium text-slate-800">
              Looking for your Windows PC or Mac…
            </p>
            <p className="text-xs text-slate-500 mt-1 max-w-md mx-auto">
              Open Cross Remote on your other computer over the same Wi-Fi, Ethernet, or a direct
              USB-C / Thunderbolt cable and it will appear here automatically.
            </p>
          </div>
        ) : (
          <div className="grid grid-cols-1 md:grid-cols-2 gap-3.5">
            {peers.map((peer) => {
              const badge = transportBadgeStyle(peer.best_transport);
              const connectedToThis = session.connected && session.peer?.device_id === peer.device_id;
              const trusted = isTrusted(peer.device_id);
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
                            <span title="Trusted device — zero-click reconnect">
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
                      {badge.label}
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

                  <div className="flex justify-end">
                    {connectedToThis ? (
                      <button
                        onClick={onOpenRemote}
                        className="px-3.5 py-1.5 rounded-lg bg-emerald-600 hover:bg-emerald-700 text-white text-xs font-semibold transition cursor-pointer"
                      >
                        Connected · Open Remote
                      </button>
                    ) : (
                      <button
                        disabled={busy}
                        onClick={() => onConnectPeer(peer.device_id)}
                        className="px-4 py-1.5 rounded-lg bg-blue-600 hover:bg-blue-700 disabled:opacity-50 text-white text-xs font-semibold transition cursor-pointer flex items-center gap-1.5"
                      >
                        <PlugZap className="w-3.5 h-3.5" />
                        {trusted ? "Instant Connect" : "Pair & Connect"}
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
        {/* Direct IP & WAN Relay (Jump Desktop Style) */}
        <section className="apple-card p-5 space-y-5">
          <div>
            <h3 className="text-sm font-semibold text-slate-900 flex items-center gap-2">
              <Globe className="w-4 h-4 text-blue-600" />
              Direct IP & Remote Access (Anywhere)
            </h3>
            <p className="text-xs text-slate-500 mt-0.5">
              Connect via USB/Ethernet IP, Tailscale/ZeroTier, or an E2EE Relay room code.
            </p>
          </div>

          {/* Direct IP */}
          <div className="space-y-2">
            <label className="text-xs font-medium text-slate-700">
              Direct Address (LAN / USB IP / Tailscale)
            </label>
            <div className="flex gap-2">
              <input
                type="text"
                value={manualAddr}
                onChange={(e) => setManualAddr(e.target.value)}
                placeholder="e.g. 192.168.1.42 or 169.254.10.2:24800"
                className="flex-1 px-3 py-2 rounded-xl border border-slate-200 text-xs font-mono-code focus:outline-none focus:border-blue-500 bg-slate-50/50"
              />
              <button
                disabled={busy || !manualAddr.trim()}
                onClick={() => onConnectManualIp(manualAddr)}
                className="px-4 py-2 rounded-xl bg-slate-900 hover:bg-slate-800 disabled:opacity-40 text-white text-xs font-semibold transition cursor-pointer"
              >
                Connect
              </button>
            </div>
          </div>

          <hr className="border-slate-100" />

          {/* Cloud Relay */}
          <div className="space-y-2.5">
            <label className="text-xs font-medium text-slate-700">
              Remote Relay Room (Outside Home Network)
            </label>
            <input
              type="text"
              value={relayAddr}
              onChange={(e) => setRelayAddr(e.target.value)}
              placeholder="Relay server host:port (e.g. relay.example.com:24802)"
              className="w-full px-3 py-2 rounded-xl border border-slate-200 text-xs font-mono-code focus:outline-none focus:border-blue-500 bg-slate-50/50"
            />
            <div className="flex gap-2">
              <input
                type="text"
                value={relayCode}
                onChange={(e) => setRelayCode(e.target.value.toUpperCase())}
                placeholder="Remote Room Code (CR-XXXX-XXXX)"
                className="flex-1 px-3 py-2 rounded-xl border border-slate-200 text-xs font-mono-code uppercase focus:outline-none focus:border-blue-500 bg-slate-50/50"
              />
              <button
                disabled={busy || !relayAddr.trim() || !relayCode.trim()}
                onClick={() => onConnectRelay(relayAddr, relayCode)}
                className="px-4 py-2 rounded-xl bg-blue-600 hover:bg-blue-700 disabled:opacity-40 text-white text-xs font-semibold transition cursor-pointer"
              >
                Join Room
              </button>
            </div>
          </div>
        </section>

        {/* This Device Card */}
        <section className="apple-card p-5 space-y-4">
          <div className="flex items-center justify-between">
            <div>
              <h3 className="text-sm font-semibold text-slate-900">This Computer</h3>
              <p className="text-xs text-slate-500 mt-0.5">
                {profile.name} · Port {profile.control_port}
              </p>
            </div>
            <span className="text-[11px] font-semibold px-2.5 py-1 rounded-full bg-slate-100 text-slate-700">
              {profile.os === "macos" ? "macOS" : "Windows"}
            </span>
          </div>

          {/* Local interfaces */}
          <div className="space-y-1.5">
            <div className="text-xs font-medium text-slate-600">
              Active Network Interfaces (Wired prioritized)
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
                        className={`text-[10px] font-semibold px-2 py-0.5 rounded-full border ${badge.className}`}
                      >
                        {badge.isWired ? "Wired" : badge.label}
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
                      title="Copy address"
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

          {/* Relay Host Toggle for unattended remote access */}
          <div className="p-3.5 rounded-xl bg-slate-50 border border-slate-200/70 flex items-center justify-between gap-3">
            <div>
              <div className="text-xs font-semibold text-slate-800">
                Remote Relay Host Code
              </div>
              <div className="flex items-center gap-2 mt-1">
                <code className="font-mono-code text-sm font-semibold text-blue-700 tracking-wider">
                  {config.relay_room_code}
                </code>
                <button
                  onClick={() => copyText(config.relay_room_code)}
                  className="text-slate-400 hover:text-slate-700 cursor-pointer"
                  title="Copy room code"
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
              {session.relay_hosting ? "Waiting on Relay…" : "Host on Relay"}
            </button>
          </div>
        </section>
      </div>
    </div>
  );
};
