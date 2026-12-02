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
import type { Translations } from "../i18n";
import type { ClipboardHistoryItem, SessionSnapshot, TransferItem } from "../types";

interface TransferPanelProps {
  session: SessionSnapshot;
  downloadDir: string;
  clipboardHistory: ClipboardHistoryItem[];
  transfers: TransferItem[];
  t: Translations;
  onSendFile: (path: string) => Promise<void>;
}

export const TransferPanel: React.FC<TransferPanelProps> = ({
  session,
  downloadDir,
  clipboardHistory,
  transfers,
  t,
  onSendFile,
}) => {
  const handlePickFile = async () => {
    if (!isTauriRuntime()) return;
    const selected = await open({
      multiple: true,
      directory: false,
      title: t.transfers.sendFiles,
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
        <h2 className="font-display text-[22px] font-bold tracking-tight text-[#12161F]">
          {t.transfers.title}
        </h2>
        <p className="text-[13px] text-[#4B5566] mt-0.5">{t.transfers.subtitle}</p>
      </div>

      <div className="grid grid-cols-1 lg:grid-cols-2 gap-4">
        {/* File Transfer Card */}
        <section className="console-plate p-5 flex flex-col gap-4">
          <div className="flex items-start justify-between gap-3">
            <div className="min-w-0 flex-1">
              <h3 className="text-sm font-bold text-[#12161F]">
                {t.transfers.directFileTitle}
              </h3>
              <p className="text-xs text-[#647084] mt-0.5 truncate" title={downloadDir}>
                {t.transfers.savedTo} <span className="font-mono-code">{downloadDir}</span>
              </p>
            </div>
            <button
              disabled={!session.connected}
              onClick={handlePickFile}
              className="shrink-0 whitespace-nowrap px-3.5 py-2 rounded-lg bg-[#1E4BFF] hover:bg-[#143CE0] disabled:opacity-40 text-white text-xs font-semibold flex items-center gap-1.5 transition-colors cursor-pointer"
            >
              <FileUp className="w-3.5 h-3.5 shrink-0" />
              <span>{t.transfers.sendFiles}</span>
            </button>
          </div>

          {transfers.length === 0 ? (
            <div className="rounded-lg border border-dashed border-[#D5DBE4] bg-[#F8FAFC] py-10 px-4 text-center">
              <FileUp className="w-6 h-6 text-[#7A8599] mx-auto mb-2" />
              <p className="text-xs font-medium text-[#4B5566]">
                {session.connected && session.peer
                  ? t.transfers.readyToSend(session.peer.name)
                  : t.transfers.connectToSend}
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
                    className="p-3 rounded-lg bg-[#F8FAFC] border border-[#E3E7EE] space-y-2"
                  >
                    <div className="flex items-center justify-between gap-2">
                      <div className="flex items-center gap-2 min-w-0">
                        {tr.direction === "upload" ? (
                          <ArrowUpRight className="w-4 h-4 text-[#1E4BFF] shrink-0" />
                        ) : (
                          <ArrowDownLeft className="w-4 h-4 text-[#0D9F6E] shrink-0" />
                        )}
                        <span className="text-xs font-semibold text-[#12161F] truncate">
                          {tr.file_name}
                        </span>
                      </div>
                      <div className="flex items-center gap-1.5 shrink-0">
                        <span className="font-mono-code text-[11px] text-[#647084]">
                          {formatBytes(tr.transferred_bytes)} / {formatBytes(tr.total_bytes)}
                        </span>
                        {tr.status === "completed" && (
                          <CheckCircle2 className="w-4 h-4 text-[#0D9F6E]" />
                        )}
                        {tr.status === "failed" && (
                          <XCircle className="w-4 h-4 text-[#DC2626]" />
                        )}
                      </div>
                    </div>

                    <div className="h-1.5 rounded-full bg-[#E3E7EE] overflow-hidden">
                      <div
                        className={`h-full transition-all ${
                          tr.status === "failed"
                            ? "bg-[#DC2626]"
                            : tr.status === "completed"
                            ? "bg-[#0D9F6E]"
                            : "bg-[#1E4BFF]"
                        }`}
                        style={{ width: `${pct}%` }}
                      />
                    </div>
                    {tr.error && <p className="text-[11px] text-[#DC2626]">{tr.error}</p>}
                  </div>
                );
              })}
            </div>
          )}
        </section>

        {/* Shared Clipboard History */}
        <section className="console-plate p-5 flex flex-col gap-4">
          <div className="flex items-start justify-between gap-3">
            <div className="min-w-0 flex-1">
              <h3 className="text-sm font-bold text-[#12161F]">
                {t.transfers.clipboardTitle}
              </h3>
              <p className="text-xs text-[#647084] mt-0.5 leading-relaxed">
                {t.transfers.clipboardDesc}
              </p>
            </div>
            <span className="shrink-0 whitespace-nowrap text-[11px] font-semibold px-2.5 py-1 rounded-md bg-[#ECFDF5] text-[#047857] border border-[#A7F3D0]">
              {t.transfers.autoSyncOn}
            </span>
          </div>

          {clipboardHistory.length === 0 ? (
            <div className="rounded-lg border border-dashed border-[#D5DBE4] bg-[#F8FAFC] py-10 px-4 text-center">
              <ClipboardCopy className="w-6 h-6 text-[#7A8599] mx-auto mb-2" />
              <p className="text-xs font-medium text-[#4B5566]">
                {t.transfers.clipboardEmpty}
              </p>
            </div>
          ) : (
            <div className="space-y-2 max-h-96 overflow-y-auto pr-1">
              {clipboardHistory.map((item) => (
                <div
                  key={item.id}
                  className="p-3 rounded-lg bg-[#F8FAFC] border border-[#E3E7EE] flex items-start justify-between gap-3"
                >
                  <div className="min-w-0 flex-1">
                    <div className="flex items-center gap-2 mb-1">
                      <span
                        className={`text-[10px] font-semibold px-2 py-0.5 rounded ${
                          item.direction === "sent"
                            ? "bg-[#EEF2FF] text-[#1E4BFF]"
                            : "bg-[#ECFDF5] text-[#047857]"
                        }`}
                      >
                        {item.direction === "sent" ? t.transfers.sent : t.transfers.received}
                      </span>
                      <span className="text-[10px] text-[#647084] font-mono-code">
                        {new Date(item.timestamp_ms).toLocaleTimeString()}
                      </span>
                    </div>
                    <p className="text-xs text-[#12161F] break-all line-clamp-2 flex items-center gap-1.5">
                      {item.kind === "image" && (
                        <ImageIcon className="w-3.5 h-3.5 text-[#647084] shrink-0" />
                      )}
                      <span>{item.preview}</span>
                    </p>
                  </div>
                  {item.kind === "text" && (
                    <button
                      onClick={() => navigator.clipboard?.writeText(item.preview)}
                      className="text-[#647084] hover:text-[#12161F] p-1 cursor-pointer shrink-0"
                      title={t.transfers.copyAgain}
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
