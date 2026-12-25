package app.tailpilot

/** 위젯의 리시버가 받은 브로드캐스트의 종류. */
internal enum class WidgetEvent {
  /** 새로 고침 단추가 눌렸다. */
  REFRESH,

  /** 위젯의 버튼으로 Tailscale 앱에 연결을 요청했다. VPN 이 켜지는지 지켜본다. */
  TAILSCALE_REQUESTED,

  /** 이 앱에 쓸 수 있는 VPN 이 켜졌다. 시스템에 걸어 둔 알림이거나, 「연결」 뒤에 지켜보던 쪽이 보낸 것이다. */
  VPN_UP,

  /** 시스템이 보낸 것(갱신, 놓임, 지워짐 등). 틀(`AppWidgetProvider`)이 처리한다. */
  SYSTEM,
}

/**
 * 위젯이 쓰는 인텐트의 이름과 성질(docs/ARCHITECTURE.md 8절의 「홈 화면 위젯」). 화면을 건드리지 않는 계산만 둔다.
 *
 * 리시버는 다른 앱에 내보내지 않으므로 이 브로드캐스트를 보낼 수 있는 것은 이 앱(위젯의 단추에 걸어 둔 것,
 * 시스템에 걸어 둔 VPN 알림)과 시스템뿐이다. 그래도 동작 이름만 보고, 실려 온 값은 읽지 않는다.
 * 받을 수 있는 일은 새로 고침뿐이다.
 */
internal object WidgetActions {
  const val ACTION_REFRESH = "app.tailpilot.action.WIDGET_REFRESH"
  const val ACTION_TAILSCALE_REQUESTED = "app.tailpilot.action.WIDGET_TAILSCALE_REQUESTED"

  /**
   * VPN 이 켜졌다는 알림. 새로 고침 단추의 것과 동작을 달리한다. 시스템은 걸어 둔 알림을 인텐트가 같은지로 가리고,
   * 되풀이된 알림을 버리는 규칙([WidgetVpnRules.onVpnUp])이 사용자가 누른 새로 고침에는 닿지 않아야 한다.
   */
  const val ACTION_VPN_UP = "app.tailpilot.action.WIDGET_VPN_UP"

  /** 줄을 눌렀을 때 화면이 받는 동작. 앱 바로 가기와 같아서 화면은 둘을 가리지 않는다. */
  const val ROW_ACTION = QuickShortcuts.ACTION_CONNECT

  // android.app.PendingIntent 의 값. 여기서는 Android 의 클래스를 쓰지 않는다(단위 테스트에서 돌리려는 것이다).
  private const val FLAG_UPDATE_CURRENT = 1 shl 27
  private const val FLAG_IMMUTABLE = 1 shl 26
  private const val FLAG_MUTABLE = 1 shl 25

  /** `FLAG_MUTABLE` 이 생긴 Android 12. 그 전에는 따로 적지 않으면 바꿀 수 있는 것이다. */
  private const val MUTABLE_FLAG_SDK = 31

  fun eventOf(action: String?): WidgetEvent =
    when (action) {
      ACTION_REFRESH -> WidgetEvent.REFRESH
      ACTION_TAILSCALE_REQUESTED -> WidgetEvent.TAILSCALE_REQUESTED
      ACTION_VPN_UP -> WidgetEvent.VPN_UP
      else -> WidgetEvent.SYSTEM
    }

  /**
   * 위젯에 거는 `PendingIntent` 의 표시. 내용이 정해진 것은 누구도 바꾸지 못하게 한다.
   * [isFilledIn] 은 목록의 줄이 같이 쓰는 틀 하나뿐이다. 런처가 누른 줄의 장치 id 를 채워 넣어야 해서 열어 둔다.
   * 받는 화면과 동작은 틀에 적혀 있어 채워 넣는 쪽이 바꿀 수 없고, 채워진 id 는 셸이 아는 장치인지 다시 확인한다.
   */
  fun pendingFlags(sdkInt: Int, isFilledIn: Boolean): Int =
    when {
      !isFilledIn -> FLAG_UPDATE_CURRENT or FLAG_IMMUTABLE
      sdkInt >= MUTABLE_FLAG_SDK -> FLAG_UPDATE_CURRENT or FLAG_MUTABLE
      else -> FLAG_UPDATE_CURRENT
    }

  /** 줄 하나가 틀에 채워 넣는 값: 연결할 장치의 id 하나뿐이다. 접속 코드 같은 것은 싣지 않는다. */
  fun rowExtra(row: WidgetRow): Pair<String, String> = QuickShortcuts.EXTRA_DEVICE_ID to row.deviceId
}
