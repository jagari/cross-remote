import type { LanguagePref, LinkTransport } from "./types";

export type ResolvedLang = "ko" | "en";

export function resolveLanguage(pref?: string): ResolvedLang {
  if (pref === "ko") return "ko";
  if (pref === "en") return "en";
  if (typeof navigator !== "undefined" && navigator.language.toLowerCase().startsWith("ko")) {
    return "ko";
  }
  return "en";
}

export interface Translations {
  nav: {
    subtitle: string;
    devices: string;
    layout: string;
    remote: string;
    transfers: string;
    diagnostics: string;
    settings: string;
    permissionsNeeded: string;
    permissionsNeededDesc: string;
    standby: string;
    reconnecting: (attempt: number) => string;
    listeningNearby: string;
  };
  transport: Record<LinkTransport, string>;
  devices: {
    title: string;
    subtitle: string;
    wiredTag: string;
    wirelessTag: string;
    measuring: string;
    displaysCount: (n: number) => string;
    controllingRemote: string;
    switchCursorNow: string;
    remoteDesktop: string;
    disconnect: string;
    nearbyTitle: string;
    scanningHint: string;
    lookingTitle: string;
    lookingDesc: string;
    connectedOpenRemote: string;
    instantConnect: string;
    pairConnect: string;
    trustedTooltip: string;
    directTitle: string;
    directDesc: string;
    directAddrLabel: string;
    directAddrPlaceholder: string;
    connect: string;
    relayRoomLabel: string;
    relayServerPlaceholder: string;
    relayCodePlaceholder: string;
    joinRoom: string;
    thisComputer: string;
    port: string;
    activeInterfaces: string;
    wiredShort: string;
    copyAddr: string;
    relayHostCode: string;
    copyCode: string;
    waitingRelay: string;
    hostOnRelay: string;
    savedDevicesTitle: string;
    savedDevicesSubtitle: string;
    addDeviceBtn: string;
    savedDevicesEmpty: string;
    onlineBadge: string;
    offlineBadge: string;
    saveDeviceBtn: string;
    savedBadge: string;
    editDeviceTitle: string;
    addDeviceTitle: string;
    deviceNameField: string;
    osField: string;
    addressesField: string;
    addressesPlaceholder: string;
    relayServerOptional: string;
    relayCodeOptional: string;
    cancel: string;
    save: string;
    deleteDevice: string;
    editDevice: string;
    relayConfigured: string;
    p2pReadyBadge: string;
    p2pMyIdLabel: string;
    p2pOnlineTag: string;
    p2pOfflineTag: string;
    p2pCustomRelayTag: string;
    p2pBuiltInRelayTag: string;
    p2pTitle: string;
    p2pDesc: string;
    p2pInputPlaceholder: string;
    p2pConnectBtn: string;
    p2pFieldOptional: string;
    p2pCopyId: string;
    advancedDockBtn: string;
  };
  layout: {
    title: string;
    subtitle: string;
    syncBadge: string;
    screenLocked: string;
    lockToScreen: string;
    testHandoff: string;
    thisDevice: string;
    peerDevice: string;
    primaryBadge: string;
    subBadge: string;
    snapped: (dir: string) => string;
    placeHere: (dir: string) => string;
    dirLabels: { left: string; right: string; top: string; bottom: string };
    peerPositionLabel: string;
    monitorMappingTitle: string;
    monitorMappingDesc: string;
    localMonitorLabel: string;
    targetMonitorLabel: string;
    autoPrimary: string;
    offsetLabel: string;
    seamlessTitle: string;
    seamlessDesc: string;
    delayLabel: string;
    cornerGuardLabel: string;
    emergencyPrefix: string;
    emergencySuffix: string;
    mirrorSyncNote: string;
  };
  remote: {
    viewerTitle: string;
    viewerEmptyDesc: string;
    goToDevices: string;
    startStream: string;
    stopStream: string;
    fastQuality: string;
    balancedQuality: string;
    ultraQuality: string;
    nativeRes: string;
    fit: string;
    actual: string;
    fullscreen: string;
    keyboardActive: string;
    readyToStream: (name: string) => string;
    readyDesc: string;
    startRemoteBtn: string;
    waitingFrame: string;
  };
  transfers: {
    title: string;
    subtitle: string;
    directFileTitle: string;
    savedTo: string;
    sendFiles: string;
    readyToSend: (name: string) => string;
    connectToSend: string;
    clipboardTitle: string;
    clipboardDesc: string;
    autoSyncOn: string;
    clipboardEmpty: string;
    sent: string;
    received: string;
    copyAgain: string;
  };
  settings: {
    title: string;
    subtitle: string;
    languageTitle: string;
    languageDesc: string;
    langAuto: string;
    langKo: string;
    langEn: string;
    permissionsTitle: string;
    recheck: string;
    accessibilityTitle: string;
    screenRecordingTitle: string;
    granted: string;
    actionRequired: string;
    openSettings: string;
    behaviorTitle: string;
    smartKeymapTitle: string;
    smartKeymapDesc: string;
    imeToggleTitle: string;
    imeToggleDesc: string;
    imeModeAuto: string;
    imeModeCapsLock: string;
    imeModeRightCmd: string;
    imeModeLeftCmd: string;
    imeModeBothCmd: string;
    imeModeOff: string;
    cursorSpeedTitle: string;
    cursorSpeedDesc: string;
    cursorSpeedDefault: (val: string) => string;
    preferWiredTitle: string;
    preferWiredDesc: string;
    clipboardSyncTitle: string;
    clipboardSyncDesc: string;
    autoReconnectTitle: string;
    autoReconnectDesc: string;
    identityTitle: string;
    deviceNameLabel: string;
    relayServerLabel: string;
    p2pEnabledTitle: string;
    p2pEnabledDesc: string;
    p2pRelayUrlLabel: string;
    p2pRelayUrlPlaceholder: string;
    saved: string;
    saveChanges: string;
    trustedTitle: (n: number) => string;
    trustedEmpty: string;
    removeTrust: string;
    updateTitle: string;
    updateDesc: string;
    currentVersion: string;
    autoCheckUpdatesTitle: string;
    autoCheckUpdatesDesc: string;
    checkNowBtn: string;
    checking: string;
    upToDate: string;
    newVersionReady: (v: string) => string;
    installUpdateBtn: string;
    updatingBanner: (v: string) => string;
    laterBtn: string;
    stageDownloading: string;
    stageVerifying: string;
    stageInstalling: string;
    stageRestarting: string;
    startupTrayTitle: string;
    minimizeToTrayTitle: string;
    minimizeToTrayDesc: string;
    showTrayIconTitle: string;
    showTrayIconDesc: string;
    showTrayTrafficTitle: string;
    showTrayTrafficDesc: string;
    launchAtLoginTitle: string;
    launchAtLoginDesc: string;
    globalShortcutsTitle: string;
    globalShortcutsDesc: string;
    replayTutorialBtn: string;
  };
  onboarding: {
    skip: string;
    prev: string;
    next: string;
    getStarted: string;
    step1Title: string;
    step1Subtitle: string;
    step1Bullets: [string, string, string];
    step2Title: string;
    step2Subtitle: string;
    step2Bullets: [string, string, string];
    step3Title: string;
    step3Subtitle: string;
    step3Bullets: [string, string, string];
    step4Title: string;
    step4Subtitle: string;
    step4ReadyHint: string;
  };
  diagnostics: {
    title: string;
    subtitle: string;
    refresh: string;
    copyReport: string;
    copied: string;
    uptime: string;
    tcpListener: string;
    healthy: string;
    portError: string;
    inputsSentRecv: string;
    videoSentDropped: string;
    autoRecovery: string;
    wiredUpgrades: string;
    recentLogs: string;
    noLogs: string;
    networkInterfaces: string;
  };
  dragDrop: {
    title: string;
    subtitleConnected: (name: string) => string;
    subtitleDisconnected: string;
  };
  toasts: {
    wired_upgraded: (d?: string | null) => string;
    p2p_upgraded: (d?: string | null) => string;
    reconnected: (d?: string | null) => string;
    connection_lost: string;
    cursor_reclaimed: string;
    cursor_local: string;
    cursor_remote: (d?: string | null) => string;
    screen_locked: string;
    screen_unlocked: string;
    file_received: (d?: string | null) => string;
    file_dropped: (n: number) => string;
  };
  pairing: {
    pairNewTitle: string;
    verifyCodeLabel: string;
    confirmCodeHint: (name: string) => string;
    decline: string;
    trustAndPair: string;
    waitingApproval: string;
    acceptOnPeer: (name: string) => string;
    securityPin: string;
    trustedAutoHint: string;
  };
}

