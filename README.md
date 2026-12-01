<div align="center">
  <img src="src-tauri/icons/128x128@2x.png" width="96" height="96" alt="Cross Remote Logo" />

  <h1>Cross Remote</h1>

  <p>
    <strong>Mac과 Windows를 하나의 기기처럼.</strong><br />
    Apple Universal Control 스타일의 심리스 키보드·마우스 공유와<br />
    초저지연 암호화 원격 데스크톱을 하나로 통합한 크로스 플랫폼 브릿지
  </p>

  <p>
    <a href="https://github.com/jagari/cross-remote/releases/latest">
      <img src="https://img.shields.io/github/v/release/jagari/cross-remote?style=for-the-badge&color=2563EB&label=Download" alt="Latest Release" />
    </a>
    <a href="https://github.com/jagari/cross-remote/actions/workflows/build-release.yml">
      <img src="https://img.shields.io/github/actions/workflow/status/jagari/cross-remote/build-release.yml?style=for-the-badge&label=Build" alt="Build Status" />
    </a>
    <img src="https://img.shields.io/badge/Platform-macOS%20%7C%20Windows-111827?style=for-the-badge" alt="Platform" />
    <img src="https://img.shields.io/badge/Built%20with-Rust%20%2B%20Tauri%20v2-F97316?style=for-the-badge" alt="Rust + Tauri v2" />
    <img src="https://img.shields.io/badge/License-MIT-16A34A?style=for-the-badge" alt="MIT License" />
  </p>

  <p>
    <a href="https://github.com/jagari/cross-remote/releases/latest"><strong>⬇️ 최신 버전 다운로드</strong></a>
    &nbsp;·&nbsp;
    <a href="#-핵심-기능">핵심 기능</a>
    &nbsp;·&nbsp;
    <a href="#-빠른-시작">빠른 시작</a>
    &nbsp;·&nbsp;
    <a href="#-단축키">단축키</a>
    &nbsp;·&nbsp;
    <a href="#-아키텍처">아키텍처</a>
  </p>
</div>

---

## ✨ 핵심 기능

<table>
  <tr>
    <td width="50%" valign="top">
      <h3>🖱️ Universal Control 스타일 화면 전환</h3>
      <p>
        화면 경계로 마우스를 밀기만 하면 Mac과 Windows 사이를 자연스럽게 넘나듭니다.
        <strong>멀티 모니터</strong> 환경에서도 주/서브 모니터를 직접 지정할 수 있으며,
        한쪽에서 바꾼 디스플레이 배치는 상대 PC에 <strong>실시간 거울 대칭 동기화</strong>됩니다.
      </p>
    </td>
    <td width="50%" valign="top">
      <h3>🖥️ 초저지연 암호화 원격 데스크톱</h3>
      <p>
        저지연 암호화 화면 스트리밍으로 언제 어디서나 상대 데스크톱을 직접 제어합니다.
        FPS(15/30/60)·화질·해상도 조절, 멀티 모니터 전환, <code>Ctrl+Alt+Del</code> 특수키 전송,
        정지 화면 <strong>5 FPS 자동 절전</strong>을 지원합니다.
      </p>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <h3>⚡ 유선 우선 &amp; 무선 자동 전환</h3>
      <p>
        USB-C / Thunderbolt 직결, 유선 이더넷, Wi-Fi, VPN(Tailscale), 릴레이까지 모든 경로를 자동 탐색합니다.
        유선 케이블을 꽂으면 자동으로 <strong>유선 연결로 핫-업그레이드</strong>되고, 끊기면 무선으로 복구됩니다.
      </p>
    </td>
    <td width="50%" valign="top">
      <h3>🔐 종단간 암호화 (E2EE) &amp; 원클릭 연결</h3>
      <p>
        <strong>X25519 키 교환 + ChaCha20-Poly1305 AEAD</strong> 암호화와 최초 1회 6자리 보안 PIN 확인으로
        모든 입력·클립보드·화면을 안전하게 보호합니다. 한 번 연결한 기기는 <strong>내 기기에 자동 저장</strong>됩니다.
      </p>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <h3>📋 유니버설 클립보드 &amp; 드래그 파일 전송</h3>
      <p>
        텍스트와 스크린샷(PNG)을 양방향으로 실시간 동기화하며,
        앱 창 어디든 파일을 <strong>드래그 앤 드롭</strong>하면 SHA-256 무결성 검증과 함께 고속 전송됩니다.
      </p>
    </td>
    <td width="50%" valign="top">
      <h3>⌨️ 스마트 키매핑 &amp; 상시 백그라운드 구동</h3>
      <p>
        Mac의 <code>⌘C / ⌘V</code>를 Windows의 <code>Ctrl+C / Ctrl+V</code>로 자동 변환합니다.
        메뉴바/트레이 상주, 로그인 시 자동 실행, 한국어/English 전환, <strong>원클릭 자동 업데이트</strong>를 기본 제공합니다.
      </p>
    </td>
  </tr>
