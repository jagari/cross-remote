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
    preferWiredTitle: string;
    preferWiredDesc: string;
    clipboardSyncTitle: string;
    clipboardSyncDesc: string;
    autoReconnectTitle: string;
    autoReconnectDesc: string;
    identityTitle: string;
    deviceNameLabel: string;
    relayServerLabel: string;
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
      permissionsNeededDesc: "손쉬운 사용 및 화면 기록 권한을 허용해 주세요.",
      standby: "대기 중",
      listeningNearby: "주변 기기 탐색 중",
    },
    transport: {
      usb_direct: "USB / Thunderbolt 직결",
      ethernet: "유선 이더넷",
      wifi: "Wi-Fi 무선",
      vpn: "VPN / 메시 네트워크",
      relay: "클라우드 릴레이 (E2EE)",
      unknown: "로컬 네트워크",
    },
    devices: {
      title: "기기 및 연결",
      subtitle: "유선(USB-C/이더넷) 연결을 무선보다 자동으로 우선 선택하며 종단간 암호화됩니다.",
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
      lookingTitle: "Windows PC 또는 Mac을 찾는 중…",
      lookingDesc:
        "같은 Wi-Fi, 유선 랜, 또는 USB-C / Thunderbolt 케이블로 연결된 다른 PC에서 Cross Remote를 실행하면 자동으로 표시됩니다.",
      connectedOpenRemote: "연결됨 · 원격 화면 열기",
      instantConnect: "즉시 연결",
      pairConnect: "페어링 및 연결",
      trustedTooltip: "신뢰된 기기 — 자동 재연결 지원",
      directTitle: "직접 IP 및 외부 원격 접속",
      directDesc: "LAN/USB IP, Tailscale 주소 또는 릴레이 방 코드로 어디서나 접속하세요.",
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
      savedDevicesSubtitle: "연결한 기기가 자동 저장되며, 유선 → Wi-Fi → 릴레이 순으로 원클릭 연결됩니다.",
      addDeviceBtn: "기기 추가",
      savedDevicesEmpty: "저장된 기기가 없습니다. 주변 기기를 연결하거나 “기기 추가”로 IP/릴레이를 미리 저장해 두세요.",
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
    },
    layout: {
      title: "유니버설 디스플레이 배치",
      subtitle:
        "멀티 모니터 중 연결할 모니터와 방향을 지정하세요. 한쪽에서 바꾸면 상대 PC에도 자동으로 반영됩니다.",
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
        "상대 PC가 멀티 모니터일 때 주 모니터와 서브 모니터 중 어느 화면으로 자연스럽게 이어질지 선택할 수 있습니다.",
      localMonitorLabel: "내 컴퓨터 출발 모니터",
      targetMonitorLabel: "상대 컴퓨터 진입 모니터",
      autoPrimary: "자동 (주 모니터 우선)",
      offsetLabel: "경계 높이/위치 미세 오프셋",
      seamlessTitle: "화면 경계 자동 전환 (Universal Control)",
      seamlessDesc: "지정한 모니터 경계로 마우스를 밀면 상대 PC로 부드럽게 넘어갑니다.",
      delayLabel: "경계 저항 지연 (실수로 넘어감 방지)",
      cornerGuardLabel: "모서리 보호 영역 (창 닫기 버튼 보호)",
      emergencyPrefix: "긴급 커서 복귀:",
      emergencySuffix: "를 언제든 누르면 마우스와 키보드 제어권을 즉시 이 컴퓨터로 되찾아옵니다.",
      mirrorSyncNote:
        "Mac 또는 Windows 어느 쪽에서 배치나 연결 모니터를 바꿔도 연결된 상대 앱에 거울 대칭으로 즉시 동기화됩니다.",
    },
    remote: {
      viewerTitle: "원격 데스크톱 뷰어",
      viewerEmptyDesc:
        "먼저 기기 탭에서 Windows PC 또는 Mac에 연결하면 저지연 암호화 원격 화면을 띄워 제어할 수 있습니다.",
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
      readyDesc: "“원격 화면 시작”을 누르면 실시간 화면 스트리밍과 원격 제어가 시작됩니다.",
      startRemoteBtn: "원격 데스크톱 시작",
      waitingFrame: "암호화된 첫 프레임을 기다리는 중…",
    },
    transfers: {
      title: "클립보드 및 파일 전송",
      subtitle:
        "어느 컴퓨터에서든 텍스트·이미지를 복사하면 자동 동기화되며, 파일은 SHA-256 무결성 검증과 함께 고속 전송됩니다.",
      directFileTitle: "직접 파일 전송",
      savedTo: "수신 폴더:",
      sendFiles: "파일 보내기",
      readyToSend: (name) => `${name}으로 파일을 전송할 준비가 되었습니다`,
      connectToSend: "기기를 연결하면 유선/LAN 최대 속도로 파일을 전송할 수 있습니다",
      clipboardTitle: "유니버설 클립보드 기록",
      clipboardDesc: "macOS ↔ Windows 실시간 암호화 텍스트/스크린샷 동기화",
      autoSyncOn: "자동 동기화 켜짐",
      clipboardEmpty: "어느 PC에서든 텍스트나 이미지를 복사하면 여기에 실시간 표시됩니다.",
      sent: "보냄",
      received: "받음",
      copyAgain: "다시 복사",
    },
    settings: {
      title: "설정 및 권한",
      subtitle: "언어, 시스템 권한, Mac ↔ Windows 스마트 키 매핑, 유선 우선 연결 및 신뢰 기기를 관리합니다.",
      languageTitle: "언어 설정 (Language)",
      languageDesc: "앱 인터페이스 표시 언어를 선택합니다.",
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
        "Mac에서 ⌘C / ⌘V / ⌘Z를 누르면 Windows에서 Ctrl+C / Ctrl+V / Ctrl+Z로 자동 입력됩니다.",
      preferWiredTitle: "유선 연결 우선 (USB-C / Thunderbolt / 이더넷)",
      preferWiredDesc: "유선 케이블이 연결되어 있으면 Wi-Fi보다 자동으로 유선 경로를 우선 사용합니다.",
      clipboardSyncTitle: "유니버설 클립보드 자동 동기화",
      clipboardSyncDesc: "연결된 두 컴퓨터 간에 복사한 텍스트와 이미지를 실시간 공유합니다.",
      autoReconnectTitle: "신뢰된 기기 자동 재연결",
      autoReconnectDesc: "한 번 페어링된 기기가 감지되면 클릭 없이 자동으로 다시 연결합니다.",
      identityTitle: "기기 이름 및 릴레이 서버",
      deviceNameLabel: "기기 표시 이름",
      relayServerLabel: "기본 릴레이 서버 주소 (host:port)",
      saved: "저장되었습니다!",
      saveChanges: "변경사항 저장",
      trustedTitle: (n) => `신뢰된 기기 (${n})`,
      trustedEmpty: "아직 신뢰된 기기가 없습니다. 한 번만 페어링하면 다음부터 자동 연결됩니다.",
      removeTrust: "신뢰 해제",
      updateTitle: "소프트웨어 자동 업데이트",
      updateDesc: "GitHub Releases에서 최신 버전을 확인하고 원클릭으로 자동 설치합니다.",
      currentVersion: "현재 버전",
      autoCheckUpdatesTitle: "앱 실행 시 자동으로 업데이트 확인",
      autoCheckUpdatesDesc: "새 버전이 출시되면 상단 배너로 즉시 알려줍니다.",
      checkNowBtn: "업데이트 확인",
      checking: "확인 중…",
      upToDate: "최신 버전을 사용 중입니다.",
      newVersionReady: (v) => `새 버전 v${v}이 출시되었습니다!`,
      installUpdateBtn: "지금 업데이트 및 설치",
      updatingBanner: (v) => `Cross Remote v${v} 새 버전이 있습니다`,
      laterBtn: "나중에",
      stageDownloading: "다운로드 중",
      stageVerifying: "SHA-256 무결성 검증 중…",
      stageInstalling: "업데이트 설치 중…",
      stageRestarting: "앱을 재시작하는 중…",
      startupTrayTitle: "트레이 상주 · 자동 실행 · 단축키",
      minimizeToTrayTitle: "창 닫기(X) 시 메뉴바/트레이로 숨기기",
      minimizeToTrayDesc: "창을 닫아도 백그라운드에서 연결을 유지합니다.",
      showTrayIconTitle: "메뉴바 / 시스템 트레이 아이콘 표시",
      showTrayIconDesc: "끄면 메뉴바 아이콘을 숨깁니다. (숨김 상태에서는 창 닫기 시 앱이 종료됩니다)",
      showTrayTrafficTitle: "메뉴바 실시간 트래픽 모니터링",
      showTrayTrafficDesc: "메뉴바 확장 메뉴와 상단 표시줄(macOS)에 실시간 송수신 속도(↑/↓)와 누적 데이터량을 표시합니다.",
      launchAtLoginTitle: "OS 로그인 시 자동 실행 (백그라운드 시작)",
      launchAtLoginDesc: "부팅 후 창을 띄우지 않고 트레이에서 조용히 시작합니다.",
      globalShortcutsTitle: "글로벌 단축키 활성화",
      globalShortcutsDesc: "⌘+⌥+S / Ctrl+Alt+S(커서 전환), ⌘+⌥+L / Ctrl+Alt+L(화면 잠금) 사용",
      replayTutorialBtn: "시작 튜토리얼 다시 보기",
    },
    onboarding: {
      skip: "건너뛰기",
      prev: "이전",
      next: "다음",
      getStarted: "시작하기",
      step1Title: "Cross Remote에 오신 것을 환영합니다",
      step1Subtitle: "Mac과 Windows를 하나의 작업 공간처럼 자연스럽게 연결해 보세요.",
      step1Bullets: [
        "하나의 마우스·키보드로 화면 경계를 부드럽게 넘나들기",
        "같은 네트워크는 물론 외부에서도 저지연 암호화 원격 데스크톱",
        "텍스트·스크린샷 자동 클립보드 공유 및 드래그 앤 드롭 파일 전송",
      ],
      step2Title: "케이블만 꽂거나 같은 Wi-Fi면 자동 연결",
      step2Subtitle: "복잡한 설정 없이 주변 Mac·Windows 기기를 자동으로 찾습니다.",
      step2Bullets: [
        "USB-C / Thunderbolt / 유선 이더넷 연결 시 Wi-Fi보다 자동으로 우선 선택",
        "최초 1회 6자리 보안 PIN 확인 (X25519 + ChaCha20-Poly1305 종단간 암호화)",
        "연결한 PC는 ‘내 저장된 기기’에 자동 등록되어 다음부터 원클릭·자동 재연결",
      ],
      step3Title: "멀티 모니터 배치 & 핵심 단축키",
      step3Subtitle: "주 모니터와 서브 모니터 중 연결할 화면을 자유롭게 지정할 수 있습니다.",
      step3Bullets: [
        "한쪽 OS에서 디스플레이 방향·모니터를 바꾸면 상대 앱에 거울 대칭 실시간 동기화",
        "커서 즉시 전환: ⌘+⌥+S (Mac) / Ctrl+Alt+S (Windows) · 화면 잠금: +L",
        "비상 시 언제든 Esc를 빠르게 3번 누르면 즉시 이 컴퓨터로 커서 복귀",
      ],
      step4Title: "초저지연 원격 화면 & 권한 준비",
      step4Subtitle: "고속 바이너리 스트리밍과 자동 업데이트로 항상 쾌적하게 유지됩니다.",
      step4ReadyHint: "준비가 완료되었습니다! 양쪽 PC에서 Cross Remote를 켜고 연결해 보세요.",
    },
    diagnostics: {
      title: "헬스 및 진단",
      subtitle: "실시간 연결 상태, 프레임 백프레셔, 포트/권한 상태 및 최근 이벤트 로그를 확인합니다.",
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
      noLogs: "아직 기록된 이벤트 로그가 없습니다.",
      networkInterfaces: "감지된 네트워크 인터페이스",
    },
    dragDrop: {
      title: "여기에 파일을 놓아 바로 전송",
      subtitleConnected: (name) => `${name}으로 암호화 고속 전송을 시작합니다`,
      subtitleDisconnected: "먼저 기기를 연결한 뒤 파일을 드롭해 주세요",
    },
    toasts: {
      wired_upgraded: (d) => `${d ?? "상대 기기"}와 유선 연결로 자동 승격되었습니다`,
      reconnected: (d) => `${d ?? "상대 기기"}에 자동으로 다시 연결되었습니다`,
      connection_lost: "연결이 끊겨 커서를 복구했습니다. 자동 재연결을 시도합니다…",
      cursor_reclaimed: "긴급 단축키로 커서 제어권을 이 컴퓨터로 복구했습니다",
      cursor_local: "커서를 이 컴퓨터로 전환했습니다",
      cursor_remote: (d) => `커서를 ${d ?? "상대 컴퓨터"}로 전환했습니다`,
      screen_locked: "현재 화면에 커서를 잠갔습니다",
      screen_unlocked: "화면 잠금을 해제했습니다",
      file_received: (d) => `파일 수신 완료: ${d ?? ""}`,
      file_dropped: (n) => `파일 ${n}개 전송을 시작했습니다`,
    },
    pairing: {
      pairNewTitle: "새 기기 페어링 요청",
      verifyCodeLabel: "6자리 보안 코드 확인",
      confirmCodeHint: (name) => `${name} 화면에 표시된 6자리 코드와 일치하는지 확인하세요.`,
      decline: "거절",
      trustAndPair: "신뢰 및 연결",
      waitingApproval: "상대방 승인 대기 중",
      acceptOnPeer: (name) => `${name}에서 연결을 수락해 주세요`,
      securityPin: "보안 PIN 코드",
      trustedAutoHint: "한 번 신뢰 등록되면 다음부터는 코드 확인 없이 자동 연결됩니다.",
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
      listeningNearby: "Listening for nearby devices",
    },
    transport: {
      usb_direct: "USB / Thunderbolt Direct",
      ethernet: "Wired Ethernet",
      wifi: "Wi-Fi",
      vpn: "VPN / Mesh",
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
      preferWiredTitle: "Prioritize Wired Connections (USB-C / Thunderbolt / Ethernet)",
      preferWiredDesc: "Automatically choose direct wired routes over Wi-Fi whenever a cable is plugged in.",
      clipboardSyncTitle: "Universal Clipboard Synchronization",
      clipboardSyncDesc: "Automatically sync copied text and images between connected computers.",
      autoReconnectTitle: "Auto-Reconnect Trusted Devices",
      autoReconnectDesc: "Reconnect seamlessly without prompts whenever a previously paired device comes online.",
      identityTitle: "Device Identity & Relay Server",
      deviceNameLabel: "Device Display Name",
      relayServerLabel: "Default Relay Server (host:port)",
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