export const DICT: Record<ResolvedLang, Translations> = {
  ko: {
    nav: {
      subtitle: "Mac ↔ Windows 브릿지",
      devices: "기기 및 연결",
      layout: "디스플레이 배치",
      remote: "원격 데스크톱",
      transfers: "클립보드 및 파일",
      diagnostics: "헬스 및 진단",
      settings: "설정",
      permissionsNeeded: "macOS 권한 필요",
      permissionsNeededDesc: "손쉬운 사용 및 화면 기록 권한 허용 필요",
      standby: "대기 중",
      reconnecting: (n) => `재연결 중 (#${n})`,
      listeningNearby: "주변 기기 탐색 중",
    },
    transport: {
      usb_direct: "USB / Thunderbolt 직결",
      ethernet: "유선 이더넷",
      wifi: "Wi-Fi 무선",
      vpn: "VPN / 메시 네트워크",
      p2p: "글로벌 P2P (QUIC)",
      relay: "클라우드 릴레이 (E2EE)",
      unknown: "로컬 네트워크",
    },
    devices: {
      title: "기기 및 연결",
      subtitle: "유선(USB-C/이더넷) 우선 자동 연결 및 종단간 암호화 적용",
      wiredTag: "유선",
      wirelessTag: "무선",
      measuring: "측정 중…",
      displaysCount: (n) => `모니터 ${n}대`,
      controllingRemote: "상대 화면 제어 중",
      switchCursorNow: "커서 즉시 넘기기",
      remoteDesktop: "원격 데스크톱",
      disconnect: "연결 끊기",
      nearbyTitle: "주변 기기 (자동 탐색)",
      scanningHint: "USB-C / Thunderbolt · 이더넷 · Wi-Fi 전체 스캔 중",
      lookingTitle: "Windows PC 또는 Mac 탐색 중…",
      lookingDesc:
        "같은 Wi-Fi, 유선 랜, USB-C / Thunderbolt로 연결된 PC에서 Cross Remote 실행 시 자동 표시",
      connectedOpenRemote: "연결됨 · 원격 화면 열기",
      instantConnect: "즉시 연결",
      pairConnect: "페어링 및 연결",
      trustedTooltip: "신뢰된 기기 — 자동 재연결 지원",
      directTitle: "직접 IP 및 외부 원격 접속",
      directDesc: "LAN/USB IP, Tailscale 주소 또는 릴레이 방 코드로 직접 접속",
      directAddrLabel: "직접 주소 (LAN / USB IP / Tailscale)",
      directAddrPlaceholder: "예: 192.168.1.42 또는 169.254.10.2:24800",
      connect: "연결",
      relayRoomLabel: "원격 릴레이 방 접속 (집 밖 외부망)",
      relayServerPlaceholder: "릴레이 서버 주소 (예: relay.example.com:24802)",
      relayCodePlaceholder: "방 코드 입력 (CR-XXXX-XXXX)",
      joinRoom: "방 입장",
      thisComputer: "이 컴퓨터",
      port: "포트",
      activeInterfaces: "활성 네트워크 인터페이스 (유선 우선)",
      wiredShort: "유선",
      copyAddr: "주소 복사",
      relayHostCode: "원격 릴레이 호스트 코드",
      copyCode: "코드 복사",
      waitingRelay: "릴레이 대기 중…",
      hostOnRelay: "릴레이 대기 켜기",
      savedDevicesTitle: "내 저장된 기기",
      savedDevicesSubtitle: "연결 기기 자동 저장 · 유선 → Wi-Fi → 릴레이 순 원클릭 연결",
      addDeviceBtn: "기기 추가",
      savedDevicesEmpty: "저장된 기기 없음 — 주변 기기 연결 또는 ‘기기 추가’로 IP/릴레이 저장",
      onlineBadge: "온라인",
      offlineBadge: "오프라인",
      saveDeviceBtn: "내 기기 저장",
      savedBadge: "저장됨",
      editDeviceTitle: "저장된 기기 편집",
      addDeviceTitle: "내 기기 직접 저장",
      deviceNameField: "기기 이름 (별칭)",
      osField: "운영체제",
      addressesField: "IP 주소 목록 (쉼표로 구분)",
      addressesPlaceholder: "예: 169.254.10.2:24800, 192.168.1.42:24800",
      relayServerOptional: "릴레이 서버 주소 (선택)",
      relayCodeOptional: "릴레이 방 코드 (선택, 예: CR-1234-5678)",
      cancel: "취소",
      save: "저장",
      deleteDevice: "삭제",
      editDevice: "편집",
      relayConfigured: "릴레이 설정됨",
      p2pReadyBadge: "외부망 P2P",
      p2pMyIdLabel: "내 원격 P2P ID",
      p2pOnlineTag: "온라인",
      p2pOfflineTag: "대기 중",
      p2pCustomRelayTag: "커스텀 릴레이",
      p2pBuiltInRelayTag: "무료 글로벌 릴레이",
      p2pTitle: "외부망 글로벌 P2P 연결 (자동 NAT 홀펀칭)",
      p2pDesc: "다른 Wi-Fi·핫스팟 간 포트포워딩 없이 상대 P2P ID로 종단간 암호화 연결 · 1회 연결 후 자동 저장",
      p2pInputPlaceholder: "상대 PC의 원격 P2P ID 붙여넣기",
      p2pConnectBtn: "P2P 연결",
      p2pFieldOptional: "원격 P2P ID (선택, 외부망 자동 연결용)",
      p2pCopyId: "원격 P2P ID 복사",
      advancedDockBtn: "외부망 P2P · 직접 IP",
    },
    layout: {
      title: "유니버설 디스플레이 배치",
      subtitle:
        "멀티 모니터 연결 대상과 방향 지정 · 한쪽 변경 시 상대 PC에 자동 반영",
      syncBadge: "양방향 실시간 동기화",
      screenLocked: "현재 화면 잠금됨",
      lockToScreen: "현재 화면에 잠금",
      testHandoff: "커서 전환 테스트",
      thisDevice: "이 기기",
      peerDevice: "상대 기기",
      primaryBadge: "주 모니터",
      subBadge: "서브",
      snapped: (dir) => `${dir} 연결됨`,
      placeHere: (dir) => `${dir}에 배치`,
      dirLabels: { left: "왼쪽", right: "오른쪽", top: "위쪽", bottom: "아래쪽" },
      peerPositionLabel: "이 컴퓨터 기준 상대 화면 위치",
      monitorMappingTitle: "멀티 모니터 연결 대상 지정",
      monitorMappingDesc:
        "멀티 모니터 환경에서 주 모니터·서브 모니터 중 커서 전환 대상 선택",
      localMonitorLabel: "내 컴퓨터 출발 모니터",
      targetMonitorLabel: "상대 컴퓨터 진입 모니터",
      autoPrimary: "자동 (주 모니터 우선)",
      offsetLabel: "경계 높이/위치 미세 오프셋",
      seamlessTitle: "화면 경계 자동 전환 (Universal Control)",
      seamlessDesc: "지정 모니터 경계로 마우스 이동 시 상대 PC로 자동 전환",
      delayLabel: "경계 저항 지연 (실수 전환 방지)",
      cornerGuardLabel: "모서리 보호 영역 (창 닫기 버튼 보호)",
      emergencyPrefix: "긴급 커서 복귀:",
      emergencySuffix: "입력 시 마우스·키보드 제어권 즉시 복구",
      mirrorSyncNote:
        "Mac·Windows 어느 쪽에서 변경해도 연결된 상대 앱에 거울 대칭 즉시 동기화",
    },
    remote: {
      viewerTitle: "원격 데스크톱",
      viewerEmptyDesc:
        "Windows PC 또는 Mac 연결 후 저지연 암호화 원격 화면 제어 지원",
      goToDevices: "기기 탭으로 이동",
      startStream: "원격 화면 시작",
      stopStream: "스트림 중지",
      fastQuality: "빠름 (45%)",
      balancedQuality: "균형 (75%)",
      ultraQuality: "초고화질 (90%)",
      nativeRes: "원본 해상도",
      fit: "창 맞춤",
      actual: "1:1 원본",
      fullscreen: "전체 화면",
      keyboardActive: "키보드 입력 활성",
      readyToStream: (name) => `${name} 원격 화면 준비 완료`,
      readyDesc: "원격 화면 시작 시 실시간 스트리밍 및 원격 제어 활성화",
      startRemoteBtn: "원격 데스크톱 시작",
      waitingFrame: "암호화 첫 프레임 수신 대기 중…",
    },
    transfers: {
      title: "클립보드 및 파일 전송",
      subtitle:
        "텍스트·이미지 복사 시 자동 동기화 · 파일 SHA-256 무결성 검증 고속 전송",
      directFileTitle: "직접 파일 전송",
      savedTo: "수신 폴더:",
      sendFiles: "파일 보내기",
      readyToSend: (name) => `${name}으로 파일 전송 준비 완료`,
      connectToSend: "기기 연결 시 유선/LAN 최대 속도로 파일 전송",
      clipboardTitle: "유니버설 클립보드 기록",
      clipboardDesc: "macOS ↔ Windows 실시간 암호화 텍스트/스크린샷 동기화",
      autoSyncOn: "자동 동기화 켜짐",
      clipboardEmpty: "어느 PC에서든 텍스트·이미지 복사 시 이곳에 실시간 표시",
      sent: "보냄",
      received: "받음",
      copyAgain: "다시 복사",
    },
    settings: {
      title: "설정 및 권한",
      subtitle: "언어, 시스템 권한, 스마트 키 매핑, 유선 우선 연결 및 신뢰 기기 관리",
      languageTitle: "언어 설정 (Language)",
      languageDesc: "앱 인터페이스 표시 언어 선택",
      langAuto: "시스템 자동",
      langKo: "한국어",
      langEn: "English",
      permissionsTitle: "시스템 권한 상태",
      recheck: "다시 확인",
      accessibilityTitle: "손쉬운 사용 (마우스·키보드 공유)",
      screenRecordingTitle: "화면 기록 (원격 데스크톱 스트리밍)",
      granted: "허용됨",
      actionRequired: "권한 필요",
      openSettings: "설정 열기",
      behaviorTitle: "키보드 · 클립보드 · 네트워크 동작",
      smartKeymapTitle: "스마트 Mac ⌘ Command ↔ Windows Ctrl 자동 변환",
      smartKeymapDesc:
        "Mac ⌘C / ⌘V / ⌘Z 입력 시 Windows Ctrl+C / Ctrl+V / Ctrl+Z로 자동 변환",
      imeToggleTitle: "한영 전환 키 (macOS → Windows)",
      imeToggleDesc:
        "Mac에서 누른 한영 전환 키를 Windows 한/영(VK_HANGUL)으로 전달 (길게 누르면 Caps Lock 유지)",
      imeModeAuto: "자동 (Caps Lock · 오른쪽 ⌘ · Karabiner F13~F20)",
      imeModeCapsLock: "Caps Lock (짧게 누름)",
      imeModeRightCmd: "오른쪽 Command 단독 탭",
      imeModeLeftCmd: "왼쪽 Command 단독 탭",
      imeModeBothCmd: "양쪽 Command + Caps Lock",
      imeModeOff: "사용 안 함",
      cursorSpeedTitle: "원격 커서 이동 속도",
      cursorSpeedDesc: "상대 PC 제어 시 마우스·트랙패드 이동 감도 조절 (기본 0.70×)",
      cursorSpeedDefault: (val) => `기본값 (${val}×)`,
      preferWiredTitle: "유선 연결 우선 (USB-C / Thunderbolt / 이더넷)",
      preferWiredDesc: "유선 케이블 연결 시 Wi-Fi보다 유선 경로 우선 사용",
      clipboardSyncTitle: "유니버설 클립보드 자동 동기화",
      clipboardSyncDesc: "연결된 두 컴퓨터 간 복사 텍스트·이미지 실시간 공유",
      autoReconnectTitle: "신뢰된 기기 자동 재연결",
      autoReconnectDesc: "페어링된 기기 감지 시 클릭 없이 자동 재연결",
      identityTitle: "기기 이름 및 외부망 연결",
      deviceNameLabel: "기기 표시 이름",
      relayServerLabel: "레거시 TCP 릴레이 주소 (host:port)",
      p2pEnabledTitle: "외부망 글로벌 P2P (자동 NAT 홀펀칭)",
      p2pEnabledDesc: "다른 네트워크(집 ↔ 카페·학교·핫스팟)에서도 포트포워딩 없이 원클릭 P2P QUIC 연결",
      p2pRelayUrlLabel: "커스텀 P2P 릴레이 URL (선택, HTTPS)",
      p2pRelayUrlPlaceholder: "비워두면 무료 글로벌 릴레이 자동 사용 (예: https://relay.example.com)",
      saved: "저장됨",
      saveChanges: "변경사항 저장",
      trustedTitle: (n) => `신뢰된 기기 (${n})`,
      trustedEmpty: "신뢰된 기기 없음 — 1회 페어링 후 자동 연결 지원",
      removeTrust: "신뢰 해제",
      updateTitle: "소프트웨어 자동 업데이트",
      updateDesc: "GitHub Releases 최신 버전 확인 및 원클릭 자동 패치",
      currentVersion: "현재 버전",
      autoCheckUpdatesTitle: "앱 실행 시 자동 업데이트 확인",
      autoCheckUpdatesDesc: "새 버전 출시 시 상단 배너 표시",
      checkNowBtn: "업데이트 확인",
      checking: "확인 중…",
      upToDate: "최신 버전 사용 중",
      newVersionReady: (v) => `새 버전 v${v} 출시`,
      installUpdateBtn: "지금 업데이트 및 설치",
      updatingBanner: (v) => `Cross Remote v${v} 업데이트 가능`,
      laterBtn: "나중에",
      stageDownloading: "다운로드 중",
      stageVerifying: "SHA-256 무결성 검증 중…",
      stageInstalling: "업데이트 설치 중…",
      stageRestarting: "앱 재시작 중…",
      startupTrayTitle: "트레이 상주 · 자동 실행 · 단축키",
      minimizeToTrayTitle: "창 닫기(X) 시 메뉴바/트레이로 숨기기",
      minimizeToTrayDesc: "창을 닫아도 백그라운드 연결 유지",
      showTrayIconTitle: "메뉴바 / 시스템 트레이 아이콘 표시",
      showTrayIconDesc: "해제 시 메뉴바 아이콘 숨김 (숨김 상태에서는 창 닫기 시 앱 종료)",
      showTrayTrafficTitle: "메뉴바 실시간 트래픽 모니터링",
      showTrayTrafficDesc: "메뉴바 확장 메뉴 및 상단 표시줄(macOS)에 송수신 속도(↑/↓)·누적량 표시",
      launchAtLoginTitle: "OS 로그인 시 자동 실행 (백그라운드 시작)",
      launchAtLoginDesc: "부팅 후 창 없이 트레이에서 백그라운드 시작",
      globalShortcutsTitle: "글로벌 단축키 활성화",
      globalShortcutsDesc: "⌘+⌥+S / Ctrl+Alt+S(커서 전환), ⌘+⌥+L / Ctrl+Alt+L(화면 잠금) 사용",
      replayTutorialBtn: "시작 튜토리얼 다시 보기",
    },
    onboarding: {
      skip: "건너뛰기",
      prev: "이전",
      next: "다음",
      getStarted: "시작하기",
      step1Title: "Cross Remote 시작하기",
      step1Subtitle: "Mac과 Windows를 하나의 작업 공간처럼 자연스럽게 연결",
      step1Bullets: [
        "하나의 마우스·키보드로 화면 경계를 부드럽게 넘나들기",
        "같은 네트워크는 물론 외부에서도 저지연 암호화 원격 데스크톱",
        "텍스트·스크린샷 자동 클립보드 공유 및 드래그 앤 드롭 파일 전송",
      ],
      step2Title: "케이블만 꽂거나 같은 Wi-Fi면 자동 연결",
      step2Subtitle: "복잡한 설정 없이 주변 Mac·Windows 기기 자동 탐색",
      step2Bullets: [
        "USB-C / Thunderbolt / 유선 이더넷 연결 시 Wi-Fi보다 자동으로 우선 선택",
        "최초 1회 6자리 보안 PIN 확인 (X25519 + ChaCha20-Poly1305 종단간 암호화)",
        "연결한 PC는 ‘내 저장된 기기’에 자동 등록되어 다음부터 원클릭·자동 재연결",
      ],
      step3Title: "멀티 모니터 배치 & 핵심 단축키",
      step3Subtitle: "주 모니터와 서브 모니터 중 연결할 화면을 자유롭게 지정",
      step3Bullets: [
        "한쪽 OS에서 디스플레이 방향·모니터를 바꾸면 상대 앱에 거울 대칭 실시간 동기화",
        "커서 즉시 전환: ⌘+⌥+S (Mac) / Ctrl+Alt+S (Windows) · 화면 잠금: +L",
        "비상 시 언제든 Esc를 빠르게 3번 누르면 즉시 이 컴퓨터로 커서 복귀",
      ],
      step4Title: "초저지연 원격 화면 & 권한 준비",
      step4Subtitle: "고속 바이너리 스트리밍과 자동 업데이트로 항상 쾌적하게 유지",
      step4ReadyHint: "준비 완료 — 양쪽 PC에서 Cross Remote를 실행해 연결",
    },
    diagnostics: {
      title: "헬스 및 진단",
      subtitle: "실시간 연결 상태, 프레임 백프레셔, 포트·권한 상태 및 최근 이벤트 로그 확인",
      refresh: "새로고침",
      copyReport: "진단 리포트 복사",
      copied: "복사됨!",
      uptime: "가동 시간",
      tcpListener: "제어 리스너 포트",
      healthy: "정상 작동",
      portError: "바인딩 오류",
      inputsSentRecv: "입력 이벤트 (송신 / 수신)",
      videoSentDropped: "비디오 프레임 (전송 / 드롭)",
      autoRecovery: "자동 재연결 횟수",
      wiredUpgrades: "유선 자동 승격",
      recentLogs: "최근 엔진 로그",
      noLogs: "기록된 이벤트 로그 없음",
      networkInterfaces: "감지된 네트워크 인터페이스",
    },
    dragDrop: {
      title: "여기에 파일을 놓아 바로 전송",
      subtitleConnected: (name) => `${name}으로 암호화 고속 전송 시작`,
      subtitleDisconnected: "기기 연결 후 파일 드롭 가능",
    },
    toasts: {
      wired_upgraded: (d) => `${d ?? "상대 기기"}와 유선 연결로 자동 승격됨`,
      p2p_upgraded: (d) => `${d ?? "상대 기기"}와 P2P QUIC 직접 연결로 승격됨`,
      reconnected: (d) => `${d ?? "상대 기기"}에 자동 재연결됨`,
      connection_lost: "연결 끊김 — 커서 복구 및 자동 재연결 시도 중…",
      cursor_reclaimed: "긴급 단축키로 커서 제어권 복구",
      cursor_local: "커서를 이 컴퓨터로 전환",
      cursor_remote: (d) => `커서를 ${d ?? "상대 컴퓨터"}로 전환`,
      screen_locked: "현재 화면에 커서 잠금",
      screen_unlocked: "화면 잠금 해제",
      file_received: (d) => `파일 수신 완료: ${d ?? ""}`,
      file_dropped: (n) => `파일 ${n}개 전송 시작`,
    },
    pairing: {
      pairNewTitle: "새 기기 페어링 요청",
      verifyCodeLabel: "6자리 보안 코드 확인",
      confirmCodeHint: (name) => `${name} 화면에 표시된 6자리 코드와 일치 여부 확인`,
      decline: "거절",
      trustAndPair: "신뢰 및 연결",
      waitingApproval: "상대방 승인 대기 중",
      acceptOnPeer: (name) => `${name}에서 연결 수락 대기`,
      securityPin: "보안 PIN 코드",
      trustedAutoHint: "한 번 신뢰 등록 시 다음부터 코드 확인 없이 자동 연결",
    },
  },
  en: {
    nav: {
      subtitle: "Mac ↔ Windows Bridge",
      devices: "Devices",
      layout: "Display Layout",
      remote: "Remote Desktop",
      transfers: "Clipboard & Files",
      diagnostics: "Health & Diagnostics",
      settings: "Settings",
      permissionsNeeded: "macOS Permissions Needed",
      permissionsNeededDesc: "Enable Accessibility & Screen Recording to share input and video.",
      standby: "Standby",
      reconnecting: (n) => `Reconnecting (#${n})`,
      listeningNearby: "Listening for nearby devices",
    },
    transport: {
      usb_direct: "USB / Thunderbolt Direct",
      ethernet: "Wired Ethernet",
      wifi: "Wi-Fi",
      vpn: "VPN / Mesh",
      p2p: "Global P2P (QUIC)",
      relay: "Cloud Relay (E2EE)",
      unknown: "LAN",
    },
    devices: {
      title: "Devices & Connections",
      subtitle: "Wired USB/Ethernet links are automatically prioritized over Wi-Fi with E2EE security.",
      wiredTag: "WIRED",
      wirelessTag: "WIRELESS",
      measuring: "measuring…",
      displaysCount: (n) => `${n} display${n === 1 ? "" : "s"}`,
      controllingRemote: "Controlling remote cursor",
      switchCursorNow: "Switch Cursor Now",
      remoteDesktop: "Remote Desktop",
      disconnect: "Disconnect",
      nearbyTitle: "Nearby Devices (Auto-Discovery)",
      scanningHint: "Scanning USB-C / Thunderbolt, Ethernet & Wi-Fi",
      lookingTitle: "Looking for your Windows PC or Mac…",
      lookingDesc:
        "Open Cross Remote on your other computer over the same Wi-Fi, Ethernet, or direct USB-C / Thunderbolt cable and it will appear automatically.",
      connectedOpenRemote: "Connected · Open Remote",
      instantConnect: "Instant Connect",
      pairConnect: "Pair & Connect",
      trustedTooltip: "Trusted device — zero-click reconnect",
      directTitle: "Direct IP & Remote Access (Anywhere)",
      directDesc: "Connect via USB/Ethernet IP, Tailscale/ZeroTier, or an E2EE Relay room code.",
      directAddrLabel: "Direct Address (LAN / USB IP / Tailscale)",
      directAddrPlaceholder: "e.g. 192.168.1.42 or 169.254.10.2:24800",
      connect: "Connect",
      relayRoomLabel: "Remote Relay Room (Outside Home Network)",
      relayServerPlaceholder: "Relay server host:port (e.g. relay.example.com:24802)",
      relayCodePlaceholder: "Remote Room Code (CR-XXXX-XXXX)",
      joinRoom: "Join Room",
      thisComputer: "This Computer",
      port: "Port",
      activeInterfaces: "Active Network Interfaces (Wired prioritized)",
      wiredShort: "Wired",
      copyAddr: "Copy address",
      relayHostCode: "Remote Relay Host Code",
      copyCode: "Copy code",
      waitingRelay: "Waiting on Relay…",
      hostOnRelay: "Host on Relay",
      savedDevicesTitle: "My Saved Devices",
      savedDevicesSubtitle: "Connected computers are saved automatically — one click tries Wired → Wi-Fi → Relay.",
      addDeviceBtn: "Add Device",
      savedDevicesEmpty: "No saved devices yet. Connect to a nearby device or click “Add Device” to bookmark an IP or Relay code.",
      onlineBadge: "Online",
      offlineBadge: "Offline",
      saveDeviceBtn: "Save Device",
      savedBadge: "Saved",
      editDeviceTitle: "Edit Saved Device",
      addDeviceTitle: "Save New Device",
      deviceNameField: "Device Name / Nickname",
      osField: "Operating System",
      addressesField: "IP Addresses (comma-separated)",
      addressesPlaceholder: "e.g. 169.254.10.2:24800, 192.168.1.42:24800",
      relayServerOptional: "Relay Server (optional)",
      relayCodeOptional: "Relay Room Code (optional, e.g. CR-1234-5678)",
      cancel: "Cancel",
      save: "Save",
      deleteDevice: "Remove",
      editDevice: "Edit",
      relayConfigured: "Relay Ready",
      p2pReadyBadge: "WAN P2P",
      p2pMyIdLabel: "My Remote P2P ID",
      p2pOnlineTag: "Online",
      p2pOfflineTag: "Standby",
      p2pCustomRelayTag: "Custom Relay",
      p2pBuiltInRelayTag: "Free Global Relay",
      p2pTitle: "Cross-Network Global P2P (Auto NAT Hole-Punching)",
      p2pDesc: "Connect across different Wi-Fi or 5G networks without port forwarding. Saved automatically after first pairing.",
      p2pInputPlaceholder: "Paste peer Remote P2P ID",
      p2pConnectBtn: "Connect P2P",
      p2pFieldOptional: "Remote P2P ID (optional, for cross-network 1-click)",
      p2pCopyId: "Copy Remote P2P ID",
      advancedDockBtn: "Remote P2P & Manual IP",
    },
    layout: {
      title: "Universal Display Layout",
      subtitle:
        "Choose which monitor and edge bridges your Mac and Windows PC — changes mirror automatically on both sides.",
      syncBadge: "Live Bidirectional Sync",
      screenLocked: "Screen Locked",
      lockToScreen: "Lock to This Screen",
      testHandoff: "Test Cursor Handoff",
      thisDevice: "This Device",
      peerDevice: "Peer Device",
      primaryBadge: "Primary",
      subBadge: "Sub",
      snapped: (dir) => `Snapped ${dir}`,
      placeHere: (dir) => `Place ${dir}`,
      dirLabels: { left: "Left", right: "Right", top: "Above", bottom: "Below" },
      peerPositionLabel: "Peer Position Relative to This Screen",
      monitorMappingTitle: "Multi-Monitor Target Selection",
      monitorMappingDesc:
        "When either PC has multiple monitors, choose exactly which monitor the cursor exits from and enters onto.",
      localMonitorLabel: "Exit Monitor (This PC)",
      targetMonitorLabel: "Entry Monitor (Peer PC)",
      autoPrimary: "Auto (Primary Monitor First)",
      offsetLabel: "Edge Alignment Offset",
      seamlessTitle: "Seamless Edge Switching",
      seamlessDesc: "Glide mouse across the configured monitor edge to control the other PC.",
      delayLabel: "Edge Resistance Delay (prevents accidental crosses)",
      cornerGuardLabel: "Corner Dead-Zone (protects window close buttons)",
      emergencyPrefix: "Emergency Cursor Return:",
      emergencySuffix: "anytime to immediately reclaim your mouse & keyboard locally.",
      mirrorSyncNote:
        "Adjusting display position or target monitor on either OS mirrors immediately to the connected peer app.",
    },
    remote: {
      viewerTitle: "Remote Desktop Viewer",
      viewerEmptyDesc:
        "Connect to your Windows PC or Mac first to stream and control its full desktop screen with low-latency encrypted video.",
      goToDevices: "Go to Devices",
      startStream: "Start Screen Stream",
      stopStream: "Stop Stream",
      fastQuality: "Fast (45%)",
      balancedQuality: "Balanced (75%)",
      ultraQuality: "Ultra (90%)",
      nativeRes: "Native",
      fit: "Fit",
      actual: "1:1",
      fullscreen: "Toggle Fullscreen",
      keyboardActive: "Keyboard Active",
      readyToStream: (name) => `Ready to stream ${name}`,
      readyDesc: "Click “Start Screen Stream” to view and control the remote desktop in real time.",
      startRemoteBtn: "Start Remote Desktop",
      waitingFrame: "Waiting for first encrypted frame…",
    },
    transfers: {
      title: "Clipboard & File Transfer",
      subtitle:
        "Text and images copied on either computer sync automatically. Send any file with SHA-256 verification.",
      directFileTitle: "Direct File Transfer",
      savedTo: "Received files save to",
      sendFiles: "Send Files",
      readyToSend: (name) => `Ready to send files to ${name}`,
      connectToSend: "Connect a device to transfer files at full LAN / USB speed",
      clipboardTitle: "Universal Clipboard Feed",
      clipboardDesc: "Live encrypted text & screenshot sync across macOS and Windows",
      autoSyncOn: "Auto-Sync On",
      clipboardEmpty: "Copy text or an image on either computer to see it appear here.",
      sent: "Sent",
      received: "Received",
      copyAgain: "Copy again",
    },
    settings: {
      title: "Settings & Permissions",
      subtitle:
        "Configure language, OS permissions, Mac ↔ Windows smart keyboard mapping, wired priority, and trusted devices.",
      languageTitle: "Language",
      languageDesc: "Choose the display language for Cross Remote.",
      langAuto: "System Auto",
      langKo: "한국어 (Korean)",
      langEn: "English",
      permissionsTitle: "System Permissions",
      recheck: "Recheck",
      accessibilityTitle: "Accessibility (Mouse & Keyboard Control)",
      screenRecordingTitle: "Screen Recording (Remote Desktop Streaming)",
      granted: "Granted",
      actionRequired: "Action required",
      openSettings: "Open Settings",
      behaviorTitle: "Keyboard, Clipboard & Link Behavior",
      smartKeymapTitle: "Smart macOS ⌘ Command ↔ Windows Ctrl Swap",
      smartKeymapDesc:
        "Automatically map ⌘C / ⌘V / ⌘Z on Mac to Ctrl+C / Ctrl+V / Ctrl+Z on Windows (and vice versa).",
      imeToggleTitle: "Korean/English IME Toggle Key (macOS → Windows)",
      imeToggleDesc:
        "Translate Mac Han/Eng keys into Windows VK_HANGUL (hold Caps Lock ≥0.45s for normal Caps Lock).",
      imeModeAuto: "Auto (Caps Lock · Right ⌘ · Karabiner F13–F20)",
      imeModeCapsLock: "Caps Lock (Short Tap)",
      imeModeRightCmd: "Right Command Tap",
      imeModeLeftCmd: "Left Command Tap",
      imeModeBothCmd: "Both Command + Caps Lock",
      imeModeOff: "Disabled",
      cursorSpeedTitle: "Remote Cursor Speed",
      cursorSpeedDesc: "Pointer speed multiplier when controlling the remote computer (default 0.70×).",
      cursorSpeedDefault: (val) => `Default (${val}×)`,
      preferWiredTitle: "Prioritize Wired Connections (USB-C / Thunderbolt / Ethernet)",
      preferWiredDesc: "Automatically choose direct wired routes over Wi-Fi whenever a cable is plugged in.",
      clipboardSyncTitle: "Universal Clipboard Synchronization",
      clipboardSyncDesc: "Automatically sync copied text and images between connected computers.",
      autoReconnectTitle: "Auto-Reconnect Trusted Devices",
      autoReconnectDesc: "Reconnect seamlessly without prompts whenever a previously paired device comes online.",
      identityTitle: "Device Identity & Cross-Network P2P",
      deviceNameLabel: "Device Display Name",
      relayServerLabel: "Legacy TCP Relay Server (host:port)",
      p2pEnabledTitle: "Cross-Network Global P2P (Auto NAT Traversal)",
      p2pEnabledDesc: "Enable 1-click encrypted QUIC P2P connections across different networks without port forwarding.",
      p2pRelayUrlLabel: "Custom P2P Relay URL (optional, HTTPS)",
      p2pRelayUrlPlaceholder: "Leave empty to use built-in free global relays (e.g. https://relay.example.com)",
      saved: "Saved!",
      saveChanges: "Save Changes",
      trustedTitle: (n) => `Trusted Devices (${n})`,
      trustedEmpty: "No trusted devices yet. Pair with a computer once to enable instant zero-click connections.",
      removeTrust: "Remove trust",
      updateTitle: "Automatic Software Updates",
      updateDesc: "Checks GitHub Releases and installs verified updates with one click.",
      currentVersion: "Current version",
      autoCheckUpdatesTitle: "Automatically check for updates on launch",
      autoCheckUpdatesDesc: "Shows a banner whenever a newer version of Cross Remote is available.",
      checkNowBtn: "Check for Updates",
      checking: "Checking…",
      upToDate: "You are on the latest version.",
      newVersionReady: (v) => `Version v${v} is ready to install!`,
      installUpdateBtn: "Download & Install Update",
      updatingBanner: (v) => `Cross Remote v${v} is available`,
      laterBtn: "Later",
      stageDownloading: "Downloading",
      stageVerifying: "Verifying SHA-256 integrity…",
      stageInstalling: "Installing update…",
      stageRestarting: "Restarting Cross Remote…",
      startupTrayTitle: "Background Tray, Autostart & Hotkeys",
      minimizeToTrayTitle: "Hide to Menu Bar / Tray on Window Close",
      minimizeToTrayDesc: "Keep Cross Remote running seamlessly in the background when you close the window.",
      showTrayIconTitle: "Show Menu Bar / System Tray Icon",
      showTrayIconDesc: "Turn off to hide the menu bar icon (closing the window quits the app when hidden).",
      showTrayTrafficTitle: "Menu Bar Traffic Monitor",
      showTrayTrafficDesc: "Display live upload/download throughput (↑/↓) and session total in the tray menu and macOS menu bar.",
      launchAtLoginTitle: "Launch at Login (Start Minimized)",
      launchAtLoginDesc: "Automatically start quietly in the background when you sign in.",
      globalShortcutsTitle: "Enable Global Hotkeys",
      globalShortcutsDesc: "Use ⌘+⌥+S / Ctrl+Alt+S (switch cursor) and ⌘+⌥+L / Ctrl+Alt+L (lock screen).",
      replayTutorialBtn: "Replay Welcome Tutorial",
    },
    onboarding: {
      skip: "Skip",
      prev: "Back",
      next: "Next",
      getStarted: "Get Started",
      step1Title: "Welcome to Cross Remote",
      step1Subtitle: "Use your Mac and Windows PC together as one seamless workspace.",
      step1Bullets: [
        "Glide a single mouse & keyboard smoothly across screen edges",
        "Low-latency encrypted Remote Desktop on LAN or from anywhere",
        "Instant text/image clipboard sync & drag-and-drop file transfer",
      ],
      step2Title: "Zero-Friction Wired & Wireless Connection",
      step2Subtitle: "Nearby Macs and Windows PCs appear automatically with zero setup.",
      step2Bullets: [
        "USB-C, Thunderbolt, and Ethernet links automatically take priority over Wi-Fi",
        "One-time 6-digit security PIN with X25519 + ChaCha20-Poly1305 E2EE",
        "Connected PCs save to My Devices for one-click & automatic reconnection",
      ],
      step3Title: "Multi-Monitor Layout & Essential Shortcuts",
      step3Subtitle: "Pick exactly which primary or sub monitor bridges across your desk.",
      step3Bullets: [
        "Changing display side or target monitor mirrors live on the connected peer",
        "Instant cursor switch: ⌘+⌥+S (Mac) / Ctrl+Alt+S (Win) · Lock screen: +L",
        "Triple-tap Esc anytime to immediately reclaim your local cursor",
      ],
      step4Title: "High-Speed Remote Desktop & Permissions",
      step4Subtitle: "SIMD-accelerated binary streaming and silent in-app updates built in.",
      step4ReadyHint: "You're all set! Open Cross Remote on your other PC to connect.",
    },
    diagnostics: {
      title: "Health & Diagnostics",
      subtitle: "Inspect live connection metrics, frame backpressure, ports, permissions, and recent logs.",
      refresh: "Refresh",
      copyReport: "Copy Diagnostic Report",
      copied: "Copied!",
      uptime: "Uptime",
      tcpListener: "Control Listener",
      healthy: "Healthy",
      portError: "Bind Error",
      inputsSentRecv: "Input Events (Sent / Recv)",
      videoSentDropped: "Video Frames (Sent / Dropped)",
      autoRecovery: "Auto Reconnects",
      wiredUpgrades: "Wired Auto-Upgrades",
      recentLogs: "Recent Engine Logs",
      noLogs: "No diagnostic events recorded yet.",
      networkInterfaces: "Detected Network Interfaces",
    },
    dragDrop: {
      title: "Drop Files Anywhere to Send",
      subtitleConnected: (name) => `Instantly transfers via E2EE to ${name}`,
      subtitleDisconnected: "Connect to a device first to send dropped files",
    },
    toasts: {
      wired_upgraded: (d) => `Auto-upgraded ${d ?? "peer"} to wired connection`,
      p2p_upgraded: (d) => `Upgraded ${d ?? "peer"} to direct P2P QUIC`,
      reconnected: (d) => `Automatically reconnected to ${d ?? "peer"}`,
      connection_lost: "Connection dropped — cursor reclaimed locally. Reconnecting…",
      cursor_reclaimed: "Cursor reclaimed locally via emergency hotkey",
      cursor_local: "Switched cursor back to this computer",
      cursor_remote: (d) => `Switched cursor to ${d ?? "remote computer"}`,
      screen_locked: "Cursor locked to current screen",
      screen_unlocked: "Screen lock disabled",
      file_received: (d) => `File received: ${d ?? ""}`,
      file_dropped: (n) => `Started sending ${n} file(s)`,
    },
    pairing: {
      pairNewTitle: "Pair New Device",
      verifyCodeLabel: "Verify 6-Digit Security Code",
      confirmCodeHint: (name) => `Confirm this matches the code shown on ${name}.`,
      decline: "Decline",
      trustAndPair: "Trust & Pair",
      waitingApproval: "Waiting for Approval",
      acceptOnPeer: (name) => `Accept on ${name}`,
      securityPin: "Security PIN",
      trustedAutoHint: "Once trusted, future connections happen automatically.",
    },
  },
};

export function useTranslations(pref?: LanguagePref): { t: Translations; lang: ResolvedLang } {
  const lang = resolveLanguage(pref);
  return { t: DICT[lang], lang };
}
