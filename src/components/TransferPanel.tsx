import React from "react";
import { open } from "@tauri-apps/plugin-dialog";
import {
  ArrowDownLeft,
  ArrowUpRight,
  CheckCircle2,
  ClipboardCopy,
  FileUp,
  Image as ImageIcon,
  XCircle,
} from "lucide-react";
import { formatBytes, isTauriRuntime } from "../api";
import type { ClipboardHistoryItem, SessionSnapshot, TransferItem } from "../types";

interface TransferPanelProps {
  session: SessionSnapshot;
  downloadDir: string;
  clipboardHistory: ClipboardHistoryItem[];
  transfers: TransferItem[];
  onSendFile: (path: string) => Promise<void>;
}

export const TransferPanel: React.FC<TransferPanelProps> = ({
  session,
  downloadDir,
  clipboardHistory,
  transfers,
  onSendFile,
}) => {
  const handlePickFile = async () => {
    if (!isTauriRuntime()) return;
    const selected = await open({
      multiple: true,
      directory: false,
      title: "Select file(s) to send to connected computer",
    });
    if (!selected) return;
    const paths = Array.isArray(selected) ? selected : [selected];
    for (const p of paths) {
      await onSendFile(p);
    }
  };

  return (
    <div className="space-y-6 max-w-5xl mx-auto">
      <div>
        <h2 className="text-2xl font-semibold tracking-tight text-slate-900">
          Clipboard & File Transfer
        </h2>
        <p className="text-sm text-slate-500 mt-1">
          Text and images copied on either computer sync automatically. Send any file with SHA-256 verification.
        </p>
      </div>

      <div className="grid grid-cols-1 lg:grid-cols-2 gap-5">
        {/* File Transfer Card */}
        <section className="apple-card p-5 flex flex-col gap-4">
          <div className="flex items-center justify-between">
            <div>
              <h3 className="text-sm font-semibold text-slate-900">Direct File Transfer</h3>
              <p className="text-xs text-slate-500 mt-0.5 truncate max-w-xs">
                Received files save to <span className="font-mono-code">{downloadDir}</span>
              </p>
            </div>
            <button
              disabled={!session.connected}
              onClick={handlePickFile}
              className="px-3.5 py-2 rounded-xl bg-blue-600 hover:bg-blue-700 disabled:opacity-40 text-white text-xs font-semibold flex items-center gap-1.5 transition cursor-pointer"
            >
              <FileUp className="w-3.5 h-3.5" />
              Send Files
            </button>
          </div>

          {transfers.length === 0 ? (
            <div className="rounded-xl border border-dashed border-slate-200 bg-slate-50/70 py-10 px-4 text-center">
              <FileUp className="w-6 h-6 text-slate-400 mx-auto mb-2" />
              <p className="text-xs font-medium text-slate-700">
                {session.connected
                  ? `Ready to send files to ${session.peer?.name}`
                  : "Connect a device to transfer files at full LAN / USB speed"}
              </p>
            </div>
          ) : (
            <div className="space-y-2.5 max-h-96 overflow-y-auto pr-1">
              {transfers.map((tr) => {
                const pct =
                  tr.total_bytes > 0
                    ? Math.min(100, Math.round((tr.transferred_bytes / tr.total_bytes) * 100))
                    : 100;
                return (
                  <div
                    key={tr.transfer_id}
                    className="p-3 rounded-xl bg-slate-50 border border-slate-200/70 space-y-2"
                  >
                    <div className="flex items-center justify-between gap-2">
                      <div className="flex items-center gap-2 min-w-0">
                        {tr.direction === "upload" ? (
                          <ArrowUpRight className="w-4 h-4 text-blue-600 shrink-0" />
                        ) : (
                          <ArrowDownLeft className="w-4 h-4 text-emerald-600 shrink-0" />
                        )}
                        <span className="text-xs font-semibold text-slate-800 truncate">
                          {tr.file_name}
                        </span>
                      </div>
                      <div className="flex items-center gap-1.5 shrink-0">
                        <span className="font-mono-code text-[11px] text-slate-500">
                          {formatBytes(tr.transferred_bytes)} / {formatBytes(tr.total_bytes)}
                        </span>
                        {tr.status === "completed" && (
                          <CheckCircle2 className="w-4 h-4 text-emerald-600" />
                        )}
                        {tr.status === "failed" && (
                          <XCircle className="w-4 h-4 text-red-500" />
                        )}
                      </div>
                    </div>

                    <div className="h-1.5 rounded-full bg-slate-200 overflow-hidden">
                      <div
                        className={`h-full transition-all ${
                          tr.status === "failed"
                            ? "bg-red-500"
                            : tr.status === "completed"
                            ? "bg-emerald-500"
                            : "bg-blue-600"
                        }`}
                        style={{ width: `${pct}%` }}
                      />
                    </div>
                    {tr.error && (
                      <p className="text-[11px] text-red-600">{tr.error}</p>
                    )}
                  </div>
                );
              })}
            </div>
          )}
        </section>

        {/* Shared Clipboard History */}
        <section className="apple-card p-5 flex flex-col gap-4">
          <div className="flex items-center justify-between">
            <div>
              <h3 className="text-sm font-semibold text-slate-900">
                Universal Clipboard Feed
              </h3>
              <p className="text-xs text-slate-500 mt-0.5">
                Live encrypted text & screenshot sync across macOS and Windows
              </p>
            </div>
            <span className="text-[11px] font-medium px-2.5 py-1 rounded-full bg-emerald-50 text-emerald-700 border border-emerald-200">
              Auto-Sync On
            </span>
          </div>

          {clipboardHistory.length === 0 ? (
            <div className="rounded-xl border border-dashed border-slate-200 bg-slate-50/70 py-10 px-4 text-center">
              <ClipboardCopy className="w-6 h-6 text-slate-400 mx-auto mb-2" />
              <p className="text-xs font-medium text-slate-700">
                Copy text or an image on either computer to see it appear here.
              </p>
            </div>
          ) : (
            <div className="space-y-2 max-h-96 overflow-y-auto pr-1">
              {clipboardHistory.map((item) => (
                <div
                  key={item.id}
                  className="p-3 rounded-xl bg-slate-50 border border-slate-200/70 flex items-start justify-between gap-3"
                >
                  <div className="min-w-0 flex-1">
                    <div className="flex items-center gap-2 mb-1">
                      <span
                        className={`text-[10px] font-semibold px-2 py-0.5 rounded-full ${
                          item.direction === "sent"
                            ? "bg-blue-100 text-blue-700"
                            : "bg-emerald-100 text-emerald-700"
                        }`}
                      >
                        {item.direction === "sent" ? "Sent" : "Received"}
                      </span>
                      <span className="text-[10px] text-slate-400 font-mono-code">
                        {new Date(item.timestamp_ms).toLocaleTimeString()}
                      </span>
                    </div>
                    <p className="text-xs text-slate-700 break-all line-clamp-2 flex items-center gap-1.5">
                      {item.kind === "image" && (
                        <ImageIcon className="w-3.5 h-3.5 text-slate-500 shrink-0" />
                      )}
                      <span>{item.preview}</span>
                    </p>
                  </div>
                  {item.kind === "text" && (
                    <button
                      onClick={() => navigator.clipboard?.writeText(item.preview)}
                      className="text-slate-400 hover:text-slate-700 p-1 cursor-pointer shrink-0"
                      title="Copy again"
                    >
                      <ClipboardCopy className="w-3.5 h-3.5" />
                    </button>
                  )}
                </div>
              ))}
            </div>
          )}
        </section>
      </div>
    </div>
  );
};
