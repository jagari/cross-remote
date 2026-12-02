import React, { useState } from "react";
import {
  ArrowLeft,
  ArrowRight,
  Cable,
  CheckCircle2,
  ExternalLink,
  Globe,
  LayoutGrid,
  Monitor,
  ShieldAlert,
  Sparkles,
} from "lucide-react";
import type { ResolvedLang, Translations } from "../i18n";
import type { LanguagePref, PermissionStatus } from "../types";

interface OnboardingModalProps {
  open: boolean;
  permissions: PermissionStatus;
  t: Translations;
  lang: ResolvedLang;
  onChangeLanguage: (next: LanguagePref) => void;
  onOpenPermissionSettings: (kind: "accessibility" | "screen_recording") => Promise<void>;
  onRefreshPermissions: () => Promise<void>;
  onComplete: () => Promise<void>;
}

export const OnboardingModal: React.FC<OnboardingModalProps> = ({
  open,
  permissions,
  t,
  lang,
  onChangeLanguage,
  onOpenPermissionSettings,
  onRefreshPermissions,
  onComplete,
}) => {
  const [step, setStep] = useState(0);

  if (!open) return null;

  const totalSteps = 4;
  const finish = async () => {
    setStep(0);
    await onComplete();
  };

  const icons = [Sparkles, Cable, LayoutGrid, Monitor];
  const StepIcon = icons[step];

  const titles = [
    t.onboarding.step1Title,
    t.onboarding.step2Title,
    t.onboarding.step3Title,
    t.onboarding.step4Title,
  ];
  const subtitles = [
    t.onboarding.step1Subtitle,
    t.onboarding.step2Subtitle,
    t.onboarding.step3Subtitle,
    t.onboarding.step4Subtitle,
  ];
  const bulletsList = [
    t.onboarding.step1Bullets,
    t.onboarding.step2Bullets,
    t.onboarding.step3Bullets,
    null,
  ];

  const currentBullets = bulletsList[step];

  return (
    <div className="fixed inset-0 z-50 bg-[#12161F]/55 backdrop-blur-[2px] flex items-center justify-center p-4">
      <div className="bg-white rounded-xl shadow-2xl border border-[#D5DBE4] max-w-lg w-full overflow-hidden">
        {/* Top matte dark glass console header */}
        <div className="bg-[#0F141D] px-7 pt-6 pb-7 text-white relative border-b border-[#232B3A]">
          <div className="flex items-center justify-between mb-5">
            <div className="flex items-center gap-1.5">
              {Array.from({ length: totalSteps }).map((_, i) => (
                <button
                  key={i}
                  onClick={() => setStep(i)}
                  className={`h-1.5 rounded-full transition-all cursor-pointer ${
                    i === step ? "w-7 bg-[#4F74FF]" : "w-2 bg-white/25 hover:bg-white/45"
                  }`}
                  aria-label={`Step ${i + 1}`}
                />
              ))}
            </div>

            <div className="flex items-center gap-2">
              <button
                onClick={() => onChangeLanguage(lang === "ko" ? "en" : "ko")}
                className="px-2.5 py-1 rounded-md bg-white/10 hover:bg-white/20 text-[11px] font-semibold flex items-center gap-1 transition-colors cursor-pointer"
              >
                <Globe className="w-3 h-3" />
                {lang === "ko" ? "EN" : "한국어"}
              </button>
              <button
                onClick={finish}
                className="px-2.5 py-1 rounded-md bg-white/10 hover:bg-white/20 text-[11px] font-medium text-slate-300 transition-colors cursor-pointer"
              >
                {t.onboarding.skip}
              </button>
            </div>
          </div>

          <div className="w-11 h-11 rounded-lg bg-[#1E4BFF]/20 border border-[#4F74FF]/40 flex items-center justify-center mb-4">
            <StepIcon className="w-5 h-5 text-[#6D8CFF]" />
          </div>

          <h2 className="font-display text-xl font-bold tracking-tight leading-snug">
            {titles[step]}
          </h2>
          <p className="text-xs text-slate-400 mt-1.5 leading-relaxed">{subtitles[step]}</p>
        </div>

        {/* Body */}
        <div className="p-7 space-y-5">
          {currentBullets ? (
            <ul className="space-y-3">
              {currentBullets.map((line, idx) => (
                <li
                  key={idx}
                  className="flex items-start gap-3 p-3 rounded-xl bg-slate-50 border border-slate-200/70 text-xs text-slate-700 leading-relaxed"
                >
                  <CheckCircle2 className="w-4 h-4 text-blue-600 shrink-0 mt-0.5" />
                  <span>{line}</span>
                </li>
              ))}
            </ul>
          ) : (
            <div className="space-y-3">
              {permissions.platform === "macos" ? (
                <>
                  <div className="space-y-2.5">
                    <PermCard
                      label={t.settings.accessibilityTitle}
                      granted={permissions.accessibility_granted}
                      grantedLabel={t.settings.granted}
                      actionLabel={t.settings.openSettings}
                      onOpen={() => onOpenPermissionSettings("accessibility")}
                    />
                    <PermCard
                      label={t.settings.screenRecordingTitle}
                      granted={permissions.screen_recording_granted}
                      grantedLabel={t.settings.granted}
                      actionLabel={t.settings.openSettings}
                      onOpen={() => onOpenPermissionSettings("screen_recording")}
                    />
                  </div>
                  <div className="flex justify-end">
                    <button
                      onClick={onRefreshPermissions}
                      className="text-[11px] font-semibold text-blue-600 hover:text-blue-700 cursor-pointer"
                    >
                      {t.settings.recheck}
                    </button>
                  </div>
                </>
              ) : (
                <div className="p-4 rounded-xl bg-emerald-50 border border-emerald-200/80 flex items-center gap-3 text-xs text-emerald-800">
                  <CheckCircle2 className="w-5 h-5 text-emerald-600 shrink-0" />
                  <span>{t.onboarding.step4ReadyHint}</span>
                </div>
              )}
            </div>
          )}

          {/* Footer Navigation */}
          <div className="flex items-center justify-between pt-2">
            <button
              disabled={step === 0}
              onClick={() => setStep((s) => Math.max(0, s - 1))}
              className="px-4 py-2 rounded-xl border border-slate-200 text-xs font-semibold text-slate-700 hover:bg-slate-50 disabled:opacity-0 disabled:pointer-events-none flex items-center gap-1.5 transition cursor-pointer"
            >
              <ArrowLeft className="w-3.5 h-3.5" />
              {t.onboarding.prev}
            </button>

            {step < totalSteps - 1 ? (
              <button
                onClick={() => setStep((s) => s + 1)}
                className="px-5 py-2.5 rounded-xl bg-blue-600 hover:bg-blue-700 text-white text-xs font-semibold flex items-center gap-1.5 transition cursor-pointer shadow-sm"
              >
                {t.onboarding.next}
                <ArrowRight className="w-3.5 h-3.5" />
              </button>
            ) : (
              <button
                onClick={finish}
                className="px-6 py-2.5 rounded-xl bg-blue-600 hover:bg-blue-700 text-white text-xs font-semibold transition cursor-pointer shadow-sm"
              >
                {t.onboarding.getStarted}
              </button>
            )}
          </div>
        </div>
      </div>
    </div>
  );
};

