package app.tailpilot

import android.net.NetworkCapabilities
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * VPN 이 켜질 때 위젯을 다시 맞추는 규칙. 기기를 다시 켠 뒤에는 위젯의 갱신이 VPN 보다 먼저 와서,
 * 이 알림이 없으면 Tailscale 이 몇 초 뒤에 붙어도 위젯은 다음 갱신(길게는 30분)까지 「꺼짐」으로 남는다.
 */
class WidgetVpnRulesTest {
  private fun step(
    placedWidgets: Int = 1,
    isChecking: Boolean = false,
    checkSawTailscale: Boolean = false,
    sinceCheckMillis: Long? = null,
  ): VpnUpStep = WidgetVpnRules.onVpnUp(placedWidgets, isChecking, checkSawTailscale, sinceCheckMillis)

  @Test
  fun theRequestAsksForAVpnAndDropsOnlyTheConditionThatExcludesOne() {
    // 기본 요청은 「VPN 이 아닌 네트워크」를 요구해서 VPN 에는 맞지 않는다. 그 조건 하나만 빼고 VPN 전송을 요구한다.
    assertEquals(
      VpnWatchRequest(transport = TRANSPORT_VPN, droppedCapability = NET_CAPABILITY_NOT_VPN),
      WidgetVpnRules.REQUEST,
    )
  }

  @Test
  fun theRequestUsesThePlatformsOwnNumbers() {
    // 규칙 쪽은 Android 의 클래스를 쓰지 않으려고 숫자를 따로 적어 두었다. 그 숫자가 플랫폼(컴파일하는 SDK)의
    // 상수와 같은지 본다. 상수는 컴파일할 때 값으로 박히므로 이 테스트도 Android 없이 돈다.
    assertEquals(NetworkCapabilities.TRANSPORT_VPN, WidgetVpnRules.REQUEST.transport)
    assertEquals(NetworkCapabilities.NET_CAPABILITY_NOT_VPN, WidgetVpnRules.REQUEST.droppedCapability)
  }

  @Test
  fun theWatchIsSetOnlyWhileAWidgetIsPlacedAndNoVpnIsUp() {
    assertTrue(WidgetVpnRules.shouldWatch(placedWidgets = 1, vpnVisible = false))
    assertTrue(WidgetVpnRules.shouldWatch(placedWidgets = 3, vpnVisible = false))
    // 놓인 위젯이 없으면 걸지 않는다.
    assertFalse(WidgetVpnRules.shouldWatch(placedWidgets = 0, vpnVisible = false))
    // 켜진 VPN 이 이미 보이면 기다릴 것이 없다. 그때 걸면 시스템이 바로 알림을 보내 헛돈다.
    assertFalse(WidgetVpnRules.shouldWatch(placedWidgets = 1, vpnVisible = true))
  }

  @Test
  fun aVpnStateThatCouldNotBeReadSetsNoWatch() {
    assertFalse(WidgetVpnRules.shouldWatch(placedWidgets = 1, vpnVisible = null))
  }

  @Test
  fun everyDecisionAboutTheWatchHasItsOwnOutcome() {
    assertEquals(VpnWatchOutcome.ARMED, WidgetVpnRules.watchOutcome(placedWidgets = 1, vpnVisible = false))
    assertEquals(VpnWatchOutcome.KEPT_OFF_VPN_UP, WidgetVpnRules.watchOutcome(placedWidgets = 1, vpnVisible = true))
    assertEquals(VpnWatchOutcome.KEPT_OFF_UNREADABLE, WidgetVpnRules.watchOutcome(placedWidgets = 1, vpnVisible = null))
    for (visible in listOf(true, false, null)) {
      assertEquals(VpnWatchOutcome.KEPT_OFF_NO_WIDGET, WidgetVpnRules.watchOutcome(placedWidgets = 0, vpnVisible = visible))
    }
    // 건다고 적는 것은 거는 규칙이 걸라고 할 때뿐이다.
    for (placed in -1..3) {
      for (visible in listOf(true, false, null)) {
        val outcome = WidgetVpnRules.watchOutcome(placed, visible)
        assertEquals("$placed $visible", WidgetVpnRules.shouldWatch(placed, visible), outcome == VpnWatchOutcome.ARMED)
      }
    }
  }

  @Test
  fun theLogLineOfAnOutcomeIsShortAndCarriesNoNameAddressOrNumber() {
    // `adb logcat -s TailPilotWidget` 로 걸렸는지, VPN 이 보여서 걸지 않았는지, 거뒀는지를 가릴 수 있어야 한다.
    val notes = VpnWatchOutcome.values().map { it.note }

    assertEquals(notes.size, notes.toSet().size)
    for (note in notes) {
      assertTrue(note, note.startsWith("vpn watch "))
      assertTrue(note, note.length <= MAX_NOTE_LENGTH)
      // 정해진 글뿐이다. 끼워 넣는 값(장치나 네트워크의 이름, 주소, 번호)이 없다.
      assertTrue(note, note.all { it in 'a'..'z' || it == ' ' || it == ':' })
    }
    assertEquals("vpn watch armed: no vpn visible", VpnWatchOutcome.ARMED.note)
    assertEquals("vpn watch kept off: a vpn is up", VpnWatchOutcome.KEPT_OFF_VPN_UP.note)
    assertEquals("vpn watch removed: last widget gone", VpnWatchOutcome.REMOVED.note)
  }

