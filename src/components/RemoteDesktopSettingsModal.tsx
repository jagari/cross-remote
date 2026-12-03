import React, { useState } from "react";
import {
  Cpu,
  HardDrive,
  Laptop,
  Layout,
  Monitor,
  MousePointer2,
  RotateCcw,
  Sliders,
  Volume2,
  X,
} from "lucide-react";
import type { ResolvedLang } from "../i18n";
import type {
  AudioOutputMode,
  CursorStyleMode,
  GuiDisplayMode,
  OsType,
  RemoteDesktopSettings,
  RemoteDesktopSettingsOverride,
  RendererMode,
  ScaleMode,
  VideoCodecMode,
  VideoDecoderMode,
} from "../types";
import {
  cleanRemoteOverrides,
  countRemoteOverrides,
  DEFAULT_REMOTE_DESKTOP_SETTINGS,
  estimateDefaultBitrateMbps,
  resolveRemoteSettings,
} from "../utils/remoteSettings";

type CategoryId = "basic" | "audio" | "input" | "host" | "ui" | "advanced";

interface RemoteDesktopSettingsModalProps {
  open: boolean;
  lang: ResolvedLang;
  /** `null` = editing global defaults; non-null = editing per-device overrides */
  targetDevice: { id: string; name: string; os: OsType } | null;
  globalSettings: RemoteDesktopSettings;
  deviceOverrides: RemoteDesktopSettingsOverride | null;
  onSaveGlobal: (next: RemoteDesktopSettings) => Promise<void>;
  onSaveDeviceOverrides: (
    deviceId: string,
    next: RemoteDesktopSettingsOverride | null
  ) => Promise<void>;
  onClose: () => void;
}

