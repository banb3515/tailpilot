package app.tailpilot

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class OpenCoverRuleTest {
  private val down = CoverState()

  private fun after(state: CoverState, vararg events: CoverEvent): CoverState =
    events.fold(state) { current, event -> OpenCoverRule.on(current, event).next }

  private fun raised(from: CoverState = down) = after(from, CoverEvent.Requested(shown = true))

  private fun lowering(from: CoverState = raised()) = after(from, CoverEvent.Requested(shown = false))

  @Test
  fun aShowRequestRaisesTheCoverAndArmsTheFailSafe() {
    val plan = OpenCoverRule.on(down, CoverEvent.Requested(shown = true))

    assertEquals(listOf(CoverEffect.SHOW, CoverEffect.ARM_CANCEL_AGAIN), plan.effects)
    assertEquals(CoverPhase.UP, plan.next.phase)
    assertTrue(OpenCoverRule.covers(plan.next))
  }

  @Test
  fun aShowRequestWhileUpStartsOverForTheNewDevice() {
    // 앞의 장치에서 「취소」를 누른 채로, 셸이 다른 장치를 열며 다시 올렸다.
    val before = after(raised(), CoverEvent.CancelPressed)

    val plan = OpenCoverRule.on(before, CoverEvent.Requested(shown = true))

    // 글을 새 장치의 것으로 바꾸고, 안전장치의 시간을 처음부터 다시 센다.
    assertEquals(listOf(CoverEffect.SHOW, CoverEffect.ARM_CANCEL_AGAIN), plan.effects)
    assertEquals(CoverPhase.UP, plan.next.phase)
    assertFalse(plan.next.isCancelSent)
    // 앞의 열기에 걸어 둔 안전장치가 새 열기를 그만두게 하지 않는다.
    val stale = CoverEvent.FailSafeDue(before.serial, FailSafeStep.CANCEL_AGAIN)
    assertEquals(emptyList<CoverEffect>(), OpenCoverRule.on(plan.next, stale).effects)
  }

  @Test
  fun aShowRequestWhileOnTheWayDownKeepsTheCoverUp() {
    val before = lowering()

    val plan = OpenCoverRule.on(before, CoverEvent.Requested(shown = true))

    assertEquals(listOf(CoverEffect.SHOW, CoverEffect.ARM_CANCEL_AGAIN), plan.effects)
    assertEquals(CoverPhase.UP, plan.next.phase)
    // 내리려고 기다리던 「그려졌다」 알림이 늦게 와도 새로 올린 것을 숨기지 않는다.
    val late = OpenCoverRule.on(plan.next, CoverEvent.PageDrawn(before.serial))
    assertEquals(emptyList<CoverEffect>(), late.effects)
    assertEquals(CoverPhase.UP, late.next.phase)
  }

  @Test
  fun aHideRequestKeepsTheCoverUntilThePageUnderItIsDrawn() {
    val up = raised()

    val asked = OpenCoverRule.on(up, CoverEvent.Requested(shown = false))

    // 바로 숨기지 않는다. 밑의 WebView 가 아직 앞의 문서(엔진의 오류 화면일 수 있다)를 그리고 있을 수 있다.
    assertEquals(listOf(CoverEffect.START_LOWERING), asked.effects)
    assertEquals(CoverPhase.LOWERING, asked.next.phase)
    assertTrue(OpenCoverRule.covers(asked.next))

    val drawn = OpenCoverRule.on(asked.next, CoverEvent.PageDrawn(asked.next.serial))

    assertEquals(listOf(CoverEffect.HIDE), drawn.effects)
    assertEquals(CoverPhase.DOWN, drawn.next.phase)
    assertFalse(OpenCoverRule.covers(drawn.next))
  }

  @Test
  fun aPageThatNeverDrawsIsWaitedForOneSecond() {
    assertEquals(1_000L, OpenCoverRule.PAGE_DRAWN_TIMEOUT_MS)
  }

  @Test
  fun aHideRequestWithNothingUpDoesNothing() {
    val plan = OpenCoverRule.on(down, CoverEvent.Requested(shown = false))

    assertEquals(emptyList<CoverEffect>(), plan.effects)
    assertEquals(down, plan.next)
  }

  @Test
  fun aSecondHideRequestJoinsTheOneInFlight() {
    val before = lowering()

    val plan = OpenCoverRule.on(before, CoverEvent.Requested(shown = false))

    // 기다림을 다시 걸지 않는다. 다시 걸면 그때마다 1초씩 늦어진다.
    assertEquals(emptyList<CoverEffect>(), plan.effects)
    assertEquals(before, plan.next)
  }

  @Test
  fun aDrawnNoticeThatIsNotForThisLoweringIsIgnored() {
    val up = raised()
    val again = lowering(raised(lowering(up)))

    // 내리라는 요청이 없었다.
    assertEquals(emptyList<CoverEffect>(), OpenCoverRule.on(up, CoverEvent.PageDrawn(up.serial)).effects)
    // 앞의 열기 때 건 것이 이제야 왔다.
    assertEquals(emptyList<CoverEffect>(), OpenCoverRule.on(again, CoverEvent.PageDrawn(up.serial)).effects)
    // 이미 내려가 있다.
    assertEquals(emptyList<CoverEffect>(), OpenCoverRule.on(down, CoverEvent.PageDrawn(down.serial)).effects)
  }

  @Test
  fun aRequestIsAnsweredOnceTheCoverIsAttachedOrGone() {
    val up = raised()

    assertTrue(OpenCoverRule.answersNow(shown = true, next = up))
    // 내려 달라는 요청은 가림 화면이 실제로 사라진 뒤에 답한다.
    assertFalse(OpenCoverRule.answersNow(shown = false, next = lowering(up)))
    assertTrue(OpenCoverRule.answersNow(shown = false, next = down))
  }

  @Test
  fun backAndTheCancelButtonTellTheShellOnce() {
    val first = OpenCoverRule.on(raised(), CoverEvent.CancelPressed)

    assertEquals(listOf(CoverEffect.SEND_CANCEL), first.effects)
    assertTrue(first.next.isCancelSent)
    // 가림 화면은 셸이 목록 화면으로 되돌린 뒤에 내려간다. 여기서 스스로 내려가지 않는다.
    assertEquals(CoverPhase.UP, first.next.phase)

    val second = OpenCoverRule.on(first.next, CoverEvent.CancelPressed)

    // 여러 번 눌러도 셸은 목록 화면을 한 번만 다시 부른다.
    assertEquals(emptyList<CoverEffect>(), second.effects)
    assertEquals(first.next, second.next)
  }

  @Test
  fun cancellingStillCountsWhileTheCoverIsOnItsWayDown() {
    // 호스트의 페이지가 막 보고해서 내려가는 참에 눌렀다. 사용자는 그만두려는 것이다.
    val plan = OpenCoverRule.on(lowering(), CoverEvent.CancelPressed)

    assertEquals(listOf(CoverEffect.SEND_CANCEL), plan.effects)
    assertEquals(CoverPhase.LOWERING, plan.next.phase)
  }

  @Test
  fun aPressWithNoCoverUpIsNotACancel() {
    val plan = OpenCoverRule.on(down, CoverEvent.CancelPressed)

    assertEquals(emptyList<CoverEffect>(), plan.effects)
    assertEquals(down, plan.next)
  }

  @Test
  fun backBelongsToTheCoverOnlyWhileItIsOnScreen() {
    assertFalse(OpenCoverRule.covers(down))
    assertTrue(OpenCoverRule.covers(raised()))
    assertTrue(OpenCoverRule.covers(lowering()))
    assertFalse(OpenCoverRule.covers(after(lowering(), CoverEvent.PageDrawn(raised().serial))))
  }

  @Test
  fun theFailSafeAsksTheShellAgainAt25SecondsAndLowersThreeSecondsLater() {
    // 셸은 20초에 포기한다. 그보다 5초 늦게, 셸이 멈춘 것으로 보고 한 번 더 알린다.
    assertEquals(25_000L, OpenCoverRule.delayOf(FailSafeStep.CANCEL_AGAIN))
    assertEquals(3_000L, OpenCoverRule.delayOf(FailSafeStep.FORCE_LOWER))
    // 사용자가 이미 「취소」를 눌렀어도 다시 보낸다. 앞의 것이 듣지 않았다는 뜻이기 때문이다.
    val up = after(raised(), CoverEvent.CancelPressed)

    val asked = OpenCoverRule.on(up, CoverEvent.FailSafeDue(up.serial, FailSafeStep.CANCEL_AGAIN))

    assertEquals(listOf(CoverEffect.SEND_CANCEL, CoverEffect.ARM_FORCE_LOWER), asked.effects)
    assertEquals(CoverPhase.UP, asked.next.phase)

    val forced = OpenCoverRule.on(asked.next, CoverEvent.FailSafeDue(up.serial, FailSafeStep.FORCE_LOWER))

    // 그래도 셸이 내리지 않으면 스스로 내려간다. 가림 화면 밑에 갇히지 않게 하는 마지막 길이다.
    assertEquals(listOf(CoverEffect.HIDE), forced.effects)
    assertEquals(CoverPhase.DOWN, forced.next.phase)
  }

  @Test
  fun theFailSafeLeavesALaterOpenAndALoweringCoverAlone() {
    val first = raised()
    val second = raised(after(lowering(first), CoverEvent.PageDrawn(first.serial)))
    val steps = FailSafeStep.values()

    for (step in steps) {
      // 앞의 열기에 건 것이 다음 열기의 가림 화면에 왔다.
      val stale = OpenCoverRule.on(second, CoverEvent.FailSafeDue(first.serial, step))
      assertEquals("$step", emptyList<CoverEffect>(), stale.effects)
      assertEquals("$step", second, stale.next)
      // 이미 내려가는 중이거나 내려가 있다.
      val onTheWay = lowering(second)
      val gone = after(onTheWay, CoverEvent.PageDrawn(second.serial))
      val late = CoverEvent.FailSafeDue(second.serial, step)
      assertEquals("$step", emptyList<CoverEffect>(), OpenCoverRule.on(onTheWay, late).effects)
      assertEquals("$step", emptyList<CoverEffect>(), OpenCoverRule.on(gone, late).effects)
    }
  }

  @Test
  fun theBarAreaIsPaintedAsTheViewerWhileTheCoverIsUp() {
    // 가림 화면은 Viewer 의 바탕색이다. 목록 화면 위에 올라와 있어도 막대 자리가 그 색이어야 이어져 보인다.
    assertTrue(OpenCoverRule.paintsViewerBars(WebPage.LAUNCHER, isCoverUp = true))
    assertTrue(OpenCoverRule.paintsViewerBars(WebPage.OTHER, isCoverUp = true))
    assertTrue(OpenCoverRule.paintsViewerBars(WebPage.VIEWER, isCoverUp = true))
    // 내려가 있으면 전과 같이 지금 페이지를 따른다.
    assertTrue(OpenCoverRule.paintsViewerBars(WebPage.VIEWER, isCoverUp = false))
    assertFalse(OpenCoverRule.paintsViewerBars(WebPage.LAUNCHER, isCoverUp = false))
    assertFalse(OpenCoverRule.paintsViewerBars(WebPage.OTHER, isCoverUp = false))
  }

  @Test
  fun aBlankNameIsNoName() {
    assertEquals("desk", OpenCoverRule.shownName("desk"))
    assertEquals("desk", OpenCoverRule.shownName("  desk\n"))
    // 이름 없이는 「…에 연결하는 중」 문장을 만들 수 없다. 그때는 글 없이 가린다.
    assertNull(OpenCoverRule.shownName(null))
    assertNull(OpenCoverRule.shownName(""))
    assertNull(OpenCoverRule.shownName("  \t"))
  }

  @Test
  fun cancellingReachesTheShellAsOpenCancelled() {
    // Rust 의 `ScreenEvent` 가 읽는 모양이다. 이름이 다르면 셸은 읽지 못한 알림으로 버린다.
    assertEquals(mapOf("type" to "openCancelled"), ShellEvent.OpenCancelled.fields)
    // 같이 쓰는 통로의 다른 알림은 그대로다.
    assertEquals(mapOf("type" to "pipClosed"), ShellEvent.PipClosed.fields)
    assertEquals(mapOf("type" to "connect", "deviceId" to "ABC123"), ShellEvent.Connect("ABC123").fields)
  }
}
