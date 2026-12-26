export type OsType = "macos" | "windows" | "linux";

export type LinkTransport =
  | "usb_direct"
  | "ethernet"
  | "wifi"
  | "vpn"
  | "p2p"
  | "relay"
  | "unknown";

export type TransportProtocol = "quic" | "tcp";

export type LinkQuality = "excellent" | "good" | "fair" | "poor";

export type EdgeDirection = "left" | "right" | "top" | "bottom";

export type MouseButton = "left" | "right" | "middle" | "back" | "forward";

export interface DisplayInfo {
  id: number;
  name: string;
  x: number;
  y: number;
  width: number;
  height: number;
  scale_factor: number;
  is_primary: boolean;
}

export interface DeviceProfile {
  device_id: string;
  name: string;
  os: OsType;
  protocol_version: number;
  displays: DisplayInfo[];
  control_port: number;
  public_key_b64: string;
}

export interface LocalInterfaceInfo {
  name: string;
  ip: string;
  broadcast: string;
  transport: LinkTransport;
}

export interface DiscoveredEndpoint {
  ip: string;
  port: number;
  transport: LinkTransport;
  last_seen_ms: number;
}

export interface DiscoveredPeer {
  device_id: string;
  name: string;
  os: OsType;
  public_key_b64: string;
  control_port: number;
  endpoints: DiscoveredEndpoint[];
  best_transport: LinkTransport;
  last_seen_ms: number;
}

export interface PermissionStatus {
  platform: OsType;
  accessibility_granted: boolean;
  screen_recording_granted: boolean;
  notes: string;
}

export type ImeToggleMode =
  | "auto"
  | "caps_lock"
  | "right_cmd"
  | "left_cmd"
  | "both_cmd"
  | "off";

export interface SmartKeyMapConfig {
  swap_cmd_ctrl_across_os: boolean;
  ime_toggle_mode?: ImeToggleMode;
}

export interface EdgeSwitchConfig {
  enabled: boolean;
  edge_delay_ms: number;
  corner_guard_px: number;
  locked: boolean;
}

export type LanguagePref = "auto" | "ko" | "en";

export interface PeerPlacement {
  peer_device_id: string;
  edge: EdgeDirection;
  offset_ratio: number;
  local_display_id?: number | null;
  target_display_id?: number | null;
}

export interface TrustedPeer {
  device_id: string;
  name: string;
  os: OsType;
  public_key_b64: string;
  added_at_ms: number;
  last_known_ips: string[];
}

export type ScaleMode = "fit" | "actual";
export type AudioOutputMode = "client" | "host" | "both" | "muted";
export type CursorStyleMode = "default" | "crosshair" | "hidden";
export type GuiDisplayMode = "windowed" | "borderless" | "fullscreen";
export type VideoDecoderMode = "auto" | "hardware" | "software";
export type VideoCodecMode = "auto" | "mjpeg_simd" | "h264" | "hevc";
export type RendererMode = "canvas2d" | "webgl";

export interface RemoteDesktopSettings {
  // Basic
  max_width: number;
  target_fps: number;
  bitrate_mbps: number;
  quality: number;
  adaptive_fps: boolean;
  image_smoothing: boolean;
  scale_mode: ScaleMode;
  // Audio
  mute_host_pc: boolean;
  audio_output: AudioOutputMode;
  // Input
  invert_scroll: boolean;
  mouse_sensitivity: number;
  capture_system_shortcuts: boolean;
  cursor_style: CursorStyleMode;
  // UI
  display_mode: GuiDisplayMode;
  show_overlay: boolean;
  show_stats_overlay: boolean;
  show_warnings: boolean;
  show_toolbar_hints: boolean;
  // Advanced
  video_decoder: VideoDecoderMode;
  video_codec: VideoCodecMode;
  renderer: RendererMode;
  show_perf_metrics: boolean;
}

export type RemoteDesktopSettingsOverride = Partial<RemoteDesktopSettings>;

export interface SavedDevice {
  id: string;
  name: string;
  os: OsType;
  addresses: string[];
  p2p_endpoint_id?: string | null;
  relay_server: string | null;
  relay_room_code: string | null;
  public_key_b64: string | null;
  pinned: boolean;
  last_connected_ms: number;
  remote_overrides?: RemoteDesktopSettingsOverride | null;
}

export interface UpdateInfo {
  current_version: string;
  latest_version: string;
  update_available: boolean;
  release_url: string;
  release_notes: string;
  asset_name: string | null;
  download_url: string | null;
  asset_size: number | null;
  expected_sha256: string | null;
}