export const RemoteDesktopSettingsModal: React.FC<RemoteDesktopSettingsModalProps> = ({
  open,
  lang,
  targetDevice,
  globalSettings,
  deviceOverrides,
  onSaveGlobal,
  onSaveDeviceOverrides,
  onClose,
}) => {
  const [category, setCategory] = useState<CategoryId>("basic");
  const isKo = lang === "ko";
  const isDeviceMode = targetDevice !== null;

  if (!open) return null;

  const effective = isDeviceMode
    ? resolveRemoteSettings(globalSettings, deviceOverrides)
    : resolveRemoteSettings(globalSettings, null);

  const overrideCount = isDeviceMode ? countRemoteOverrides(deviceOverrides) : 0;
  const defaultBitrateMbps = estimateDefaultBitrateMbps(
    effective.max_width,
    effective.target_fps
  );

  const isOverridden = <K extends keyof RemoteDesktopSettings>(key: K): boolean =>
    isDeviceMode &&
    deviceOverrides !== null &&
    deviceOverrides !== undefined &&
    deviceOverrides[key] !== undefined &&
    deviceOverrides[key] !== null;

  const setField = async <K extends keyof RemoteDesktopSettings>(
    key: K,
    value: RemoteDesktopSettings[K]
  ) => {
    if (isDeviceMode && targetDevice) {
      const next: RemoteDesktopSettingsOverride = {
        ...(deviceOverrides ?? {}),
        [key]: value,
      };
      await onSaveDeviceOverrides(targetDevice.id, cleanRemoteOverrides(next));
    } else {
      await onSaveGlobal({
        ...effective,
        [key]: value,
      });
    }
  };

  const resetField = async <K extends keyof RemoteDesktopSettings>(key: K) => {
    if (!isDeviceMode || !targetDevice) return;
    const next: RemoteDesktopSettingsOverride = { ...(deviceOverrides ?? {}) };
    delete next[key];
    await onSaveDeviceOverrides(targetDevice.id, cleanRemoteOverrides(next));
  };

  const resetAll = async () => {
    if (isDeviceMode && targetDevice) {
      await onSaveDeviceOverrides(targetDevice.id, null);
    } else {
      await onSaveGlobal({ ...DEFAULT_REMOTE_DESKTOP_SETTINGS });
    }
  };

  const categories: {
    id: CategoryId;
    label: string;
    icon: React.ComponentType<{ className?: string }>;
    badge?: string;
  }[] = [
    { id: "basic", label: isKo ? "기본 설정" : "Basic", icon: Sliders },
    { id: "audio", label: isKo ? "오디오 설정" : "Audio", icon: Volume2 },
    { id: "input", label: isKo ? "입력 설정" : "Input", icon: MousePointer2 },
    {
      id: "host",
      label: isKo ? "호스트 설정" : "Host",
      icon: HardDrive,
      badge: isKo ? "임시" : "Temp",
    },
    { id: "ui", label: isKo ? "UI 설정" : "UI", icon: Layout },
    { id: "advanced", label: isKo ? "고급 설정" : "Advanced", icon: Cpu },
  ];

  const FieldHeader: React.FC<{
    fieldKey: keyof RemoteDesktopSettings;
    title: string;
    desc?: string;
  }> = ({ fieldKey, title, desc }) => {
    const custom = isOverridden(fieldKey);
    return (
      <div className="min-w-0 flex-1">
        <div className="flex items-center gap-2 flex-wrap">
          <span className="text-[13px] font-semibold text-[#12161F]">{title}</span>
          {isDeviceMode && custom && (
            <span className="inline-flex items-center gap-1 text-[10px] font-semibold px-1.5 py-0.5 rounded bg-[#EEF2FF] text-[#1E4BFF] border border-[#C7D2FE]">
              {isKo ? "개별" : "Custom"}
              <button
                type="button"
                onClick={() => resetField(fieldKey)}
                title={isKo ? "기본 설정으로 복원" : "Revert to default"}
                className="hover:text-[#12161F] cursor-pointer ml-0.5"
              >
                <RotateCcw className="w-2.5 h-2.5" />
              </button>
            </span>
          )}
        </div>
        {desc && <p className="text-[11.5px] text-[#647084] mt-0.5 leading-snug">{desc}</p>}
      </div>
    );
  };

  return (
    <div className="fixed inset-0 z-50 bg-[#12161F]/50 backdrop-blur-[2px] flex items-center justify-center p-4">
      <div className="bg-white rounded-xl border border-[#D5DBE4] shadow-2xl w-full max-w-3xl h-[620px] max-h-[88vh] flex flex-col overflow-hidden">
        {/* Modal Header */}
        <div className="px-5 py-4 border-b border-[#D5DBE4] bg-[#F8FAFC] flex items-center justify-between gap-3 shrink-0">
          <div className="flex items-center gap-3 min-w-0">
            <div
              className={`w-9 h-9 rounded-lg flex items-center justify-center shrink-0 ${
                isDeviceMode
                  ? "bg-[#12161F] text-white"
                  : "bg-[#EEF2FF] text-[#1E4BFF] border border-[#C7D2FE]"
              }`}
            >
              {isDeviceMode ? (
                targetDevice.os === "macos" ? (
                  <Laptop className="w-4.5 h-4.5" />
                ) : (
                  <Monitor className="w-4.5 h-4.5" />
                )
              ) : (
                <Sliders className="w-4.5 h-4.5" />
              )}
            </div>
            <div className="min-w-0">
              <div className="flex items-center gap-2">
                <h3 className="font-display text-[15px] font-bold text-[#12161F] truncate">
                  {isDeviceMode
                    ? isKo
                      ? `${targetDevice.name} — 개별 설정`
                      : `${targetDevice.name} — Device Settings`
                    : isKo
                    ? "원격 데스크톱 설정"
                    : "Remote Desktop Settings"}
                </h3>
                {isDeviceMode && overrideCount > 0 && (
                  <span className="shrink-0 whitespace-nowrap text-[10.5px] font-semibold px-2 py-0.5 rounded bg-[#EEF2FF] text-[#1E4BFF] border border-[#C7D2FE]">
                    {isKo ? `개별 ${overrideCount}개 우선 적용` : `${overrideCount} custom`}
                  </span>
                )}
              </div>
              <p className="text-[11.5px] text-[#647084] truncate mt-0.5">
                {isDeviceMode
                  ? isKo
                    ? "미변경 항목은 범용 설정 적용, 변경 항목은 이 기기에 우선 적용"
                    : "Unchanged fields inherit global defaults; edited fields override global settings"
                  : isKo
                  ? "모든 기기에 기본 적용 (기기별 개별 설정 존재 시 개별 설정 우선)"
                  : "Default settings applied to all devices unless overridden per device"}
              </p>
            </div>
          </div>

          <button
            type="button"
            onClick={onClose}
            className="p-1.5 rounded-lg text-[#647084] hover:text-[#12161F] hover:bg-[#E5E9F0] transition-colors cursor-pointer shrink-0"
          >
            <X className="w-4 h-4" />
          </button>
        </div>

        {/* 2-Pane Body */}
        <div className="flex-1 flex min-h-0 overflow-hidden">
          {/* Left Category Navigation */}
          <aside className="w-48 shrink-0 border-r border-[#E3E7EE] bg-[#F8FAFC] p-2.5 flex flex-col justify-between">
            <nav className="space-y-0.5">
              {categories.map((cat) => {
                const Icon = cat.icon;
                const active = category === cat.id;
                return (
                  <button
                    key={cat.id}
                    type="button"
                    onClick={() => setCategory(cat.id)}
                    className={`relative w-full flex items-center justify-between gap-2 px-3 py-2.5 rounded-lg text-[13px] transition-colors cursor-pointer ${
                      active
                        ? "bg-white text-[#12161F] font-semibold border border-[#D5DBE4]"
                        : "text-[#4B5566] font-medium hover:bg-[#EEF1F5] hover:text-[#12161F]"
                    }`}
                  >
                    {active && (
                      <span className="absolute left-0 top-2 bottom-2 w-[3px] rounded-r bg-[#1E4BFF]" />
                    )}
                    <span className="flex items-center gap-2 min-w-0">
                      <Icon
                        className={`w-4 h-4 shrink-0 ${
                          active ? "text-[#1E4BFF]" : "text-[#647084]"
                        }`}
                      />
                      <span className="truncate">{cat.label}</span>
                    </span>
                    {cat.badge && (
                      <span className="text-[10px] font-semibold px-1.5 py-0.5 rounded bg-[#FEF3C7] text-[#92400E] shrink-0">
                        {cat.badge}
                      </span>
                    )}
                  </button>
                );
              })}
            </nav>

            <button
              type="button"
              onClick={resetAll}
              disabled={isDeviceMode && overrideCount === 0}
              className="w-full px-3 py-2 rounded-lg border border-[#D5DBE4] bg-white hover:bg-[#F1F5F9] disabled:opacity-40 text-[11.5px] font-semibold text-[#4B5566] flex items-center justify-center gap-1.5 transition-colors cursor-pointer"
            >
              <RotateCcw className="w-3.5 h-3.5 shrink-0" />
              <span className="truncate">
                {isDeviceMode
                  ? isKo
                    ? "전체 범용 복귀"
                    : "Reset to Global"
                  : isKo
                  ? "기본값 복원"
                  : "Restore Defaults"}
              </span>
            </button>
          </aside>

          {/* Right Settings Content */}
          <div className="flex-1 scroll-stable p-6 space-y-5 bg-white">
            {/* 1. BASIC SETTINGS */}
            {category === "basic" && (
              <>
                {/* Resolution (left) + Frame Rate (right) dropdowns on one row */}
                <div className="grid grid-cols-2 gap-4">
                  <div className="space-y-2">
                    <FieldHeader
                      fieldKey="max_width"
                      title={isKo ? "해상도" : "Resolution"}
                      desc={isKo ? "원격 화면 최대 가로 해상도 지정" : "Maximum horizontal stream width"}
                    />
                    <select
                      value={effective.max_width}
                      onChange={(e) => setField("max_width", Number(e.target.value))}
                      className="w-full px-3 py-2 rounded-lg border border-[#D5DBE4] bg-[#F8FAFC] text-xs font-semibold text-[#12161F] focus:outline-none focus:border-[#1E4BFF] cursor-pointer"
                    >
                      <option value={1280}>720p (1280px)</option>
                      <option value={1600}>HD+ (1600px)</option>
                      <option value={1920}>1080p (1920px)</option>
                      <option value={2560}>QHD (2560px)</option>
                      <option value={0}>{isKo ? "원본 해상도" : "Native"}</option>
                    </select>
                  </div>

                  <div className="space-y-2">
                    <FieldHeader
                      fieldKey="target_fps"
                      title={isKo ? "프레임율 (FPS)" : "Frame Rate (FPS)"}
                      desc={isKo ? "초당 목표 전송 프레임 수 지정" : "Target frames streamed per second"}
                    />
                    <select
                      value={effective.target_fps}
                      onChange={(e) => setField("target_fps", Number(e.target.value))}
                      className="w-full px-3 py-2 rounded-lg border border-[#D5DBE4] bg-[#F8FAFC] text-xs font-semibold font-mono-code text-[#12161F] focus:outline-none focus:border-[#1E4BFF] cursor-pointer"
                    >
                      <option value={15}>15 FPS</option>
                      <option value={30}>30 FPS</option>
                      <option value={60}>60 FPS</option>
                    </select>
                  </div>
                </div>

                {/* Bitrate Slider with exact value readout for both Default & Custom */}
                <div className="space-y-2.5 pt-4 border-t border-[#E3E7EE]">
                  <div className="flex items-start justify-between gap-3">
                    <FieldHeader
                      fieldKey="bitrate_mbps"
                      title={isKo ? "비트레이트" : "Bitrate"}
                      desc={
                        isKo
                          ? "목표 대역폭 상한 조절 (기본값 선택 시 해상도·FPS 기준 자동 산출)"
                          : "Target bandwidth cap (Default adapts to resolution & FPS)"
                      }
                    />
                    <span className="shrink-0 whitespace-nowrap font-mono-code text-xs font-bold px-2.5 py-1 rounded-md bg-[#EEF1F5] text-[#12161F] border border-[#D5DBE4]">
                      {effective.bitrate_mbps === 0
                        ? isKo
                          ? `기본값 (${defaultBitrateMbps} Mbps)`
                          : `Default (${defaultBitrateMbps} Mbps)`
                        : `${effective.bitrate_mbps} Mbps`}
                    </span>
                  </div>
                  <div className="flex items-center gap-3">
                    <input
                      type="range"
                      min={0}
                      max={50}
                      step={2}
                      value={effective.bitrate_mbps}
                      onChange={(e) => setField("bitrate_mbps", Number(e.target.value))}
                      className="flex-1 accent-[#1E4BFF] cursor-pointer"
                    />
                    <button
                      type="button"
                      onClick={() => setField("bitrate_mbps", 0)}
                      className={`shrink-0 whitespace-nowrap px-2.5 py-1 rounded-md text-[11px] font-semibold border cursor-pointer ${
                        effective.bitrate_mbps === 0
                          ? "bg-[#12161F] text-white border-[#12161F]"
                          : "bg-white text-[#4B5566] border-[#D5DBE4] hover:bg-[#F5F7FA]"
                      }`}
                    >
                      {isKo ? "기본값" : "Default"}
                    </button>
                  </div>
                </div>

                {/* Other Graphics Settings */}
                <div className="space-y-3.5 pt-4 border-t border-[#E3E7EE]">
                  <div className="text-xs font-bold text-[#4B5566]">
                    {isKo ? "기타 그래픽 설정" : "Other Graphics Settings"}
                  </div>

                  <div className="flex items-center justify-between gap-4">
                    <FieldHeader
                      fieldKey="quality"
                      title={isKo ? "화질 프리셋" : "Image Quality Preset"}
                    />
                    <div className="inline-flex rounded-lg bg-[#EEF1F5] p-0.5 border border-[#D5DBE4] shrink-0">
                      {[
                        { val: 45, label: isKo ? "빠름" : "Fast" },
                        { val: 75, label: isKo ? "균형" : "Balanced" },
                        { val: 90, label: isKo ? "고화질" : "Ultra" },
                      ].map((q) => (
                        <button
                          key={q.val}
                          type="button"
                          onClick={() => setField("quality", q.val)}
                          className={`px-3 py-1.5 rounded-md text-[11.5px] font-semibold cursor-pointer ${
                            effective.quality === q.val
                              ? "bg-white text-[#12161F] border border-[#D5DBE4]"
                              : "text-[#647084] hover:text-[#12161F]"
                          }`}
                        >
                          {q.label}
                        </button>
                      ))}
                    </div>
                  </div>

                  <div className="flex items-center justify-between gap-4">
                    <FieldHeader
                      fieldKey="scale_mode"
                      title={isKo ? "화면 맞춤 방식" : "Viewport Scaling"}
                    />
                    <div className="inline-flex rounded-lg bg-[#EEF1F5] p-0.5 border border-[#D5DBE4] shrink-0">
                      {(
                        [
                          { val: "fit", label: isKo ? "창에 맞춤" : "Fit" },
                          { val: "actual", label: isKo ? "1:1 원본" : "1:1 Actual" },
                        ] as { val: ScaleMode; label: string }[]
                      ).map((opt) => (
                        <button
                          key={opt.val}
                          type="button"
                          onClick={() => setField("scale_mode", opt.val)}
                          className={`px-3 py-1.5 rounded-md text-[11.5px] font-semibold cursor-pointer ${
                            effective.scale_mode === opt.val
                              ? "bg-white text-[#12161F] border border-[#D5DBE4]"
                              : "text-[#647084] hover:text-[#12161F]"
                          }`}
                        >
                          {opt.label}
                        </button>
                      ))}
                    </div>
                  </div>

                  <div className="flex items-center justify-between gap-4">
                    <FieldHeader
                      fieldKey="adaptive_fps"
                      title={isKo ? "정적 화면 자동 절전 (Adaptive FPS)" : "Adaptive Static Screen Saver"}
                      desc={
                        isKo
                          ? "화면 변화 없을 때 프레임율 자동 하향으로 CPU·배터리 절약"
                          : "Lower frame rate on idle screens, snap back on motion"
                      }
                    />
                    <ToggleSwitch
                      checked={effective.adaptive_fps}
                      onChange={(v) => setField("adaptive_fps", v)}
                    />
                  </div>

                  <div className="flex items-center justify-between gap-4">
                    <FieldHeader
                      fieldKey="image_smoothing"
                      title={isKo ? "고품질 이미지 보간" : "High-Quality Image Smoothing"}
                      desc={
                        isKo
                          ? "화면 축소·확대 시 부드러운 보간 적용 (해제 시 선명한 픽셀 표시)"
                          : "Smooth scaled video (disable for sharper pixel-exact text)"
                      }
                    />
                    <ToggleSwitch
                      checked={effective.image_smoothing}
                      onChange={(v) => setField("image_smoothing", v)}
                    />
                  </div>
                </div>
              </>
            )}

            {/* 2. AUDIO SETTINGS */}
            {category === "audio" && (
              <>
                <div className="flex items-center justify-between gap-4">
                  <FieldHeader
                    fieldKey="mute_host_pc"
                    title={isKo ? "PC 음소거 설정" : "Mute Host PC Audio"}
                    desc={
                      isKo
                        ? "원격 접속 중 호스트 PC 본체 스피커 자동 음소거"
                        : "Mute speakers on the remote host PC during session"
                    }
                  />
                  <ToggleSwitch
                    checked={effective.mute_host_pc}
                    onChange={(v) => setField("mute_host_pc", v)}
                  />
                </div>

                <div className="flex items-center justify-between gap-4 pt-4 border-t border-[#E3E7EE]">
                  <FieldHeader
                    fieldKey="audio_output"
                    title={isKo ? "메인 스피커 설정" : "Main Speaker Output"}
                    desc={
                      isKo
                        ? "원격 세션 오디오 출력 대상 스피커 선택"
                        : "Select speaker output destination for remote audio"
                    }
                  />
                  <select
                    value={effective.audio_output}
                    onChange={(e) => setField("audio_output", e.target.value as AudioOutputMode)}
                    className="shrink-0 px-3 py-2 rounded-lg border border-[#D5DBE4] bg-[#F8FAFC] text-xs font-semibold text-[#12161F] focus:outline-none focus:border-[#1E4BFF] cursor-pointer"
                  >
                    <option value="client">
                      {isKo ? "이 기기 스피커로 재생" : "Play on This Device"}
                    </option>
                    <option value="host">
                      {isKo ? "호스트 PC 스피커 유지" : "Keep on Host PC"}
                    </option>
                    <option value="both">
                      {isKo ? "양쪽 기기 모두 재생" : "Play on Both Devices"}
                    </option>
                    <option value="muted">{isKo ? "음소거" : "Muted"}</option>
                  </select>
                </div>

                <div className="p-3.5 rounded-lg bg-[#F8FAFC] border border-[#E3E7EE] text-[11.5px] text-[#647084] leading-relaxed">
                  {isKo
                    ? "기기별 오디오 정책 저장 지원 (실시간 오디오 스트리밍 연동 시 자동 적용)"
                    : "Per-device audio preference saved for live audio transport"}
                </div>
              </>
            )}

            {/* 3. INPUT SETTINGS */}
            {category === "input" && (
              <>
                <div className="flex items-center justify-between gap-4">
                  <FieldHeader
                    fieldKey="invert_scroll"
                    title={
                      isKo
                        ? "마우스 / 트랙패드 스크롤 방향 반전"
                        : "Invert Mouse / Trackpad Scroll Direction"
                    }
                    desc={
                      isKo
                        ? "macOS ↔ Windows 간 상하·좌우 스크롤 방향 반전 적용"
                        : "Flip vertical and horizontal scroll directions"
                    }
                  />
                  <ToggleSwitch
                    checked={effective.invert_scroll}
                    onChange={(v) => setField("invert_scroll", v)}
                  />
                </div>

                <div className="space-y-2.5 pt-4 border-t border-[#E3E7EE]">
                  <div className="flex items-start justify-between gap-3">
                    <FieldHeader
                      fieldKey="mouse_sensitivity"
                      title={isKo ? "마우스 감도 설정" : "Mouse Sensitivity"}
                      desc={
                        isKo
                          ? "원격 뷰어 내 스크롤 및 포인터 감도 배율 조절"
                          : "Adjust pointer and scroll multiplier in remote viewer"
                      }
                    />
                    <span className="shrink-0 font-mono-code text-xs font-bold px-2.5 py-1 rounded-md bg-[#EEF1F5] text-[#12161F] border border-[#D5DBE4]">
                      {effective.mouse_sensitivity.toFixed(2)}×
                    </span>
                  </div>
                  <input
                    type="range"
                    min={0.25}
                    max={3.0}
                    step={0.05}
                    value={effective.mouse_sensitivity}
                    onChange={(e) => setField("mouse_sensitivity", Number(e.target.value))}
                    className="w-full accent-[#1E4BFF] cursor-pointer"
                  />
                </div>

                <div className="space-y-4 pt-4 border-t border-[#E3E7EE]">
                  <div className="text-xs font-bold text-[#4B5566]">
                    {isKo ? "기타 입력 설정" : "Other Input Settings"}
                  </div>

                  <div className="flex items-center justify-between gap-4">
                    <FieldHeader
                      fieldKey="capture_system_shortcuts"
                      title={
                        isKo ? "원격 뷰어 포커스 시 시스템 단축키 전달" : "Forward System Shortcuts"
                      }
                      desc={
                        isKo
                          ? "원격 화면 포커스 상태에서 조합 키 입력을 상대 PC로 우선 전달"
                          : "Send modifier shortcuts to remote PC while focused"
                      }
                    />
                    <ToggleSwitch
                      checked={effective.capture_system_shortcuts}
                      onChange={(v) => setField("capture_system_shortcuts", v)}
                    />
                  </div>

                  <div className="flex items-center justify-between gap-4">
                    <FieldHeader
                      fieldKey="cursor_style"
                      title={isKo ? "뷰어 커서 표시 방식" : "Local Cursor Style"}
                    />
                    <div className="inline-flex rounded-lg bg-[#EEF1F5] p-0.5 border border-[#D5DBE4] shrink-0">
                      {(
                        [
                          { val: "default", label: isKo ? "기본" : "Default" },
                          { val: "crosshair", label: isKo ? "십자선" : "Crosshair" },
                          { val: "hidden", label: isKo ? "숨김" : "Hidden" },
                        ] as { val: CursorStyleMode; label: string }[]
                      ).map((opt) => (
                        <button
                          key={opt.val}
                          type="button"
                          onClick={() => setField("cursor_style", opt.val)}
                          className={`px-3 py-1.5 rounded-md text-[11.5px] font-semibold cursor-pointer ${
                            effective.cursor_style === opt.val
                              ? "bg-white text-[#12161F] border border-[#D5DBE4]"
                              : "text-[#647084] hover:text-[#12161F]"
                          }`}
                        >
                          {opt.label}
                        </button>
                      ))}
                    </div>
                  </div>
                </div>
              </>
            )}

            {/* 4. HOST SETTINGS (TEMPORARY) */}
            {category === "host" && (
              <div className="h-full flex flex-col items-center justify-center text-center py-12 px-6">
                <div className="w-12 h-12 rounded-xl bg-[#FEF3C7] text-[#B45309] border border-[#FDE68A] flex items-center justify-center mb-3">
                  <HardDrive className="w-5 h-5" />
                </div>
                <h4 className="font-display text-base font-bold text-[#12161F]">
                  {isKo ? "상세 설정 보류" : "Detailed Host Settings Pending"}
                </h4>
                <p className="text-xs text-[#647084] mt-1.5 max-w-sm leading-relaxed">
                  {isKo
                    ? "호스트 측 세부 정책(연결 종료 시 잠금, 프라이버시 화면 가림 등) 추후 지원 예정"
                    : "Host-side policies (lock on disconnect, privacy curtain) planned for a future update"}
                </p>
              </div>
            )}

            {/* 5. UI SETTINGS */}
            {category === "ui" && (
              <>
                <div className="flex items-center justify-between gap-4">
                  <FieldHeader
                    fieldKey="display_mode"
                    title={isKo ? "GUI 디스플레이 모드" : "GUI Display Mode"}
                    desc={
                      isKo
                        ? "원격 데스크톱 실행 시 창 표시 방식 선택"
                        : "Select window presentation mode for Remote Desktop"
                    }
                  />
                  <select
                    value={effective.display_mode}
                    onChange={(e) => setField("display_mode", e.target.value as GuiDisplayMode)}
                    className="shrink-0 px-3 py-2 rounded-lg border border-[#D5DBE4] bg-[#F8FAFC] text-xs font-semibold text-[#12161F] focus:outline-none focus:border-[#1E4BFF] cursor-pointer"
                  >
                    <option value="fullscreen">{isKo ? "전체 화면" : "Fullscreen"}</option>
                    <option value="borderless">{isKo ? "전체 창" : "Full Window"}</option>
                    <option value="windowed">{isKo ? "창" : "Windowed"}</option>
                  </select>
                </div>

                <div className="space-y-3.5 pt-4 border-t border-[#E3E7EE]">
                  <div className="text-xs font-bold text-[#4B5566]">
                    {isKo ? "오버레이 표시" : "HUD Overlay Display"}
                  </div>

                  <div className="flex items-center justify-between gap-4">
                    <FieldHeader
                      fieldKey="show_overlay"
                      title={isKo ? "화면 상단 오버레이 사용" : "Enable On-Screen Overlay"}
                      desc={
                        isKo
                          ? "원격 화면 위 플로팅 상태 HUD 표시 제어"
                          : "Master toggle for floating HUD elements over video"
                      }
                    />
                    <ToggleSwitch
                      checked={effective.show_overlay}
                      onChange={(v) => setField("show_overlay", v)}
                    />
                  </div>

                  <div
                    className={`space-y-3.5 pl-3 border-l-2 border-[#E3E7EE] ${
                      !effective.show_overlay ? "opacity-45 pointer-events-none" : ""
                    }`}
                  >
                    <div className="flex items-center justify-between gap-4">
                      <FieldHeader
                        fieldKey="show_stats_overlay"
                        title={isKo ? "프레임 · 연결 품질 표시" : "Frame Rate & Connection Quality"}
                        desc={
                          isKo
                            ? "실시간 FPS, 대역폭(Mbps), 지연 시간(RTT), 해상도 표시"
                            : "Show live FPS, Mbps throughput, RTT latency, and resolution"
                        }
                      />
                      <ToggleSwitch
                        checked={effective.show_stats_overlay}
                        onChange={(v) => setField("show_stats_overlay", v)}
                      />
                    </div>

                    <div className="flex items-center justify-between gap-4">
                      <FieldHeader
                        fieldKey="show_warnings"
                        title={isKo ? "경고 표시" : "Network & Drop Warnings"}
                        desc={
                          isKo
                            ? "지연 급증(RTT > 80ms) 또는 프레임 저하 시 경고 배지 표시"
                            : "Show warning badge on latency spikes or frame drops"
                        }
                      />
                      <ToggleSwitch
                        checked={effective.show_warnings}
                        onChange={(v) => setField("show_warnings", v)}
                      />
                    </div>

                    <div className="flex items-center justify-between gap-4">
                      <FieldHeader
                        fieldKey="show_toolbar_hints"
                        title={isKo ? "기타 상태 표시" : "Other Indicators"}
                        desc={
                          isKo
                            ? "키보드 입력 포커스 상태 및 보조 배지 표시"
                            : "Show keyboard capture status and helper badges"
                        }
                      />
                      <ToggleSwitch
                        checked={effective.show_toolbar_hints}
                        onChange={(v) => setField("show_toolbar_hints", v)}
                      />
                    </div>
                  </div>
                </div>
              </>
            )}

            {/* 6. ADVANCED SETTINGS */}
            {category === "advanced" && (
              <>
                <div className="flex items-center justify-between gap-4">
                  <FieldHeader
                    fieldKey="video_decoder"
                    title={isKo ? "비디오 디코더" : "Video Decoder"}
                    desc={
                      isKo
                        ? "자동 선택 시 OS 하드웨어 가속 디코더(createImageBitmap) 우선 사용"
                        : "Auto prefers off-main-thread hardware-accelerated decoding"
                    }
                  />
                  <select
                    value={effective.video_decoder}
                    onChange={(e) => setField("video_decoder", e.target.value as VideoDecoderMode)}
                    className="shrink-0 px-3 py-2 rounded-lg border border-[#D5DBE4] bg-[#F8FAFC] text-xs font-semibold text-[#12161F] focus:outline-none focus:border-[#1E4BFF] cursor-pointer"
                  >
                    <option value="auto">{isKo ? "자동 (권장)" : "Auto (Recommended)"}</option>
                    <option value="hardware">{isKo ? "하드웨어 가속" : "Hardware Accelerated"}</option>
                    <option value="software">{isKo ? "소프트웨어 호환" : "Software Compatible"}</option>
                  </select>
                </div>

                <div className="flex items-center justify-between gap-4 pt-3.5 border-t border-[#E3E7EE]">
                  <FieldHeader
                    fieldKey="video_codec"
                    title={isKo ? "비디오 코덱" : "Video Codec"}
                    desc={
                      isKo
                        ? "SIMD 초저지연 MJPEG 기본 사용 (H.264/HEVC 선택 시 자동 폴백)"
                        : "SIMD MJPEG active by default (H.264/HEVC auto-fallback)"
                    }
                  />
                  <select
                    value={effective.video_codec}
                    onChange={(e) => setField("video_codec", e.target.value as VideoCodecMode)}
                    className="shrink-0 px-3 py-2 rounded-lg border border-[#D5DBE4] bg-[#F8FAFC] text-xs font-semibold text-[#12161F] focus:outline-none focus:border-[#1E4BFF] cursor-pointer"
                  >
                    <option value="auto">{isKo ? "자동 (SIMD 최적화)" : "Auto (SIMD)"}</option>
                    <option value="mjpeg_simd">MJPEG (SIMD NEON/AVX2)</option>
                    <option value="h264">H.264 ({isKo ? "준비 중" : "Planned"})</option>
                    <option value="hevc">HEVC / H.265 ({isKo ? "준비 중" : "Planned"})</option>
                  </select>
                </div>

                <div className="flex items-center justify-between gap-4 pt-3.5 border-t border-[#E3E7EE]">
                  <FieldHeader
                    fieldKey="renderer"
                    title={isKo ? "렌더러" : "Renderer"}
                    desc={
                      isKo
                        ? "프레임 화면 출력 그래픽 백엔드 선택"
                        : "Graphics rendering backend for compositing frames"
                    }
                  />
                  <select
                    value={effective.renderer}
                    onChange={(e) => setField("renderer", e.target.value as RendererMode)}
                    className="shrink-0 px-3 py-2 rounded-lg border border-[#D5DBE4] bg-[#F8FAFC] text-xs font-semibold text-[#12161F] focus:outline-none focus:border-[#1E4BFF] cursor-pointer"
                  >
                    <option value="canvas2d">Canvas 2D ({isKo ? "기본 · 안정적" : "Default"})</option>
                    <option value="webgl">WebGL ({isKo ? "GPU 가속" : "GPU Accelerated"})</option>
                  </select>
                </div>

                <div className="flex items-center justify-between gap-4 pt-3.5 border-t border-[#E3E7EE]">
                  <FieldHeader
                    fieldKey="show_perf_metrics"
                    title={isKo ? "스트리밍 성능 지표 표시" : "Show Streaming Performance Metrics"}
                    desc={
                      isKo
                        ? "뷰어 우측 상단에 디코드 시간(ms), 비트레이트, FPS, 파이프라인 상세 표시"
                        : "Show expanded telemetry panel with decode latency, bitrate, and FPS"
                    }
                  />
                  <ToggleSwitch
                    checked={effective.show_perf_metrics}
                    onChange={(v) => setField("show_perf_metrics", v)}
                  />
                </div>
              </>
            )}
          </div>
        </div>

        {/* Footer */}
        <div className="px-5 py-3 border-t border-[#D5DBE4] bg-[#F8FAFC] flex items-center justify-between gap-3 shrink-0">
          <span className="text-[11.5px] text-[#647084]">
            {isKo ? "변경사항 즉시 자동 저장" : "Changes saved automatically"}
          </span>
          <button
            type="button"
            onClick={onClose}
            className="px-4 py-2 rounded-lg bg-[#12161F] hover:bg-[#232B3A] text-white text-xs font-semibold transition-colors cursor-pointer"
          >
            {isKo ? "완료" : "Done"}
          </button>
        </div>
      </div>
    </div>
  );
};

const ToggleSwitch: React.FC<{ checked: boolean; onChange: (val: boolean) => void }> = ({
  checked,
  onChange,
}) => (
  <button
    type="button"
    role="switch"
    aria-checked={checked}
    onClick={() => onChange(!checked)}
    className={`relative shrink-0 w-10 h-5.5 rounded-full transition-colors cursor-pointer ${
      checked ? "bg-[#1E4BFF]" : "bg-[#CBD5E1]"
    }`}
  >
    <span
      className={`block w-4 h-4 rounded-full bg-white shadow-sm transform transition-transform ${
        checked ? "translate-x-[21px]" : "translate-x-[3px]"
      }`}
    />
  </button>
);
