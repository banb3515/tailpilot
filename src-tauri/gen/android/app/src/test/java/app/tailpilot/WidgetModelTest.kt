package app.tailpilot

import java.util.TimeZone
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class WidgetModelTest {
  private val desk = WidgetRow("https://desk.tail1234.ts.net:7443", "Desk")
  private val seoul: TimeZone = TimeZone.getTimeZone("Asia/Seoul")

  private fun snapshot(rows: List<WidgetRow> = listOf(desk), checkedAt: Long = NOON) =
    WidgetSnapshot(rows, checkedAt)

  @Test
  fun aConnectedTailscaleNeedsNoButton() {
    assertEquals(WidgetHeader(TailscaleState.CONNECTED, action = null), WidgetModels.header(TailscaleState.CONNECTED))
  }

  @Test
  fun aTailscaleThatIsOffOffersToConnect() {
    assertEquals(HeaderAction.CONNECT, WidgetModels.header(TailscaleState.OFF).action)
  }

  @Test
  fun aMissingTailscaleOffersToInstallIt() {
    assertEquals(HeaderAction.INSTALL, WidgetModels.header(TailscaleState.NOT_INSTALLED).action)
  }

  @Test
  fun anUnreadableStateOffersNothing() {
    // 아무것도 모를 때는 버튼을 내지 않는다. 목록 화면과 같다.
    assertNull(WidgetModels.header(TailscaleState.UNKNOWN).action)
  }

  @Test
  fun aListThatWasNeverLoadedInvitesToOpenTheApp() {
    assertEquals(WidgetBody.Notice(WidgetNotice.NEVER_LOADED), WidgetModels.body(TailscaleState.CONNECTED, null))
  }

  @Test
  fun aCheckedListWithoutDevicesSaysThereAreNone() {
    val checked = snapshot(rows = emptyList())

    assertEquals(WidgetBody.Notice(WidgetNotice.NO_DEVICES), WidgetModels.body(TailscaleState.CONNECTED, checked))
    assertEquals(WidgetBody.Notice(WidgetNotice.NO_DEVICES), WidgetModels.body(TailscaleState.UNKNOWN, checked))
  }

  @Test
  fun withoutDevicesAnUnusableTailscaleIsTheThingToSay() {
    // 장치가 없는 까닭으로 가장 그럴듯하고, 사용자가 바로 할 수 있는 일이 있다. 목록을 받은 적이 없어도 그렇다.
    for (list in listOf(null, snapshot(rows = emptyList()))) {
      assertEquals(WidgetBody.Notice(WidgetNotice.TAILSCALE_OFF), WidgetModels.body(TailscaleState.OFF, list))
      assertEquals(
        WidgetBody.Notice(WidgetNotice.TAILSCALE_NOT_INSTALLED),
        WidgetModels.body(TailscaleState.NOT_INSTALLED, list),
      )
    }
  }

  @Test
  fun aCheckedListShowsItsDevicesWhateverTailscaleSays() {
    // Tailscale 이 꺼져 있어도 같은 네트워크의 장치에는 연결할 수 있다.
    for (state in TailscaleState.values()) {
      assertEquals(WidgetBody.Devices(listOf(desk)), WidgetModels.body(state, snapshot()))
    }
  }

  @Test
  fun aListIsFreshForALittleLongerThanTheWidgetsOwnPeriod() {
    assertTrue(WidgetModels.isFresh(NOON, nowMillis = NOON))
    assertTrue(WidgetModels.isFresh(NOON, nowMillis = NOON + 39 * MINUTE))
    assertFalse(WidgetModels.isFresh(NOON, nowMillis = NOON + 41 * MINUTE))
    // 시계가 뒤로 갔으면 얼마나 낡았는지 알 수 없다. 새것으로 치지 않는다.
    assertFalse(WidgetModels.isFresh(NOON, nowMillis = NOON - 5 * MINUTE))
    assertTrue(WidgetModels.FRESH_FOR_MILLIS > 30 * MINUTE)
  }

  @Test
  fun theTimeOfTheListIsShownOnlyWhenItIsNotFresh() {
    val fresh = WidgetStored(snapshot(), lastCheckFailed = false)

    assertFalse(WidgetModels.showsStamp(fresh, nowMillis = NOON + 5 * MINUTE))
    assertTrue(WidgetModels.showsStamp(fresh, nowMillis = NOON + 2 * HOUR))
    // 다시 확인하지 못했으면 방금 것이어도 언제의 목록인지 보인다.
    assertTrue(WidgetModels.showsStamp(fresh.copy(lastCheckFailed = true), nowMillis = NOON + 5 * MINUTE))
    // 목록이 없으면 적을 시각도 없다.
    assertFalse(WidgetModels.showsStamp(WidgetStored(null, lastCheckFailed = true), nowMillis = NOON))
  }

  @Test
  fun aListCheckedTodayShowsTheTimeOnly() {
    assertEquals(Stamp.TIME, WidgetModels.stamp(NOON, nowMillis = NOON + 5 * MINUTE, zone = seoul))
    assertEquals(Stamp.TIME, WidgetModels.stamp(NOON, nowMillis = NOON, zone = seoul))
    // 자정 직전까지는 같은 날이다.
    assertEquals(Stamp.TIME, WidgetModels.stamp(NOON, nowMillis = NOON + 11 * HOUR + 59 * MINUTE, zone = seoul))
  }

  @Test
  fun aListFromAnotherDayShowsTheDateInstead() {
    // 시각만으로는 어제의 것인지 알 수 없다. 제목 줄의 자리가 좁아 날짜만 적는다.
    assertEquals(Stamp.DATE, WidgetModels.stamp(NOON, nowMillis = NOON + 12 * HOUR, zone = seoul))
    assertEquals(Stamp.DATE, WidgetModels.stamp(NOON, nowMillis = NOON + 3 * DAY, zone = seoul))
    // 시계가 뒤로 가서 목록이 「내일」의 것이 돼도 날짜를 보인다.
    assertEquals(Stamp.DATE, WidgetModels.stamp(NOON, nowMillis = NOON - 13 * HOUR, zone = seoul))
  }

  @Test
  fun theDayIsTheOneOfTheGivenTimeZone() {
    val utc = TimeZone.getTimeZone("UTC")
    // 서울의 정오는 UTC 로 새벽 3시다. 22시간 뒤는 서울에서는 다음 날이고 UTC 에서는 다음 날 새벽 1시다.
    assertEquals(Stamp.DATE, WidgetModels.stamp(NOON, nowMillis = NOON + 22 * HOUR, zone = seoul))
    assertEquals(Stamp.DATE, WidgetModels.stamp(NOON, nowMillis = NOON + 22 * HOUR, zone = utc))
    assertEquals(Stamp.TIME, WidgetModels.stamp(NOON, nowMillis = NOON + 20 * HOUR, zone = utc))
  }

  @Test
  fun aListThatWasNeverLoadedHasNoStamp() {
    assertEquals(Stamp.NONE, WidgetModels.stamp(null, nowMillis = NOON, zone = seoul))
  }

  @Test
  fun aFinishedCheckReplacesTheListAndClearsTheFailure() {
    val before = WidgetStored(snapshot(), lastCheckFailed = true)
    val reply = WidgetReply.Checked(rows = emptyList(), checkedAtMillis = NOON + MINUTE)

    assertEquals(
      WidgetStored(WidgetSnapshot(emptyList(), NOON + MINUTE), lastCheckFailed = false),
      WidgetModels.afterCheck(before, reply),
    )
  }

  @Test
  fun aCheckThatDidNotFinishKeepsTheOldListAndItsTime() {
    val before = WidgetStored(snapshot(), lastCheckFailed = false)

    for (reply in listOf(WidgetReply.TimedOut, WidgetReply.Failed("store"))) {
      // 빈 목록으로 바꾸면 「연결할 수 있는 장치가 없습니다」를 확인된 사실처럼 보이게 된다.
      assertEquals(WidgetStored(snapshot(), lastCheckFailed = true), WidgetModels.afterCheck(before, reply))
    }
    assertEquals(
      WidgetStored(snapshot = null, lastCheckFailed = true),
      WidgetModels.afterCheck(WidgetStored(snapshot = null, lastCheckFailed = false), WidgetReply.TimedOut),
    )
  }

  @Test
  fun aCheckRunsOnlyWithANetworkAndOneAtATime() {
    assertTrue(WidgetModels.shouldCheck(hasNetwork = true, isChecking = false))
    // 네트워크가 막혀 있을 때(절전, 비행기 모드) 돌리면 모든 장치가 닿지 않는 것으로 나와 목록이 빈다.
    assertFalse(WidgetModels.shouldCheck(hasNetwork = false, isChecking = false))
    assertFalse(WidgetModels.shouldCheck(hasNetwork = true, isChecking = true))
  }

  @Test
  fun theCheckIsGivenLessTimeThanTheSystemAllowsABackgroundReceiver() {
    // 시스템은 60초 안에 끝나지 않는 리시버의 앱을 응답 없음으로 죽인다.
    assertTrue(WidgetModels.CHECK_LIMIT_MILLIS in 5_000L..30_000L)
  }

  @Test
  fun aRefreshTheUserTappedKeepsTheBusyStateOnScreenForAMinimumTime() {
    // 휴대폰에서 확인이 누른 지 0.10~0.19초에 끝났다. 도는 표시가 깜빡이기만 해서 눌렸는지 알 수 없었다.
    assertEquals(600L, WidgetModels.busyHoldMillis(byUser = true, elapsedMillis = 100L))
    assertEquals(510L, WidgetModels.busyHoldMillis(byUser = true, elapsedMillis = 190L))
    assertEquals(WidgetModels.MIN_BUSY_MILLIS, WidgetModels.busyHoldMillis(byUser = true, elapsedMillis = 0L))
    assertEquals(1L, WidgetModels.busyHoldMillis(byUser = true, elapsedMillis = WidgetModels.MIN_BUSY_MILLIS - 1))
  }

  @Test
  fun aCheckThatTookLongerThanTheMinimumIsNotHeldAtAll() {
    for (elapsed in listOf(WidgetModels.MIN_BUSY_MILLIS, 701L, 5_500L, WidgetModels.CHECK_LIMIT_MILLIS, Long.MAX_VALUE)) {
      assertEquals("elapsed $elapsed", 0L, WidgetModels.busyHoldMillis(byUser = true, elapsedMillis = elapsed))
    }
  }

  @Test
  fun aCheckNobodyTappedIsNeverHeldBack() {
    // 위젯의 갱신(놓였을 때, 기기를 켰을 때, 30분마다)과 VPN 이 켜졌다는 알림은 보는 사람이 기다리는 것이 아니다.
    for (elapsed in listOf(0L, 100L, 699L, 700L, 20_000L)) {
      assertEquals("elapsed $elapsed", 0L, WidgetModels.busyHoldMillis(byUser = false, elapsedMillis = elapsed))
    }
  }

  @Test
  fun theHoldNeverMakesAFastCheckSlowerThanTheMinimumNorAClockErrorLonger() {
    for (elapsed in listOf(-1L, -60_000L, Long.MIN_VALUE)) {
      // 시계가 뒤로 간 것처럼 보여도 기다리는 것은 가장 짧은 시간까지다.
      assertEquals("elapsed $elapsed", WidgetModels.MIN_BUSY_MILLIS, WidgetModels.busyHoldMillis(byUser = true, elapsedMillis = elapsed))
    }
    for (elapsed in 0L..2_000L step 50L) {
      val total = elapsed + WidgetModels.busyHoldMillis(byUser = true, elapsedMillis = elapsed)
      assertEquals("elapsed $elapsed", maxOf(elapsed, WidgetModels.MIN_BUSY_MILLIS), total)
    }
    // 확인에 주는 시간에 이것을 다 더해도 시스템이 리시버에게 주는 60초의 절반에 못 미친다.
    assertTrue(WidgetModels.CHECK_LIMIT_MILLIS + WidgetModels.MIN_BUSY_MILLIS < 30_000L)
    assertTrue(WidgetModels.MIN_BUSY_MILLIS in 500L..1_000L)
  }

  @Test
  fun aWidgetTheHomeScreenDrawsAtFullSizeIsLeftAlone() {
    assertEquals(1f, WidgetModels.contentScale(resizeRatio = null, sdkInt = 36), NO_SLACK)
    assertEquals(1f, WidgetModels.contentScale(resizeRatio = 1f, sdkInt = 36), NO_SLACK)
    // 키워 그리는 홈 화면은 본 적이 없다. 그런 값이 와도 줄이지 않는다.
    assertEquals(1f, WidgetModels.contentScale(resizeRatio = 1.3f, sdkInt = 36), NO_SLACK)
  }

  @Test
  fun aWidgetTheHomeScreenShrinksIsDrawnLargerByAsMuch() {
    // Galaxy 의 홈 화면은 칸이 촘촘한 격자에서 다른 앱의 위젯을 줄여 그린다(5칸 격자에서 0.8배).
    // 그만큼 키워 그려야 Galaxy 의 기본 위젯과 글자와 모서리의 크기가 같아진다.
    assertEquals(1.25f, WidgetModels.contentScale(resizeRatio = 0.8f, sdkInt = 36), SLACK)
    assertEquals(1.5f, WidgetModels.contentScale(resizeRatio = 2f / 3f, sdkInt = 31), SLACK)
  }

  @Test
  fun theCompensationStaysWithinBoundsAndIgnoresNonsense() {
    assertEquals(WidgetModels.MAX_CONTENT_SCALE, WidgetModels.contentScale(resizeRatio = 0.1f, sdkInt = 36), NO_SLACK)
    for (nonsense in listOf(0f, -0.8f, Float.NaN, Float.POSITIVE_INFINITY)) {
      assertEquals(1f, WidgetModels.contentScale(resizeRatio = nonsense, sdkInt = 36), NO_SLACK)
    }
  }

  @Test
  fun olderAndroidCannotBeToldToDrawLarger() {
    // 크기를 바꾸는 호출(setScaleX 등)을 위젯에 쓸 수 있게 된 것은 Android 12 부터다.
    // 그 전에 보내면 위젯이 통째로 그려지지 않는다.
    assertEquals(1f, WidgetModels.contentScale(resizeRatio = 0.8f, sdkInt = 30), NO_SLACK)
    assertEquals(1f, WidgetModels.contentScale(resizeRatio = 0.8f, sdkInt = 24), NO_SLACK)
  }

  private companion object {
    const val NO_SLACK = 0f
    const val SLACK = 0.0001f

    /** 2026-12-25 12:00 (서울). */
    const val NOON = 1_798_167_600_000L
    const val MINUTE = 60_000L
    const val HOUR = 60 * MINUTE
    const val DAY = 24 * HOUR
  }
}
