import React from "react";
import { ShieldCheck, X } from "lucide-react";
import type { Translations } from "../i18n";
import type { OutboundPinEvent, PairingPrompt } from "../types";

interface PairingModalProps {
  inbound: PairingPrompt | null;
  outbound: OutboundPinEvent | null;
  t: Translations;
  onRespond: (requestId: string, accepted: boolean) => Promise<void>;
  onDismissOutbound: () => void;
}

export const PairingModal: React.FC<PairingModalProps> = ({
  inbound,
  outbound,
  t,
  onRespond,
  onDismissOutbound,
}) => {
  if (!inbound && !outbound) return null;

  return (
    <div className="fixed inset-0 z-50 bg-[#12161F]/45 backdrop-blur-[2px] flex items-center justify-center p-4">
      <div className="bg-white rounded-xl shadow-2xl border border-[#D5DBE4] max-w-sm w-full p-6 space-y-5">
        {inbound ? (
          <>
            <div className="flex items-start justify-between">
              <div className="flex items-center gap-3">
                <div className="w-10 h-10 rounded-lg bg-[#EEF2FF] text-[#1E4BFF] border border-[#C7D2FE] flex items-center justify-center">
                  <ShieldCheck className="w-5 h-5" />
                </div>
                <div>
                  <h3 className="font-display text-base font-bold text-[#12161F]">
                    {t.pairing.pairNewTitle}
                  </h3>
                  <p className="text-xs text-[#4B5566]">
                    {inbound.peer_name} ({inbound.peer_os})
                  </p>
                </div>
              </div>
            </div>

            <div className="rounded-lg bg-[#0F141D] border border-[#232B3A] p-4 text-center">
              <div className="text-[11px] font-medium text-slate-400">
                {t.pairing.verifyCodeLabel}
              </div>
              <div className="font-mono-code text-3xl font-bold tracking-[0.22em] text-white mt-1.5">
                {inbound.sas_pin}
              </div>
              <div className="text-[11px] text-slate-400 mt-2">
                {t.pairing.confirmCodeHint(inbound.peer_name)}
              </div>
            </div>

            <div className="flex gap-2.5">
              <button
                onClick={() => onRespond(inbound.request_id, false)}
                className="flex-1 py-2.5 rounded-lg border border-[#D5DBE4] text-[#4B5566] hover:bg-[#F5F7FA] text-xs font-semibold transition-colors cursor-pointer"
              >
                {t.pairing.decline}
              </button>
              <button
                onClick={() => onRespond(inbound.request_id, true)}
                className="flex-1 py-2.5 rounded-lg bg-[#1E4BFF] hover:bg-[#143CE0] text-white text-xs font-semibold transition-colors cursor-pointer"
              >
                {t.pairing.trustAndPair}
              </button>
            </div>
          </>
        ) : (
          outbound && (
            <>
              <div className="flex items-start justify-between">
                <div className="flex items-center gap-3">
                  <div className="w-10 h-10 rounded-lg bg-[#EEF2FF] text-[#1E4BFF] border border-[#C7D2FE] flex items-center justify-center">
                    <ShieldCheck className="w-5 h-5" />
                  </div>
                  <div>
                    <h3 className="font-display text-base font-bold text-[#12161F]">
                      {t.pairing.waitingApproval}
                    </h3>
                    <p className="text-xs text-[#4B5566]">
                      {t.pairing.acceptOnPeer(outbound.peer_name)}
                    </p>
                  </div>
                </div>
                <button
                  onClick={onDismissOutbound}
                  className="text-[#647084] hover:text-[#12161F] cursor-pointer"
                >
                  <X className="w-4 h-4" />
                </button>
              </div>

              <div className="rounded-lg bg-[#0F141D] border border-[#232B3A] p-4 text-center">
                <div className="text-[11px] font-medium text-slate-400">
                  {t.pairing.securityPin}
                </div>
                <div className="font-mono-code text-3xl font-bold tracking-[0.22em] text-white mt-1.5">
                  {outbound.sas_pin}
                </div>
                <div className="text-[11px] text-slate-400 mt-2">
                  {t.pairing.trustedAutoHint}
                </div>
              </div>
            </>
          )
        )}
      </div>
    </div>
  );
};
