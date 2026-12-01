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
    <div className="fixed inset-0 z-50 bg-slate-900/40 backdrop-blur-sm flex items-center justify-center p-4">
      <div className="bg-white rounded-2xl shadow-2xl border border-slate-200 max-w-sm w-full p-6 space-y-5">
        {inbound ? (
          <>
            <div className="flex items-start justify-between">
              <div className="flex items-center gap-3">
                <div className="w-10 h-10 rounded-xl bg-blue-50 text-blue-600 flex items-center justify-center">
                  <ShieldCheck className="w-5 h-5" />
                </div>
                <div>
                  <h3 className="text-base font-semibold text-slate-900">
                    {t.pairing.pairNewTitle}
                  </h3>
                  <p className="text-xs text-slate-500">
                    {inbound.peer_name} ({inbound.peer_os})
                  </p>
                </div>
              </div>
            </div>

            <div className="rounded-xl bg-slate-50 border border-slate-200 p-4 text-center">
              <div className="text-[11px] font-medium uppercase tracking-wider text-slate-500">
                {t.pairing.verifyCodeLabel}
              </div>
              <div className="font-mono-code text-3xl font-bold tracking-[0.2em] text-slate-900 mt-1.5">
                {inbound.sas_pin}
              </div>
              <div className="text-[11px] text-slate-500 mt-2">
                {t.pairing.confirmCodeHint(inbound.peer_name)}
              </div>
            </div>

            <div className="flex gap-2.5">
              <button
                onClick={() => onRespond(inbound.request_id, false)}
                className="flex-1 py-2.5 rounded-xl border border-slate-200 text-slate-700 hover:bg-slate-50 text-xs font-semibold transition cursor-pointer"
              >
                {t.pairing.decline}
              </button>
              <button
                onClick={() => onRespond(inbound.request_id, true)}
                className="flex-1 py-2.5 rounded-xl bg-blue-600 hover:bg-blue-700 text-white text-xs font-semibold transition cursor-pointer shadow-sm"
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
                  <div className="w-10 h-10 rounded-xl bg-blue-50 text-blue-600 flex items-center justify-center">
                    <ShieldCheck className="w-5 h-5" />
                  </div>
                  <div>
                    <h3 className="text-base font-semibold text-slate-900">
                      {t.pairing.waitingApproval}
                    </h3>
                    <p className="text-xs text-slate-500">
                      {t.pairing.acceptOnPeer(outbound.peer_name)}
                    </p>
                  </div>
                </div>
                <button
                  onClick={onDismissOutbound}
                  className="text-slate-400 hover:text-slate-700 cursor-pointer"
                >
                  <X className="w-4 h-4" />
                </button>
              </div>

              <div className="rounded-xl bg-slate-50 border border-slate-200 p-4 text-center">
                <div className="text-[11px] font-medium uppercase tracking-wider text-slate-500">
                  {t.pairing.securityPin}
                </div>
                <div className="font-mono-code text-3xl font-bold tracking-[0.2em] text-slate-900 mt-1.5">
                  {outbound.sas_pin}
                </div>
                <div className="text-[11px] text-slate-500 mt-2">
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
