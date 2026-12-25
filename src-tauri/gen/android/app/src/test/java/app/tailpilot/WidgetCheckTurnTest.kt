package app.tailpilot

import java.util.concurrent.atomic.AtomicInteger
import kotlin.concurrent.thread
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * 한 번에 하나만 도는 장치 확인과, 그 사이에 온 「VPN 이 켜졌다」는 알림. 알림이 되풀이돼도 확인은 한 번만 더 돌고,
 * VPN 이 켜진 뒤의 첫 알림은 어느 때에 와도 잃지 않는다.
 */
class WidgetCheckTurnTest {
  private val turn = WidgetCheckTurn()

  private fun vpnUp(nowMillis: Long, placedWidgets: Int = 1): VpnUpStep = turn.onVpnUp(placedWidgets, nowMillis)

  @Test
  fun aProcessThatHasNotCheckedYetChecksOnTheFirstNotice() {
    // 알림은 앱이 떠 있지 않을 때도 온다. 새로 뜬 프로세스는 아는 것이 없다.
    assertFalse(turn.isRunning)
    assertEquals(VpnUpStep.CHECK, vpnUp(nowMillis = 0))
  }

  @Test
  fun afterARebootTheVpnThatComesUpDuringTheFirstCheckGetsOneMoreCheck() {
    // 잠금을 풀 때의 갱신: VPN 이 아직 없는 채로 확인을 시작했다.
    turn.begin(isConnected = false)
    assertTrue(turn.isRunning)

    // 그 확인이 도는 사이에 VPN 이 켜졌다. 알림이 거듭 와도 한 번만 더 확인한다.
    assertEquals(VpnUpStep.CHECK_AFTER, vpnUp(nowMillis = 2_000))
    assertEquals(VpnUpStep.CHECK_AFTER, vpnUp(nowMillis = 2_100))
    assertTrue(turn.end(nowMillis = 6_000))

    // 그 한 번이 Tailscale 을 보고 돌면 더 돌릴 것이 없다.
    assertEquals(VpnUpStep.CHECK, vpnUp(nowMillis = 6_010))
    turn.begin(isConnected = true)
    assertFalse(turn.end(nowMillis = 10_000))
  }

  @Test
  fun aVpnThatComesUpRightAfterACheckEndedIsStillChecked() {
    // 방금 끝난 확인이라도 VPN 없이 시작한 것이면 그 결과에 Tailscale 의 장치가 없다.
    turn.begin(isConnected = false)
    assertFalse(turn.end(nowMillis = 4_000))

    assertEquals(VpnUpStep.CHECK, vpnUp(nowMillis = 4_001))
  }

  @Test
  fun theSecondNoticeOfTheSameVpnIsDropped() {
    // 첫 알림으로 시작한 확인은 켜진 Tailscale 을 보고 돈다.
    assertEquals(VpnUpStep.CHECK, vpnUp(nowMillis = 0))
    turn.begin(isConnected = true)

    // 도는 동안에 온 것도, 끝난 직후에 온 것도 버린다.
    assertEquals(VpnUpStep.IGNORE, vpnUp(nowMillis = 500))
    assertFalse(turn.end(nowMillis = 4_000))
    assertEquals(VpnUpStep.IGNORE, vpnUp(nowMillis = 4_000 + WidgetVpnRules.QUIET_MILLIS))
    // 조용한 시간이 지나면 다시 확인한다.
    assertEquals(VpnUpStep.CHECK, vpnUp(nowMillis = 4_001 + WidgetVpnRules.QUIET_MILLIS))
  }

  @Test
  fun aLaterLookThatSawNoTailscaleMakesTheNextNoticeCount() {
    // 켜진 Tailscale 을 보고 확인했다. 곧이어 다시 보니 끊겨 있었다(확인은 돌지 않았다: 네트워크 없음, 「연결」 누름).
    turn.begin(isConnected = true)
    assertFalse(turn.end(nowMillis = 4_000))
    turn.sawDisconnected()

    // 그 뒤에 켜진 것은 새 일이다. 조용한 시간 안이어도 확인한다.
    assertEquals(VpnUpStep.CHECK, vpnUp(nowMillis = 5_000))
  }

  @Test
  fun aWatchSetAfterTheVpnWentDownMakesTheNextNoticeCount() {
    // 켜진 Tailscale 을 보고 확인했다. 곧이어 앱이 목록을 넘겨 다시 그릴 때는 VPN 이 꺼져 있어서 알림을 걸었다.
    // (그 길은 확인을 시작하지 않는다. 새로 고침이나 갱신과 달리 여기서만 「꺼짐」을 본다.)
    turn.begin(isConnected = true)
    assertFalse(turn.end(nowMillis = 4_000))
    assertTrue(turn.onLook(placedWidgets = 1, vpnVisible = false))

    // 건 뒤에 온 알림은 새로 켜진 VPN 의 첫 알림이다. 조용한 시간 안이어도 버리지 않는다.
    // 버리면 건 것은 이미 쓰였으므로 위젯은 다음 갱신(길게는 30분)까지 「꺼짐」으로 남는다.
    assertEquals(VpnUpStep.CHECK, vpnUp(nowMillis = 5_000))
  }

