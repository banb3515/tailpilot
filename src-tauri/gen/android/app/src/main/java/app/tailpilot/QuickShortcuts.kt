package app.tailpilot

/** 셸이 알려 준, 바로 연결할 수 있는 장치 하나. [os] 는 그림을 고르는 데만 쓴다. */
internal data class QuickEntry(val id: String, val label: String, val os: DeviceOs = DeviceOs.UNKNOWN)

/** 런처에 올릴 앱 바로 가기 하나. 바로 가기의 이름표(id)로도 [deviceId] 를 쓴다. */
internal data class ShortcutSpec(
  val deviceId: String,
  val shortLabel: String,
  val longLabel: String,
  val rank: Int,
  val os: DeviceOs = DeviceOs.UNKNOWN,
)

/**
 * 앱 아이콘을 길게 눌렀을 때 뜨는 바로 가기(docs/ARCHITECTURE.md 8절의 「앱 바로 가기」, 목록은 15절)의 목록과 인텐트를 정하는 규칙.
 * 화면을 건드리지 않는 계산만 둔다.
 */
internal object QuickShortcuts {
  /** 바로 가기의 인텐트가 쓰는 동작 이름과, 연결할 장치 id 를 싣는 칸. */
  const val ACTION_CONNECT = "app.tailpilot.action.CONNECT"
  const val EXTRA_DEVICE_ID = "app.tailpilot.extra.DEVICE_ID"

  /** 올리는 바로 가기의 수. 런처가 보여 주는 것은 보통 넷까지다. */
  const val MAX_SHORTCUTS = 4

  /** 이름의 최대 글자 수. Android 는 짧은 이름 10자, 긴 이름 25자 안팎을 권하고, 넘치면 런처가 자른다. */
  const val SHORT_LABEL_MAX = 25
  const val LONG_LABEL_MAX = 40

  /** 장치 id(출처) 로 받는 글의 상한. 호스트 이름은 253자를 넘지 않는다. */
  const val MAX_DEVICE_ID_CHARS = 300

  private const val ELLIPSIS = "…"
  private val WEB_SCHEMES = listOf("http://", "https://")

  /** 장치 목록을 받은 순서대로 [limit] 개(많아야 [MAX_SHORTCUTS])까지 바로 가기로 바꾼다. */
  fun plan(entries: List<QuickEntry>, limit: Int = MAX_SHORTCUTS): List<ShortcutSpec> =
    usable(entries)
      .take(limit.coerceIn(0, MAX_SHORTCUTS))
      .mapIndexed { rank, entry ->
        ShortcutSpec(entry.id, cut(entry.label, SHORT_LABEL_MAX), cut(entry.label, LONG_LABEL_MAX), rank, entry.os)
      }

  /**
   * 받은 목록에서 쓸 수 있는 것만 받은 순서대로 남긴다. 주소가 웹 주소 모양이고 이름에 글자가 있어야 하고,
   * 같은 장치는 처음 것만 둔다. 주소와 이름의 앞뒤 빈칸은 뗀다. 앱 바로 가기와 홈 화면 위젯이 같이 쓴다.
   */
  fun usable(entries: List<QuickEntry>): List<QuickEntry> =
    entries
      .mapNotNull { entry ->
        val deviceId = usableDeviceId(entry.id) ?: return@mapNotNull null
        val label = entry.label.trim().takeIf(String::isNotEmpty) ?: return@mapNotNull null
        QuickEntry(deviceId, label, entry.os)
      }
      .distinctBy(QuickEntry::id)

  /**
   * 화면이 받은 인텐트가 바로 가기(또는 홈 화면 위젯의 줄)의 연결 요청이면 그 장치 id 를, 아니면 `null` 을 돌려준다.
   *
   * 화면은 다른 앱에도 열려 있어서(런처가 띄워야 한다) 어느 앱이든 이 인텐트를 보낼 수 있다. 여기서는 모양만
   * 보고, 아는 장치인지는 셸이 다시 확인한다. [isFromHistory] 는 최근 앱 목록에서 다시 열 때 시스템이 처음의
   * 인텐트를 그대로 다시 준 경우다. 그때 또 연결하지 않는다.
   */
  fun requestedDevice(action: String?, deviceId: String?, isFromHistory: Boolean): String? {
    if (action != ACTION_CONNECT || isFromHistory) return null
    return usableDeviceId(deviceId)
  }

  private fun usableDeviceId(raw: String?): String? {
    val id = raw?.trim().orEmpty()
    val isWebAddress = WEB_SCHEMES.any { id.startsWith(it) }
    return id.takeIf { isWebAddress && it.length <= MAX_DEVICE_ID_CHARS }
  }

  /** [max] 글자(코드 포인트)까지만 남기고, 잘랐으면 끝을 줄임표로 바꾼다. */
  fun cut(text: String, max: Int): String {
    if (text.codePointCount(0, text.length) <= max) return text
    val end = text.offsetByCodePoints(0, max - ELLIPSIS.length)
    return text.substring(0, end).trimEnd() + ELLIPSIS
  }
}
