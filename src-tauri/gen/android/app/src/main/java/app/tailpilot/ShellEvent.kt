package app.tailpilot

/**
 * 화면(액티비티)에서 생겨 셸(Rust)로 가는 일. `TailscalePlugin` 이 JSON 으로 바꿔 보내고,
 * Rust 의 `android_bridge.rs` 가 받는다.
 */
internal sealed class ShellEvent {
  /**
   * 셸로 보내는 JSON 의 칸들. `type` 의 값과 칸의 이름은 Rust 쪽(`android_bridge.rs` 의 `ScreenEvent`)과
   * 맞춘 것이다. 셸은 모르는 모양을 읽지 못한 알림으로 버린다.
   */
  abstract val fields: Map<String, String>

  /** 앱 바로 가기로 온 연결 요청. 장치 id 는 믿지 않는 입력이라 셸이 아는 장치인지 확인한다. */
  data class Connect(val deviceId: String) : ShellEvent() {
    override val fields: Map<String, String>
      get() = mapOf(KEY_TYPE to "connect", "deviceId" to deviceId)
  }

  /** 원격 화면을 담은 작은 창(PIP)을 사용자가 치웠다. 셸이 목록 화면으로 되돌려 원격 화면을 끝낸다. */
  object PipClosed : ShellEvent() {
    override val fields = mapOf(KEY_TYPE to "pipClosed")
  }

  /**
   * 연결하는 동안의 가림 화면([OpenCover])에서 사용자가 그만뒀다(뒤로 가기, 「취소」). 셸이 목록 화면으로
   * 되돌리고, 실패한 것으로 적지 않는다. 가림 화면이 너무 오래 올라와 있을 때도 화면이 스스로 보낸다.
   */
  object OpenCancelled : ShellEvent() {
    override val fields = mapOf(KEY_TYPE to "openCancelled")
  }

  private companion object {
    const val KEY_TYPE = "type"
  }
}