const PermCard: React.FC<{
  label: string;
  granted: boolean;
  grantedLabel: string;
  actionLabel: string;
  onOpen: () => void;
}> = ({ label, granted, grantedLabel, actionLabel, onOpen }) => (
  <div
    className={`p-3 rounded-xl border flex items-center justify-between gap-2 ${
      granted
        ? "bg-emerald-50/70 border-emerald-200"
        : "bg-amber-50/80 border-amber-200"
    }`}
  >
    <div className="flex items-center gap-2 min-w-0">
      {granted ? (
        <CheckCircle2 className="w-4 h-4 text-emerald-600 shrink-0" />
      ) : (
        <ShieldAlert className="w-4 h-4 text-amber-600 shrink-0" />
      )}
      <span className="text-xs font-medium text-slate-800 truncate">{label}</span>
    </div>
    {granted ? (
      <span className="text-[11px] font-semibold text-emerald-700 shrink-0">{grantedLabel}</span>
    ) : (
      <button
        onClick={onOpen}
        className="px-2.5 py-1 rounded-lg bg-white border border-amber-300 text-amber-800 hover:bg-amber-100 text-[11px] font-semibold flex items-center gap-1 cursor-pointer shrink-0"
      >
        {actionLabel}
        <ExternalLink className="w-3 h-3" />
      </button>
    )}
  </div>
);
