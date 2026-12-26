import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type {
  AppConfig,
  DiagnosticsReport,
  EdgeDirection,
  LocalStatus,
  MouseButton,
  PermissionStatus,
  RemoteVideoConfig,
  SavedDevice,
  SessionSnapshot,
  TransferItem,
  UpdateInfo,
} from "./types";

export function isTauriRuntime(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

export const api = {
  getStatus: () => invoke<LocalStatus>("get_status"),
  connectPeer: (deviceId: string) =>
    invoke<SessionSnapshot>("connect_peer", { deviceId }),
  connectManualIp: (address: string) =>
    invoke<SessionSnapshot>("connect_manual_ip", { address }),
  connectP2p: (endpointId: string) =>
    invoke<SessionSnapshot>("connect_p2p", { endpointId }),
  connectRelay: (relayAddr: string, roomCode: string) =>
    invoke<SessionSnapshot>("connect_relay", { relayAddr, roomCode }),
  startRelayHost: () => invoke<void>("start_relay_host"),
  stopRelayHost: () => invoke<void>("stop_relay_host"),
  disconnectPeer: () => invoke<void>("disconnect_peer"),
  respondPairing: (requestId: string, accepted: boolean) =>
    invoke<void>("respond_pairing", { requestId, accepted }),
  forceSwitchToPeer: (edge: EdgeDirection, targetDisplayId?: number | null) =>
    invoke<void>("force_switch_to_peer", { edge, targetDisplayId: targetDisplayId ?? null }),
  reclaimCursor: () => invoke<void>("reclaim_cursor"),
  updateConfig: (config: AppConfig) =>
    invoke<AppConfig>("update_config", { config }),
  untrustPeer: (deviceId: string) =>
    invoke<AppConfig>("untrust_peer", { deviceId }),
  startRemoteDesktop: (config: RemoteVideoConfig) =>
    invoke<void>("start_remote_desktop", { config }),
  updateRemoteVideo: (config: RemoteVideoConfig) =>
    invoke<void>("update_remote_video", { config }),
  stopRemoteDesktop: () => invoke<void>("stop_remote_desktop"),
  sendRemoteMouseAbs: (xNorm: number, yNorm: number, displayIndex: number) =>
    invoke<void>("send_remote_mouse_abs", { xNorm, yNorm, displayIndex }),
  sendRemoteMouseButton: (button: MouseButton, pressed: boolean) =>
    invoke<void>("send_remote_mouse_button", { button, pressed }),
  sendRemoteScroll: (dx: number, dy: number) =>
    invoke<void>("send_remote_scroll", { dx, dy }),
  sendRemoteKey: (domCode: string, pressed: boolean) =>
    invoke<void>("send_remote_key", { domCode, pressed }),
  sendSpecialCombo: (combo: string) =>
    invoke<void>("send_special_combo", { combo }),
  sendFile: (filePath: string) =>
    invoke<TransferItem>("send_file", { filePath }),
  getPermissions: () => invoke<PermissionStatus>("get_permissions"),
  openPermissionPanel: (kind: "accessibility" | "screen_recording") =>
    invoke<void>("open_permission_panel", { kind }),
  saveDevice: (device: SavedDevice) =>
    invoke<AppConfig>("save_device", { device }),
  removeSavedDevice: (id: string) =>
    invoke<AppConfig>("remove_saved_device", { id }),
  connectSavedDevice: (id: string) =>
    invoke<SessionSnapshot>("connect_saved_device", { id }),
  getAppVersion: () => invoke<string>("get_app_version"),
  checkForUpdates: () => invoke<UpdateInfo>("check_for_updates"),
  downloadAndInstallUpdate: (info: UpdateInfo) =>
    invoke<void>("download_and_install_update", { info }),
  getDiagnostics: () => invoke<DiagnosticsReport>("get_diagnostics"),
  hideMainWindow: () => invoke<void>("hide_main_window"),
  getLatestRemoteFrame: () => invoke<ArrayBuffer>("get_latest_remote_frame"),
  listenEvent: <T>(name: string, cb: (payload: T) => void): Promise<UnlistenFn> =>
    listen<T>(name, (ev) => cb(ev.payload)),
};

export function transportBadgeStyle(transport: string): {
  label: string;
  className: string;
  isWired: boolean;
} {
  switch (transport) {
    case "usb_direct":
      return {
        label: "USB / Thunderbolt Direct",
        className: "bg-[#ECFDF5] text-[#047857] border-[#A7F3D0]",
        isWired: true,
      };
    case "ethernet":
      return {
        label: "Wired Ethernet",
        className: "bg-[#ECFDF5] text-[#047857] border-[#A7F3D0]",
        isWired: true,
      };
    case "wifi":
      return {
        label: "Wi-Fi",
        className: "bg-[#EEF2FF] text-[#1E4BFF] border-[#C7D2FE]",
        isWired: false,
      };
    case "vpn":
      return {
        label: "VPN / Mesh",
        className: "bg-[#F5F3FF] text-[#6D28D9] border-[#DDD6FE]",
        isWired: false,
      };
    case "p2p":
      return {
        label: "Global P2P (QUIC)",
        className: "bg-[#ECFEFF] text-[#0E7490] border-[#A5F3FC]",
        isWired: false,
      };
    case "relay":
      return {
        label: "Cloud Relay (E2EE)",
        className: "bg-[#FFFBEB] text-[#B45309] border-[#FDE68A]",
        isWired: false,
      };
    default:
      return {
        label: "LAN",
        className: "bg-[#F1F5F9] text-[#475569] border-[#CBD5E1]",
        isWired: false,
      };
  }
}

export function formatBytes(bytes: number): string {
  if (bytes === 0) return "0 B";
  const units = ["B", "KB", "MB", "GB"];
  const i = Math.min(Math.floor(Math.log(bytes) / Math.log(1024)), units.length - 1);
  return `${(bytes / Math.pow(1024, i)).toFixed(i === 0 ? 0 : 1)} ${units[i]}`;
}