  @Test
  fun aWatchSetWhileACheckRunsAsksForOneMoreCheck() {
    turn.begin(isConnected = true)
    assertTrue(turn.onLook(placedWidgets = 1, vpnVisible = false))

    assertEquals(VpnUpStep.CHECK_AFTER, vpnUp(nowMillis = 1_000))
    assertTrue(turn.end(nowMillis = 2_000))
  }

  @Test
  fun aLookThatSetsNoWatchKeepsWhatTheLastCheckSaw() {
    turn.begin(isConnected = true)
    assertFalse(turn.end(nowMillis = 4_000))

    // VPN 이 켜져 있거나, 읽지 못했거나, 놓인 위젯이 없으면 걸지 않는다. 걸지 않았으면 새 알림이 올 일도 없다.
    assertFalse(turn.onLook(placedWidgets = 1, vpnVisible = true))
    assertFalse(turn.onLook(placedWidgets = 1, vpnVisible = null))
    assertFalse(turn.onLook(placedWidgets = 0, vpnVisible = false))

    // 같은 VPN 에 거듭 온 알림은 그대로 버린다.
    assertEquals(VpnUpStep.IGNORE, vpnUp(nowMillis = 5_000))
  }

  @Test
  fun aNoticeThatFindsTheCheckAlreadyOverIsRunByTheOneWhoAsked() {
    // 「끝나면 한 번 더」를 적으려는 사이에 확인이 끝나 버리면, 일꾼은 그 표시를 보지 못한다. 부른 쪽이 지금 돌린다.
    turn.begin(isConnected = false)
    assertFalse(turn.end(nowMillis = 1_000))

    assertTrue(turn.askAgain())
    // 같은 요청이 다음 확인 뒤로 넘어가 두 번 돌지는 않는다.
    turn.begin(isConnected = true)
    assertFalse(turn.end(nowMillis = 2_000))
  }

  @Test
  fun anAskDuringACheckIsHandedToItsEndExactlyOnce() {
    turn.begin(isConnected = false)

    assertFalse(turn.askAgain())
    assertFalse(turn.askAgain())
    assertTrue(turn.end(nowMillis = 1_000))

    turn.begin(isConnected = false)
    assertFalse(turn.end(nowMillis = 2_000))
  }

  @Test
  fun withoutAPlacedWidgetNothingIsAskedOfARunningCheck() {
    turn.begin(isConnected = false)

    assertEquals(VpnUpStep.IGNORE, vpnUp(nowMillis = 100, placedWidgets = 0))
    assertFalse(turn.end(nowMillis = 1_000))
  }

  @Test(timeout = RACE_LIMIT_MILLIS)
  fun aNoticeRacingTheEndOfACheckIsPickedUpByExactlyOneSide() {
    // 알림은 화면(UI) 스레드로, 확인의 끝은 일꾼 스레드로 온다. 어느 순서로 엇갈려도 다시 확인하는 쪽은 꼭 하나다.
    // 두 스레드가 같은 판을 같은 순간에 시작하게 맞춰 여러 판을 돌린다. 틈이 아주 좁아서 판이 많아야 걸린다.
    val turns = List(RACES) { WidgetCheckTurn().apply { begin(isConnected = false) } }
    val runsAfterTheCheck = BooleanArray(RACES)
    val steps = arrayOfNulls<VpnUpStep>(RACES)
    val round = AtomicInteger(NOT_STARTED)
    val finished = AtomicInteger(0)
    val racer = { act: (Int) -> Unit ->
      thread {
        for (index in 0 until RACES) {
          while (round.get() < index) Thread.yield()
          act(index)
          finished.incrementAndGet()
        }
      }
    }
    val worker = racer { index -> runsAfterTheCheck[index] = turns[index].end(nowMillis = 1_000) }
    val receiver = racer { index -> steps[index] = turns[index].onVpnUp(placedWidgets = 1, nowMillis = 1_000) }

    for (index in 0 until RACES) {
      round.set(index)
      while (finished.get() < RACERS * (index + 1)) Thread.yield()
    }
    worker.join()
    receiver.join()

    for (index in 0 until RACES) {
      val step = steps[index]
      val runsNow = step == VpnUpStep.CHECK
      assertTrue("round $index: $step, after=${runsAfterTheCheck[index]}", runsNow != runsAfterTheCheck[index])
      assertTrue("round $index: $step", step == VpnUpStep.CHECK || step == VpnUpStep.CHECK_AFTER)
    }
  }

  private companion object {
    const val RACES = 100_000
    const val RACERS = 2
    const val NOT_STARTED = -1

    /** 스레드가 멈춰 서면 끝없이 기다리지 않게 하는 한도. 보통은 1초도 걸리지 않는다. */
    const val RACE_LIMIT_MILLIS = 120_000L
  }
}
