package app.tailpilot

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class PipLifecycleTest {
  private val pip = PipLifecycle()

  private fun enter() = pip.onModeChanged(isInPipNow = true, isStarted = true, isResumed = false)

  @Test
  fun enteringIsReportedOnce() {
    assertFalse(pip.isInPip)

    assertEquals(PipChange.ENTERED, enter())
    assertTrue(pip.isInPip)
    // 작은 창의 크기만 바뀌어도 같은 알림이 다시 올 수 있다.
    assertEquals(PipChange.NONE, enter())
  }

  @Test
  fun leavingWithoutHavingEnteredIsNothing() {
    assertEquals(PipChange.NONE, pip.onModeChanged(isInPipNow = false, isStarted = true, isResumed = false))
    assertFalse(pip.onStopped())
  }

  @Test
  fun comingBackToTheFullScreenIsAnExpansion() {
    enter()

    // 작은 창을 눌러 키우면 화면이 보이는 채로 알림이 오고, 곧 앞으로 온다.
    assertEquals(PipChange.EXPANDED, pip.onModeChanged(isInPipNow = false, isStarted = true, isResumed = false))
    assertFalse(pip.isInPip)
    pip.onResumed()

    // 그 뒤에 홈으로 나가 화면이 가려지는 것은 닫힌 것이 아니다.
    assertFalse(pip.onStopped())
  }

  @Test
  fun draggingTheSmallWindowAwayIsAClose() {
    enter()
    // 닫으면 화면이 먼저 가려지고, 그다음에 작은 창이 끝났다는 알림이 온다.
    assertFalse(pip.onStopped())

    assertEquals(PipChange.CLOSED, pip.onModeChanged(isInPipNow = false, isStarted = false, isResumed = false))
    assertFalse(pip.isInPip)
    // 한 번만 알린다.
    assertFalse(pip.onStopped())
    assertEquals(PipChange.NONE, pip.onModeChanged(isInPipNow = false, isStarted = false, isResumed = false))
  }

  @Test
  fun aCloseIsStillNoticedWhenTheTwoNoticesComeInTheOtherOrder() {
    enter()

    // 알림이 먼저 오고 화면이 그 뒤에 가려지는 기기: 앞으로 오지 않은 채 가려지면 닫힌 것이다.
    assertEquals(PipChange.EXPANDED, pip.onModeChanged(isInPipNow = false, isStarted = true, isResumed = false))
    assertTrue(pip.onStopped())
    assertFalse(pip.onStopped())
  }

  @Test
  fun anExpansionNoticedAfterTheScreenCameToTheFrontLeavesNothingPending() {
    enter()

    // 화면이 먼저 앞으로 오고 알림이 그 뒤에 오는 기기: 키운 것으로 끝난 일이다.
    pip.onResumed()
    val change = pip.onModeChanged(isInPipNow = false, isStarted = true, isResumed = true)
    assertEquals(PipChange.EXPANDED, change)

    // 그 뒤에 화면을 끄거나 다른 앱으로 넘어가 화면이 가려지는 것은 작은 창을 치운 것이 아니다.
    // 치운 것으로 보면 보고 있던 원격 화면이 끊긴다.
    assertFalse(pip.onStopped())
  }

  @Test
  fun theScreenTurningOffInASmallWindowIsNotAClose() {
    enter()

    // 화면이 꺼지면 작은 창인 채로 가려진다. 다시 켜면 작은 창이 그대로 있다.
    assertFalse(pip.onStopped())
    assertTrue(pip.isInPip)
    assertEquals(PipChange.NONE, enter())
  }

  @Test
  fun aSecondRoundTripWorksLikeTheFirst() {
    enter()
    pip.onModeChanged(isInPipNow = false, isStarted = true, isResumed = false)
    pip.onResumed()

    assertEquals(PipChange.ENTERED, enter())
    assertEquals(PipChange.CLOSED, pip.onModeChanged(isInPipNow = false, isStarted = false, isResumed = false))
  }
}
