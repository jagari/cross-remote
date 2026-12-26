import React, { useEffect, useState } from "react";
import {
  Activity,
  Check,
  CheckCircle2,
  Copy,
  Network,
  RefreshCw,
  Terminal,
  XCircle,
} from "lucide-react";
import { api, isTauriRuntime, transportBadgeStyle } from "../api";
import type { Translations } from "../i18n";
import type { DiagnosticsReport } from "../types";

interface DiagnosticsPanelProps {
  t: Translations;
}

function formatUptime(secs: number): string {
  const h = Math.floor(secs / 3600);
  const m = Math.floor((secs % 3600) / 60);
  const s = secs % 60;
  if (h > 0) return `${h}h ${m}m ${s}s`;
  if (m > 0) return `${m}m ${s}s`;
  return `${s}s`;
}

export const DiagnosticsPanel: React.FC<DiagnosticsPanelProps> = ({ t }) => {
  const [report, setReport] = useState<DiagnosticsReport | null>(null);
  const [copied, setCopied] = useState(false);

  const load = async () => {
    if (!isTauriRuntime()) return;
    try {
      const data = await api.getDiagnostics();
      setReport(data);
    } catch {
      // ignore transient error
    }
  };

  useEffect(() => {
    load();
    const id = window.setInterval(load, 3000);
    return () => window.clearInterval(id);
  }, []);

  const copyReport = () => {
    if (!report) return;
    navigator.clipboard?.writeText(JSON.stringify(report, null, 2));
    setCopied(true);
    setTimeout(() => setCopied(false), 1800);
  };

  return (
    <div className="space-y-6 max-w-5xl mx-auto">
      <div className="flex flex-wrap items-end justify-between gap-3">
        <div>
          <h2 className="font-display text-[22px] font-bold tracking-tight text-[#12161F]">
            {t.diagnostics.title}
          </h2>
          <p className="text-[13px] text-[#4B5566] mt-0.5">{t.diagnostics.subtitle}</p>
        </div>

        <div className="flex items-center gap-2">
          <button
            onClick={load}
            className="px-3 py-2 rounded-lg border border-[#D5DBE4] bg-white hover:bg-[#F5F7FA] text-xs font-semibold text-[#4B5566] flex items-center gap-1.5 cursor-pointer"
          >
            <RefreshCw className="w-3.5 h-3.5" />
            {t.diagnostics.refresh}
          </button>
          <button
            disabled={!report}
            onClick={copyReport}
            className="px-3.5 py-2 rounded-lg bg-[#12161F] hover:bg-[#232B3A] disabled:opacity-40 text-white text-xs font-semibold flex items-center gap-1.5 cursor-pointer"
          >
            {copied ? <Check className="w-3.5 h-3.5 text-emerald-400" /> : <Copy className="w-3.5 h-3.5" />}
            {copied ? t.diagnostics.copied : t.diagnostics.copyReport}
          </button>
        </div>
      </div>

      {report && (
        <>
          {/* Telemetry Metric Cards */}
          <div className="grid grid-cols-2 lg:grid-cols-4 gap-3.5">
            <MetricCard
              label={t.diagnostics.tcpListener}
              value={
                report.quic_listener_ok && report.tcp_listener_ok
                  ? `QUIC + TCP ${t.diagnostics.healthy}`
                  : report.tcp_listener_ok
                  ? `TCP ${t.diagnostics.healthy}`
                  : t.diagnostics.portError
              }
              sub={`QUIC/TCP ${report.control_port} · P2P ${
                report.p2p_online
                  ? report.p2p_custom_relay
                    ? "Custom"
                    : "Global"
                  : "Off"
              }`}
              ok={Boolean(report.quic_listener_ok || report.tcp_listener_ok)}
            />
            <MetricCard
              label={t.diagnostics.uptime}
              value={formatUptime(report.uptime_secs)}
              sub={`v${report.app_version} · ${report.os}`}
              ok
            />
            <MetricCard
              label={t.diagnostics.inputsSentRecv}
              value={`${report.input_events_sent.toLocaleString()} / ${report.input_events_received.toLocaleString()}`}
              sub={
                report.rtt_ms !== null
                  ? `${report.transport_protocol?.toUpperCase() ?? "LINK"} · RTT ${report.rtt_ms}ms${
                      report.jitter_ms != null ? ` (±${report.jitter_ms}ms)` : ""
                    }`
                  : report.transport_label
              }
              ok={report.connected}
            />
            <MetricCard
              label={t.diagnostics.videoSentDropped}
              value={`${report.frames_sent.toLocaleString()} / ${report.frames_dropped.toLocaleString()}`}
              sub={`${t.diagnostics.autoRecovery}: ${report.reconnect_count} · ${t.diagnostics.wiredUpgrades}: ${report.wired_upgrade_count}${
                (report.p2p_upgrade_count ?? 0) > 0 ? ` · P2P: ${report.p2p_upgrade_count}` : ""
              }`}
              ok
            />
          </div>

          {/* Interfaces */}
          <section className="apple-card p-5 space-y-3">
            <div className="flex items-center gap-2">
              <Network className="w-4 h-4 text-blue-600" />
              <h3 className="text-sm font-semibold text-slate-900">
                {t.diagnostics.networkInterfaces}
              </h3>
            </div>
            <div className="grid grid-cols-1 md:grid-cols-2 gap-2.5">
              {report.interfaces.map((iface) => {
                const badge = transportBadgeStyle(iface.transport);
                return (
                  <div
                    key={`${iface.name}-${iface.ip}`}
                    className="px-3.5 py-2.5 rounded-xl bg-slate-50 border border-slate-200/70 flex items-center justify-between gap-2 min-w-0"
                  >
                    <div className="min-w-0">
                      <div className="font-mono-code text-xs font-semibold text-slate-800 truncate">
                        {iface.ip}
                      </div>
                      <div className="text-[11px] text-slate-500 truncate">
                        {iface.name} · bcast {iface.broadcast}
                      </div>
                    </div>
                    <span
                      className={`text-[10px] font-semibold px-2 py-0.5 rounded-full border shrink-0 ${badge.className}`}
                    >
                      {t.transport[iface.transport]}
                    </span>
                  </div>
                );
              })}
            </div>
          </section>

          {/* Recent Engine Logs */}
          <section className="apple-card p-5 space-y-3">
            <div className="flex items-center gap-2">
              <Terminal className="w-4 h-4 text-blue-600" />
              <h3 className="text-sm font-semibold text-slate-900">
                {t.diagnostics.recentLogs}
              </h3>
            </div>

            {report.recent_logs.length === 0 ? (
              <p className="text-xs text-slate-500 py-4 text-center">{t.diagnostics.noLogs}</p>
            ) : (
              <div className="rounded-xl bg-slate-950 text-slate-200 p-3.5 font-mono-code text-[11px] space-y-1.5 max-h-72 overflow-y-auto">
                {report.recent_logs.map((entry, idx) => (
                  <div key={`${entry.timestamp_ms}-${idx}`} className="flex items-start gap-2.5 break-all">
                    <span className="text-slate-500 shrink-0">
                      {new Date(entry.timestamp_ms).toLocaleTimeString()}
                    </span>
                    <span
                      className={`uppercase font-semibold shrink-0 w-10 ${
                        entry.level === "error"
                          ? "text-red-400"
                          : entry.level === "warn"
                          ? "text-amber-400"
                          : "text-emerald-400"
                      }`}
                    >
                      {entry.level}
                    </span>
                    <span className="text-slate-200">{entry.message}</span>
                  </div>
                ))}
              </div>
            )}
          </section>
        </>
      )}
    </div>
  );
};

const MetricCard: React.FC<{
  label: string;
  value: string;
  sub: string;
  ok: boolean;
}> = ({ label, value, sub, ok }) => (
  <div className="apple-card p-4 space-y-1.5 min-w-0">
    <div className="flex items-center justify-between gap-1">
      <span className="text-[11px] font-medium text-slate-500 truncate">{label}</span>
      {ok ? (
        <CheckCircle2 className="w-3.5 h-3.5 text-emerald-500 shrink-0" />
      ) : (
        <XCircle className="w-3.5 h-3.5 text-slate-400 shrink-0" />
      )}
    </div>
    <div className="text-base font-semibold text-slate-900 font-mono-code truncate">
      {value}
    </div>
    <div className="text-[11px] text-slate-500 truncate flex items-center gap-1">
      <Activity className="w-3 h-3 text-slate-400 shrink-0" />
      <span className="truncate">{sub}</span>
    </div>
  </div>
);
