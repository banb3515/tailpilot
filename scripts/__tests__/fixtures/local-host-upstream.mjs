// 「이 기기의 호스트」 계약 항목(localHost.*, responses.status 의 준비 상태 필드)을 모두 만족하는 가짜 원본.
// 원본 소스를 옮겨 온 것이 아니다. 계약이 찾는 글자만 담아 새로 쓴 가장 작은 파일들이다.
// 키는 원본 체크아웃 기준 상대 경로다.

export const MAC_ACCESS = "macos/Sources/TailRemote/TSAccess.swift";
export const MAC_SERVER = "macos/Sources/TailRemote/Server.swift";
export const MAC_STATUS = "macos/Sources/TailRemote/StatusRoutes.swift";
export const MAC_CLI = "macos/Sources/TailRemote/CLI.swift";
export const MAC_POWER = "macos/Sources/TailRemote/Platform/PlatformPower.swift";
export const MAC_MEDIA = "macos/Sources/TailRemote/Media/MediaEngine.swift";
export const MAC_INFO_PLIST = "macos/Packaging/Info.plist";
export const MAC_BUILD_SH = "macos/build.sh";
export const MAC_RELEASE_SH = "macos/release.sh";
export const MAC_INSTALL_SH = "macos/install.sh";
export const WIN_HOST = "windows/host/Host.cpp";
export const WIN_STATUS = "windows/host/StatusRoutes.cpp";
export const WIN_SERVICE = "windows/host/Service.cpp";
export const WIN_CLI = "windows/host/cli/Cli.cpp";
export const WIN_CLI_SERVICE = "windows/host/cli/CliService.cpp";
export const WIN_INSTALLER = "windows/installer/InstallerCore.cpp";
export const LINUX_STATUS = "linux/src/host/status.c";
export const README_DOC = "README.md";

const lines = (...rows) => `${rows.join("\n")}\n`;

function macosFiles() {
  return {
    [MAC_ACCESS]: lines("enum TSAccess {", "    static let localPort: UInt16 = 17581", "}"),
    [MAC_SERVER]: lines(
      "init(port: UInt16 = TSAccess.localPort) {",
      '    self.listener = TailHTTPServer(host: "127.0.0.1", port: port)',
      "}",
    ),
    [MAC_STATUS]: lines(
      "let status: [String: Any] = [",
      '    "name": deviceName,',
      '    "platform": "macos",',
      '    "networkError": networkError as Any,',
      '    "screenRecording": hasScreenRecording,',
      '    "accessibility": hasAccessibility,',
      '    "connections": sessionCount,',
      "]",
    ),
    [MAC_CLI]: lines(
      "switch command {",
      'case "start":',
      "    code = runStart()",
      "default:",
      '    code = fail("Unknown command.")',
      "}",
      "",
      "func fail(_ message: String) -> Int32 {",
      '    fputs("Error: ", stderr)',
      '    fputs(message + "\\n", stderr)',
      "    return 1",
      "}",
    ),
    [MAC_POWER]: lines(
      "createDisplaySleepAssertion = { assertionID in",
      "    IOPMAssertionCreateWithName(",
      "        kIOPMAssertionTypePreventUserIdleDisplaySleep as CFString,",
      "        IOPMAssertionLevel(kIOPMAssertionLevelOn),",
      '        "Active TailRemote remote desktop session" as CFString,',
      "        &assertionID",
      "    )",
      "}",
      "_ = releaseAssertionOp(displaySleepAssertion)",
    ),
    [MAC_MEDIA]: lines("PlatformPower.setSessionActive(!sessions.isEmpty)"),
    [MAC_INFO_PLIST]: lines(
      '<?xml version="1.0" encoding="UTF-8"?>',
      '<plist version="1.0">',
      "<dict>",
      "    <key>CFBundleIdentifier</key>",
      "    <string>com.reddawn.tailremote</string>",
      "    <key>CFBundleExecutable</key>",
      "    <string>TailRemote</string>",
      "    <key>CFBundleShortVersionString</key>",
      "    <string>2.4.0</string>",
      "</dict>",
      "</plist>",
    ),
    [MAC_BUILD_SH]: lines(
      "#!/bin/bash",
      'app="$PWD/.build/TailRemote.app"',
      'cp Packaging/Info.plist "$app/Contents/Info.plist"',
      'cp "$products/TailRemote" "$app/Contents/MacOS/"',
    ),
    [MAC_RELEASE_SH]: lines(
      "#!/bin/bash",
      'cp -R "$app" "$staging/TailRemote.app"',
      'ln -s /Applications "$staging/Applications"',
    ),
    [MAC_INSTALL_SH]: lines("#!/bin/bash", 'app="$HOME/Applications/TailRemote.app"'),
  };
}

