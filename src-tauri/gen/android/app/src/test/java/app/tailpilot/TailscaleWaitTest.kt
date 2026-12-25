package app.tailpilot

import org.junit.Assert.assertEquals
import org.junit.Test

class TailscaleWaitTest {
  /** 정해 둔 상태를 차례로 돌려주고(마지막 것은 되풀이), 읽은 횟수와 쉰 시간을 적는다. */
  private class Script(private val states: List<TailscaleState>) {
    var reads = 0
    val sleeps = mutableListOf<Long>()

    fun read(): TailscaleState = states[minOf(reads++, states.size - 1)]

    fun sleep(millis: Long) {
      sleeps += millis
    }
  }

  private fun wait(script: Script, attempts: Int = TailscaleWait.ATTEMPTS): TailscaleState =
    TailscaleWait.untilConnected(script::read, script::sleep, attempts)

  @Test
  fun waitingStopsAsSoonAsTheVpnLooksConnected() {
    val script = Script(listOf(TailscaleState.OFF, TailscaleState.OFF, TailscaleState.CONNECTED))

    assertEquals(TailscaleState.CONNECTED, wait(script))
    assertEquals(3, script.reads)
    assertEquals(List(3) { TailscaleWait.INTERVAL_MILLIS }, script.sleeps)
  }

  @Test
  fun waitingGivesUpAfterTheSameFifteenSecondsAsTheLauncher() {
    val script = Script(listOf(TailscaleState.OFF))

    assertEquals(TailscaleState.OFF, wait(script))
    assertEquals(TailscaleWait.ATTEMPTS, script.reads)
    assertEquals(15_000L, script.sleeps.sum())
  }

  @Test
  fun theLastStateSeenIsReturnedWhateverItIs() {
    val script = Script(listOf(TailscaleState.OFF, TailscaleState.UNKNOWN))

    assertEquals(TailscaleState.UNKNOWN, wait(script, attempts = 2))
    assertEquals(TailscaleState.OFF, TailscaleWait.untilConnected({ TailscaleState.OFF }, {}, attempts = 0))
  }
}
