package app.tailpilot

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class WidgetActionsTest {
  @Test
  fun theWidgetsOwnBroadcastsAreToldApartFromTheSystemOnes() {
    assertEquals(WidgetEvent.REFRESH, WidgetActions.eventOf(WidgetActions.ACTION_REFRESH))
    assertEquals(WidgetEvent.TAILSCALE_REQUESTED, WidgetActions.eventOf(WidgetActions.ACTION_TAILSCALE_REQUESTED))
    assertEquals(WidgetEvent.VPN_UP, WidgetActions.eventOf(WidgetActions.ACTION_VPN_UP))
    // 시스템이 보내는 것(갱신, 놓임, 지워짐)은 틀(AppWidgetProvider)이 처리한다.
    assertEquals(WidgetEvent.SYSTEM, WidgetActions.eventOf("android.appwidget.action.APPWIDGET_UPDATE"))
    assertEquals(WidgetEvent.SYSTEM, WidgetActions.eventOf("android.appwidget.action.APPWIDGET_DELETED"))
    assertEquals(WidgetEvent.SYSTEM, WidgetActions.eventOf(null))
    // 모르는 동작이 새로 고침이나 연결 요청으로 읽히는 일은 없다. 대소문자까지 같아야 한다.
    assertEquals(WidgetEvent.SYSTEM, WidgetActions.eventOf(QuickShortcuts.ACTION_CONNECT))
    assertEquals(WidgetEvent.SYSTEM, WidgetActions.eventOf(WidgetActions.ACTION_REFRESH.lowercase()))
  }

  @Test
  fun theActionNamesBelongToThisApp() {
    assertTrue(WidgetActions.ACTION_REFRESH.startsWith("app.tailpilot."))
    assertTrue(WidgetActions.ACTION_TAILSCALE_REQUESTED.startsWith("app.tailpilot."))
    assertTrue(WidgetActions.ACTION_VPN_UP.startsWith("app.tailpilot."))
    assertNotEquals(WidgetActions.ACTION_REFRESH, WidgetActions.ACTION_TAILSCALE_REQUESTED)
  }

  @Test
  fun theVpnNoticeIsNotTheRefreshButtonsBroadcast() {
    // 시스템은 걸어 둔 알림을 인텐트가 같은지로 가린다. 새로 고침 단추와 같은 인텐트를 쓰면 단추를 누른 것과
    // VPN 이 켜진 것을 가릴 수 없고, 되풀이된 알림을 버리는 규칙이 사용자가 누른 새로 고침까지 버리게 된다.
    val own = listOf(WidgetActions.ACTION_REFRESH, WidgetActions.ACTION_TAILSCALE_REQUESTED, WidgetActions.ACTION_VPN_UP)

    assertEquals(own.size, own.toSet().size)
    assertEquals(WidgetEvent.REFRESH, WidgetActions.eventOf(WidgetActions.ACTION_REFRESH))
  }

  @Test
  fun fixedIntentsAreImmutableOnEveryAndroidVersion() {
    for (sdk in listOf(24, 30, 31, 36)) {
      val flags = WidgetActions.pendingFlags(sdk, isFilledIn = false)
      assertEquals(FLAG_IMMUTABLE, flags and FLAG_IMMUTABLE)
      assertEquals(0, flags and FLAG_MUTABLE)
      assertEquals(FLAG_UPDATE_CURRENT, flags and FLAG_UPDATE_CURRENT)
    }
  }

  @Test
  fun onlyTheRowTemplateStaysOpenToTheRowsDeviceId() {
    // 줄을 누르면 런처가 그 줄의 장치 id 를 채워 넣는다. 그래서 이 하나만 바꿀 수 있게 둔다.
    // Android 12 부터는 그렇게 적어야 하고, 그 전에는 적지 않으면 바꿀 수 있는 것이다.
    for (sdk in listOf(31, 33, 36)) {
      val flags = WidgetActions.pendingFlags(sdk, isFilledIn = true)
      assertEquals(FLAG_MUTABLE, flags and FLAG_MUTABLE)
      assertEquals(0, flags and FLAG_IMMUTABLE)
    }
    for (sdk in listOf(24, 28, 30)) {
      val flags = WidgetActions.pendingFlags(sdk, isFilledIn = true)
      assertEquals(0, flags and (FLAG_MUTABLE or FLAG_IMMUTABLE))
    }
  }

  @Test
  fun aRowAsksForTheSameConnectionAsAnAppShortcut() {
    // 줄을 눌렀을 때 화면이 받는 인텐트는 앱 바로 가기의 것과 같다. 화면은 둘을 가리지 않는다.
    val row = WidgetRow("https://desk.tail1234.ts.net:7443", "Desk")

    assertEquals(QuickShortcuts.ACTION_CONNECT, WidgetActions.ROW_ACTION)
    assertEquals(QuickShortcuts.EXTRA_DEVICE_ID to row.deviceId, WidgetActions.rowExtra(row))
    assertEquals(row.deviceId, QuickShortcuts.requestedDevice(WidgetActions.ROW_ACTION, WidgetActions.rowExtra(row).second, isFromHistory = false))
  }

  private companion object {
    // android.app.PendingIntent 의 값.
    const val FLAG_UPDATE_CURRENT = 1 shl 27
    const val FLAG_IMMUTABLE = 1 shl 26
    const val FLAG_MUTABLE = 1 shl 25
  }
}
