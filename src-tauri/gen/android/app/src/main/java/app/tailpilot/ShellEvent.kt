package app.tailpilot

/**
 * 화면(액티비티)에서 생겨 셸(Rust)로 가는 일. `TailscalePlugin` 이 JSON 으로 바꿔 보내고,
 * Rust 의 `android_bridge.rs` 가 받는다.
 */
internal sealed class ShellEvent {
  /** 앱 바로 가기로 온 연결 요청. 장치 id 는 믿지 않는 입력이라 셸이 아는 장치인지 확인한다. */
  data class Connect(val deviceId: String) : ShellEvent()

  /** 원격 화면을 담은 작은 창(PIP)을 사용자가 치웠다. 셸이 목록 화면으로 되돌려 원격 화면을 끝낸다. */
  object PipClosed : ShellEvent()
}