  @Test
  fun theAppsRepeatedLooksDoNotRepeatTheSameLine() {
    // 앱은 탐색이 끝날 때마다(10초쯤마다) 목록을 넘기고 그때마다 알림을 걸지 본다. 결과가 그대로면 다시 적지 않는다.
    val armed = VpnWatchOutcome.ARMED
    assertTrue(WidgetVpnRules.shouldNote(armed, previous = null, isRepeatedLook = true))
    assertFalse(WidgetVpnRules.shouldNote(armed, previous = armed, isRepeatedLook = true))
    assertTrue(WidgetVpnRules.shouldNote(armed, previous = VpnWatchOutcome.KEPT_OFF_VPN_UP, isRepeatedLook = true))
    assertTrue(WidgetVpnRules.shouldNote(armed, previous = VpnWatchOutcome.REMOVED, isRepeatedLook = true))
    // 위젯의 갱신과 새로 고침은 드물게 온다. 결과가 같아도 그때마다 적어야 그 시각의 일을 알 수 있다.
    for (outcome in VpnWatchOutcome.values()) {
      assertTrue(outcome.name, WidgetVpnRules.shouldNote(outcome, previous = outcome, isRepeatedLook = false))
    }
  }

  @Test
  fun theFirstNoticeAfterTheVpnCameUpIsNeverDropped() {
    // 앞선 확인이 Tailscale 을 보지 못하고 시작했으면(또는 이 프로세스에서 확인한 적이 없으면) 그 결과에는
    // Tailscale 로만 닿는 장치가 빠져 있다. 방금 끝났든 오래됐든 다시 확인한다.
    for (since in listOf(null, 0L, 1L, WidgetVpnRules.QUIET_MILLIS, 3_600_000L)) {
      assertEquals("since=$since", VpnUpStep.CHECK, step(checkSawTailscale = false, sinceCheckMillis = since))
    }
  }

  @Test
  fun aNoticeDuringACheckThatBeganBeforeTheVpnAsksForOneMoreCheck() {
    // 기기를 켠 직후: 잠금을 풀 때의 확인이 도는 사이에 VPN 이 켜졌다. 그 확인은 VPN 없이 시작했다.
    assertEquals(VpnUpStep.CHECK_AFTER, step(isChecking = true, checkSawTailscale = false))
    assertEquals(VpnUpStep.CHECK_AFTER, step(isChecking = true, checkSawTailscale = false, sinceCheckMillis = 0L))
  }

  @Test
  fun aRepeatedNoticeIsDroppedWhileACheckThatSawTailscaleRunsOrHasJustEnded() {
    // 같은 VPN 에 알림이 둘 올 수 있다(시스템의 것과, 위젯의 「연결」 뒤에 지켜보던 쪽의 것).
    assertEquals(VpnUpStep.IGNORE, step(isChecking = true, checkSawTailscale = true))
    for (since in listOf(0L, 1L, WidgetVpnRules.QUIET_MILLIS)) {
      assertEquals("since=$since", VpnUpStep.IGNORE, step(checkSawTailscale = true, sinceCheckMillis = since))
    }
  }

  @Test
  fun onceTheQuietTimeHasPassedANoticeIsCheckedAgain() {
    val late = WidgetVpnRules.QUIET_MILLIS + 1

    assertEquals(VpnUpStep.CHECK, step(checkSawTailscale = true, sinceCheckMillis = late))
    assertEquals(VpnUpStep.CHECK, step(checkSawTailscale = true, sinceCheckMillis = 3_600_000L))
  }

  @Test
  fun aTimeThatCannotBeTrustedNeverDropsANotice() {
    // 끝난 확인이 없거나 시계가 뒤로 갔으면 방금 확인했다고 볼 수 없다.
    assertEquals(VpnUpStep.CHECK, step(checkSawTailscale = true, sinceCheckMillis = null))
    assertEquals(VpnUpStep.CHECK, step(checkSawTailscale = true, sinceCheckMillis = -1L))
  }

  @Test
  fun withoutAPlacedWidgetANoticeDoesNothing() {
    // 마지막 위젯을 지울 때 알림을 거두지만, 이미 떠난 알림이 뒤늦게 올 수 있다. 보여 줄 곳이 없으면 확인하지 않는다.
    assertEquals(VpnUpStep.IGNORE, step(placedWidgets = 0))
    assertEquals(VpnUpStep.IGNORE, step(placedWidgets = 0, isChecking = true))
    assertEquals(VpnUpStep.IGNORE, step(placedWidgets = 0, checkSawTailscale = true, sinceCheckMillis = 3_600_000L))
  }

  @Test
  fun theQuietTimeCoversTheTwoNoticesOfOneVpnAndNoMore() {
    // 「연결」 뒤에 지켜보는 쪽은 VPN 을 0.5초마다 본다. 그 알림은 시스템의 것보다 그만큼 늦을 수 있다.
    assertTrue(WidgetVpnRules.QUIET_MILLIS > TailscaleWait.INTERVAL_MILLIS)
    // 길면 VPN 을 껐다 켠 것까지 같은 일로 본다. 확인 한 번에 주는 시간보다 짧게 둔다.
    assertTrue(WidgetVpnRules.QUIET_MILLIS < WidgetModels.CHECK_LIMIT_MILLIS)
  }

  private companion object {
    // android.net.NetworkCapabilities 의 값.
    const val TRANSPORT_VPN = 4
    const val NET_CAPABILITY_NOT_VPN = 15

    /** 기록 한 줄의 길이. 꼬리표와 같이 한 줄에 읽힌다. */
    const val MAX_NOTE_LENGTH = 48
  }
}