</table>

---

## 🚀 빠른 시작

### 1. 다운로드 및 설치
[GitHub Releases](https://github.com/jagari/cross-remote/releases/latest)에서 OS에 맞는 설치 파일을 다운로드하세요.

| 운영체제 | 설치 파일 | 참고 사항 |
| :--- | :--- | :--- |
| **Windows (64-bit)** | `Cross.Remote_*_Windows-x64-setup.exe` 또는 `.msi` | 최초 실행 시 방화벽 **개인 네트워크 허용** 체크 |
| **macOS (Apple Silicon)** | `Cross.Remote_*_macOS-AppleSilicon.dmg` | 앱 내 **설정 → 시스템 권한**에서 손쉬운 사용 · 화면 기록 허용 |
| **macOS (Intel)** | `Cross.Remote_*_macOS-Intel.dmg` | 앱 내 **설정 → 시스템 권한**에서 손쉬운 사용 · 화면 기록 허용 |

> [!TIP]
> **USB-C / Thunderbolt 또는 이더넷 케이블 직결:** 별도 설정 없이 케이블만 연결하면 Link-Local(`169.254.x.x`) 경로를 자동 감지하여 Wi-Fi보다 우선 라우팅합니다 (`< 1 ms` 초저지연).

### 2. 연결하기
1. Mac과 Windows 양쪽에서 **Cross Remote**를 실행합니다.
2. **기기 및 연결** 탭에 자동으로 나타난 상대 PC에서 **페어링 및 연결**을 클릭합니다.
3. 양쪽 화면의 **6자리 보안 PIN**이 일치하는지 확인 후 수락하면 연결 완료! (이후부터는 자동 재연결됩니다.)
4. **디스플레이 배치** 탭에서 모니터 위치(좌/우/상/하)와 연결할 주/서브 모니터를 선택하세요.

---

## ⌨️ 단축키

| 기능 | macOS | Windows |
| :--- | :--- | :--- |
| **커서 즉시 전환 (로컬 ↔ 상대 PC)** | `⌘` + `⌥` + `S` | `Ctrl` + `Alt` + `S` |
| **현재 화면에 커서 잠금 / 해제** | `⌘` + `⌥` + `L` | `Ctrl` + `Alt` + `L` |
| **긴급 커서 복귀** | `⌘` + `⌥` + `Esc` | `Ctrl` + `Alt` + `Esc` |
| **비상 즉시 탈출 (Modifier 무관)** | `Esc` 빠르게 3회 | `Esc` 빠르게 3회 |

---

## 🏗️ 아키텍처

```mermaid
flowchart LR
  subgraph UI["Tauri v2 + React / TypeScript UI"]
    D["기기 탐색 · 내 기기 저장"]
    L["멀티 모니터 배치 & 양방향 동기화"]
    R["원격 데스크톱 뷰어"]
    T["클립보드 · 드래그 파일 전송 · 진단"]
  end

  subgraph Core["cross-remote-core (Rust)"]
    P["X25519 + ChaCha20-Poly1305 E2EE"]
    N["스마트 링크 (USB/LAN > Wi-Fi > VPN > Relay)"]
    LY["멀티 모니터 경계 감지 & 미러 동기화"]
    KM["Mac ⌘ ↔ Windows Ctrl 스마트 키매핑"]
  end

  subgraph Native["cross-remote-native (Rust)"]
    M["macOS: CGEventTap · CGEvent · ScreenCapture"]
    W["Windows: Win32 Hooks · SendInput · GDI BitBlt"]
    CB["저부하 클립보드 브릿지 & 적응형 프레임 인코더"]
  end

  UI <--> Core
  Core <--> Native
```

<details>
<summary><strong>🛠️ 개발자용: 소스에서 직접 빌드 &amp; 릴레이 서버 실행</strong></summary>

### 요구 환경
- **Node.js 20+** & **npm**
- **Rust (stable)** via [rustup](https://rustup.rs)
- **macOS:** Xcode Command Line Tools (`xcode-select --install`)
- **Windows:** Visual Studio Build Tools (C++ workload) & WebView2

### 로컬 실행 및 빌드
```bash
# 의존성 설치
npm install

# 개발 모드 실행
npm run tauri dev

# 프로덕션 설치 파일 빌드
npm run tauri build

# 전체 Rust 유닛 & 통합 테스트 실행
cargo test --workspace
```

### 외부망 원격 접속용 Zero-Knowledge E2EE 릴레이 서버
공인 IP가 있는 VPS에서 경량 릴레이 바이너리를 실행하면 방 코드(`CR-XXXX-XXXX`)로 집 밖에서도 종단간 암호화 접속이 가능합니다.
```bash
CROSS_REMOTE_RELAY_BIND=0.0.0.0:24802 cargo run --release -p cross-remote-relay
```

</details>

---

<div align="center">
  <sub>Made with Rust, Tauri v2, and React · MIT License</sub>
</div>