function windowsFiles() {
  return {
    [WIN_HOST]: lines(
      "state.port = test ? 17582 : 17581;",
      'if (!server.bind_to_port("127.0.0.1", state.port)) state.port = -1;',
    ),
    [WIN_STATUS]: lines(
      'payload.set("name", deviceName())',
      '       .set("platform", "windows")',
      '       .set("screenRecording", !outputs.empty())',
      '       .set("accessibility", true);',
      'payload.set("connections", sessionCount)',
      '       .set("networkError", netError);',
    ),
    [WIN_SERVICE]: lines(
      'constexpr wchar_t kServiceName[] = L"TailRemote";',
      "",
      "if (exitCode == 2) {",
      '    return {ServiceStartStatus::Cancelled, "Administrator approval was cancelled while starting the service."};',
      "}",
    ),
    [WIN_CLI]: lines(
      "int fail(const std::string& msg) {",
      '    std::fprintf(stderr, "Error: %s\\n", msg.c_str());',
      "    return 1;",
      "}",
      "",
      "int runCli(const std::string& cmd) {",
      '    if (cmd == "start") return runStart();',
      "    return 0;",
      "}",
    ),
    [WIN_CLI_SERVICE]: lines(
      "int runStart() {",
      "    auto started = ensureServiceRunning(true);",
      "    if (started.status == ServiceStartStatus::Cancelled) {",
      "        return fail(started.error);",
      "    }",
      "    return 0;",
      "}",
    ),
    [WIN_INSTALLER]: lines(
      "if (SUCCEEDED(SHGetKnownFolderPath(FOLDERID_ProgramFiles, 0, nullptr, &pf)) && pf) {",
      '    auto dir = fs::join(pf, L"TailRemote");',
      "}",
      'auto hostExe = fs::join(targetDir, L"TailRemote.exe");',
      'constexpr auto kAppKey = L"Software\\\\TailRemote";',
      'setRegSz(HKEY_LOCAL_MACHINE, kAppKey, L"InstallLocation", targetDir);',
      'setRegSz(HKEY_LOCAL_MACHINE, kAppKey, L"Version", gVersion);',
    ),
  };
}

function otherFiles() {
  return {
    [LINUX_STATUS]: lines(
      'tr_jb_kv_str(&jb, "platform", "linux");',
      'tr_jb_kv_bool(&jb, "screenRecording", display_count > 0);',
      'tr_jb_kv_bool(&jb, "accessibility", true);',
      'tr_jb_kv_uint(&jb, "connections", session_count);',
      'tr_jb_kv_str(&jb, "networkError", host->ts.error);',
    ),
    [README_DOC]: lines("| **Linux** | [`.pkg.tar.zst` & `.deb`](https://github.com/LewisOrton/tailremote/releases/latest) |"),
  };
}

/** 이 기기의 호스트 항목을 모두 만족하는 원본 파일들. 부를 때마다 새 객체를 돌려준다. */
export function localHostUpstreamFiles() {
  return { ...macosFiles(), ...windowsFiles(), ...otherFiles() };
}