export interface UpdateProgress {
  stage: "downloading" | "verifying" | "installing" | "restarting" | "error";
  downloaded_bytes: number;
  total_bytes: number;
  percent: number;
  message: string;
}

export interface RemoteVideoConfig {
  display_index: number;
  target_fps: number;
  quality: number;
  max_width: number;
  adaptive: boolean;
}

export interface AppConfig {
  device_id: string;
  device_name: string;
  language: LanguagePref;
  secret_key_b64: string;
  control_port: number;
  discovery_port: number;
  p2p_enabled?: boolean;
  p2p_relay_url?: string;
  relay_server_addr: string;
  relay_room_code: string;
  prefer_wired: boolean;
  auto_reconnect: boolean;
  auto_check_updates: boolean;
  minimize_to_tray_on_close: boolean;
  show_tray_icon: boolean;
  show_tray_traffic: boolean;
  launch_at_login: boolean;
  global_shortcuts_enabled: boolean;
  onboarding_completed: boolean;
  clipboard_sync_enabled: boolean;
  cursor_sensitivity?: number;
  download_dir: string;
  smart_keymap: SmartKeyMapConfig;
  edge_switch: EdgeSwitchConfig;
  placements: PeerPlacement[];
  trusted_peers: TrustedPeer[];
  saved_devices: SavedDevice[];
  remote_video: RemoteVideoConfig;
  remote_desktop_settings?: RemoteDesktopSettings;
}

export interface SessionSnapshot {
  connected: boolean;
  peer: DeviceProfile | null;
  remote_addr: string | null;
  transport: LinkTransport | null;
  transport_protocol?: TransportProtocol | null;
  transport_label: string;
  is_wired: boolean;
  rtt_ms: number | null;
  jitter_ms?: number | null;
  link_quality?: LinkQuality | null;
  sas_pin: string | null;
  controlling_peer: boolean;
  peer_controlling_us: boolean;
  remote_desktop_active: boolean;
  relay_hosting: boolean;
  reconnecting?: boolean;
  reconnect_attempt?: number;
}

export interface PairingPrompt {
  request_id: string;
  peer_name: string;
  peer_os: OsType;
  peer_device_id: string;
  remote_addr: string;
  transport: LinkTransport;
  sas_pin: string;
}

export interface OutboundPinEvent {
  peer_name: string;
  sas_pin: string;
}

export interface RemoteFrameMeta {
  seq: number;
  display_index: number;
  width: number;
  height: number;
  timestamp_ms: number;
  byte_len: number;
}

export interface ClipboardHistoryItem {
  id: string;
  direction: "sent" | "received";
  kind: "text" | "image";
  preview: string;
  timestamp_ms: number;
}

export interface TransferItem {
  transfer_id: string;
  file_name: string;
  direction: "upload" | "download";
  total_bytes: number;
  transferred_bytes: number;
  status: "pending" | "transferring" | "completed" | "failed";
  saved_path: string | null;
  error: string | null;
}

export interface LocalStatus {
  profile: DeviceProfile;
  p2p_endpoint_id: string;
  p2p_online: boolean;
  p2p_custom_relay: boolean;
  interfaces: LocalInterfaceInfo[];
  permissions: PermissionStatus;
  config: AppConfig;
  session: SessionSnapshot;
  discovered_peers: DiscoveredPeer[];
  clipboard_history: ClipboardHistoryItem[];
  transfers: TransferItem[];
}

export interface ToastNotice {
  kind: "info" | "success" | "warning";
  code: string;
  detail: string | null;
}

export interface DiagnosticLogEntry {
  timestamp_ms: number;
  level: string;
  message: string;
}

export interface DiagnosticsReport {
  app_version: string;
  os: OsType;
  uptime_secs: number;
  tcp_listener_ok: boolean;
  quic_listener_ok?: boolean;
  p2p_online?: boolean;
  p2p_custom_relay?: boolean;
  p2p_endpoint_id?: string;
  control_port: number;
  discovery_port: number;
  connected: boolean;
  transport_label: string;
  transport_protocol?: TransportProtocol | null;
  rtt_ms: number | null;
  jitter_ms?: number | null;
  link_quality?: LinkQuality | null;
  input_events_sent: number;
  input_events_received: number;
  frames_sent: number;
  frames_dropped: number;
  reconnect_count: number;
  wired_upgrade_count: number;
  p2p_upgrade_count?: number;
  permissions: PermissionStatus;
  interfaces: LocalInterfaceInfo[];
  recent_logs: DiagnosticLogEntry[];
}

export type NavTab =
  | "devices"
  | "layout"
  | "remote"
  | "transfers"
  | "diagnostics"
  | "settings";
