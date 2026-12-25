/// 앱이 제공하는 모든 명령. 여기 적은 이름마다 `allow-<이름>` 권한이 만들어지고,
/// 권한을 받은 창·출처만 그 명령을 부를 수 있다 (`docs/ARCHITECTURE.md` 6·7절, 10~12절).
const COMMANDS: &[&str] = &[
    // 첫 화면용: `capabilities/default.json` 이 main 창의 앱 자체 출처에 허용한다.
    "app_info",
    "get_devices",
    "refresh_devices",
    "add_host",
    "remove_host",
    "rename_host",
    "host_details",
    "open_viewer",
    "close_viewer",
    "list_viewers",
    "open_external",
    // Tailscale 상태와 연결 (10절)
    "tailscale_status",
    "tailscale_connect",
    "tailscale_switch_account",
    "tailscale_open_app",
    // 이 기기의 TailRemote 호스트 (11절)
    "local_host_status",
    "local_host_start",
    "local_host_open",
    // 권한과 설정 안내 (12절)
    "get_setup_status",
    "set_lan_discovery",
    "set_viewer_window",
    "set_picture_in_picture",
    "set_swap_ctrl_cmd",
    "set_input_source_key",
    "mark_onboarding_seen",
    "open_settings_target",
    // Android 의 홈 화면 위젯 놓기 (12절)
    "home_widget_status",
    "add_home_widget",
    // shim 용: Viewer 창을 만들 때 그 창의 호스트 출처에만 허용한다.
    "viewer_report",
    "viewer_clipboard_read",
    "viewer_clipboard_write",
    "viewer_set_fullscreen",
    "viewer_exit",
];

/// cargo 가 빌드 스크립트에 알려 주는 대상 OS. 빌드 스크립트는 빌드하는 컴퓨터에서 돌므로
/// `cfg!(target_os)` 로는 대상을 알 수 없다.
const TARGET_OS_VAR: &str = "CARGO_CFG_TARGET_OS";

/// Android 에서 네이티브 라이브러리의 구획(LOAD)을 16 KB 에 맞춰 정렬하게 하는 링커 인자.
///
/// Android 15 부터 메모리 페이지가 16 KB 인 기기가 있고, 그런 기기는 구획이 16 KB 로 정렬된 라이브러리를
/// 요구한다. NDK 27 의 링커는 따로 말하지 않으면 4 KB 로 맞춘다(이 인자 없이 만든 라이브러리에서
/// `llvm-readelf -lW` 로 `0x1000` 을 확인했다). 16 KB 로 맞춘 라이브러리는 4 KB 기기에서도 그대로 돈다.
const ANDROID_PAGE_ALIGNMENT_ARG: &str = "-Wl,-z,max-page-size=16384";

fn main() {
    // shim 은 `include_str!` 로 들어가므로 바뀌면 다시 빌드해야 한다.
    println!("cargo:rerun-if-changed=../shim/viewer-shim.js");
    println!("cargo:rerun-if-changed=../shim/key-remap.js");
    println!("cargo:rerun-if-changed=../shim/fullscreen-shortcut.js");
    // 링커 인자는 Android 로 빌드할 때만 낸다. 다른 OS 의 링커는 이 인자를 모른다.
    if std::env::var(TARGET_OS_VAR).as_deref() == Ok("android") {
        println!("cargo:rustc-link-arg={ANDROID_PAGE_ALIGNMENT_ARG}");
    }
    tauri_build::try_build(
        tauri_build::Attributes::new()
            .app_manifest(tauri_build::AppManifest::new().commands(COMMANDS)),
    )
    .expect("tauri-build 실행 실패");
}
