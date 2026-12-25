package app.tailpilot

/**
 * 장치의 OS. 위젯의 타일과 앱 바로 가기가 OS 마다 다른 그림을 고르는 데 쓴다.
 * [wire] 는 셸(Rust 의 `QuickEntry.os`)이 보내고 위젯의 저장소에 적어 두는 이름이다. 모르는 장치는 이름이 없다.
 */
internal enum class DeviceOs(val wire: String?) {
  MACOS("macos"),
  WINDOWS("windows"),
  LINUX("linux"),

  /** 셸이 OS 를 모르거나, 이 빌드가 모르는 이름을 보냈다. 종류를 가리지 않는 그림을 쓴다. */
  UNKNOWN(null);

  companion object {
    fun of(raw: String?): DeviceOs {
      val name = raw?.trim()
      return values().firstOrNull { it.wire != null && it.wire == name } ?: UNKNOWN
    }
  }
}
