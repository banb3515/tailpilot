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
    "mark_onboarding_seen",
    "open_settings_target",
    // shim 용: Viewer 창을 만들 때 그 창의 호스트 출처에만 허용한다.
    "viewer_report",
    "viewer_clipboard_read",
    "viewer_clipboard_write",
    "viewer_set_fullscreen",
    "viewer_exit",
];

fn main() {
    // shim 은 `include_str!` 로 들어가므로 바뀌면 다시 빌드해야 한다.
    println!("cargo:rerun-if-changed=../shim/viewer-shim.js");
    tauri_build::try_build(
        tauri_build::Attributes::new()
            .app_manifest(tauri_build::AppManifest::new().commands(COMMANDS)),
    )
    .expect("tauri-build 실행 실패");
}
