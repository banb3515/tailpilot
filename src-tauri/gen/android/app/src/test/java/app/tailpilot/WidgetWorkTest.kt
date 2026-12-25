package app.tailpilot

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertSame
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * 위젯의 일은 앱과 같은 프로세스에서 돈다. 거기서 새어 나간 예외는 보고 있던 원격 화면까지 죽이고,
 * 붙잡아 둔 브로드캐스트를 놓지 못하면 시스템이 앱을 응답 없음으로 처리한다.
 */
class WidgetWorkTest {
  private val seen = mutableListOf<Throwable>()
  private val done = mutableListOf<String>()
  private val report: (Throwable) -> Unit = { seen += it }

  private fun step(name: String): () -> Unit = { done += name }

  private fun failing(name: String, failure: Throwable): () -> Unit = {
    done += name
    throw failure
  }

  @Test
  fun everyStepRunsInTheGivenOrder() {
    WidgetWork.runAll(report, step("check"), step("redraw"), step("release"))

    assertEquals(listOf("check", "redraw", "release"), done)
    assertEquals(emptyList<Throwable>(), seen)
  }

  @Test
  fun aFailedStepIsReportedAndTheLaterStepsStillRun() {
    val failure = IllegalStateException("widget")

    WidgetWork.runAll(report, failing("check", failure), step("redraw"), step("release"))

    // 확인이 실패해도 다시 그리고, 붙잡아 둔 브로드캐스트를 놓는다.
    assertEquals(listOf("check", "redraw", "release"), done)
    assertEquals(listOf<Throwable>(failure), seen)
  }

  @Test
  fun theHeldBroadcastIsReleasedEvenWhenRedrawingFails() {
    val failure = IllegalArgumentException("views")

    WidgetWork.runAll(report, step("check"), failing("redraw", failure), step("release"))

    assertEquals(listOf("check", "redraw", "release"), done)
    assertSame(failure, seen.single())
  }

  @Test
  fun aNativeLibraryThatCannotBeUsedDoesNotEscapeEither() {
    // 라이브러리를 읽어 들이다 실패한 클래스를 다시 쓰면 `NoClassDefFoundError` 가 난다. 예외(Exception)가 아니다.
    val failures = listOf(UnsatisfiedLinkError("refresh"), NoClassDefFoundError("WidgetNative"))

    for (failure in failures) {
      WidgetWork.runAll(report, failing("check", failure), step("release"))
    }

    assertEquals(failures, seen)
    assertEquals(listOf("check", "release", "check", "release"), done)
  }

  @Test
  fun anInterruptedStepLeavesTheThreadMarkedAsInterrupted() {
    WidgetWork.runAll(report, failing("wait", InterruptedException()), step("release"))

    // 표시를 지우지 않는다. 스레드를 멈추려던 쪽이 그 표시를 본다. (읽으면서 지워, 다른 테스트에 남기지 않는다.)
    assertTrue(Thread.interrupted())
    assertTrue(seen.single() is InterruptedException)
    assertEquals(listOf("wait", "release"), done)
  }

  @Test
  fun aValueThatWasReadIsHandedBack() {
    assertEquals(3, WidgetWork.valueOrNull(report) { 3 })
    assertEquals(emptyList<Throwable>(), seen)
  }

  @Test
  fun aValueThatCouldNotBeReadIsReportedAndComesBackAsNothing() {
    // 리시버가 시스템에 묻다가 난 문제(놓인 위젯의 수, Tailscale 상태)가 화면(UI) 스레드로 새어 나가지 않게 한다.
    val failure = IllegalStateException("system")

    val value: Int? = WidgetWork.valueOrNull(report) { throw failure }

    assertNull(value)
    assertSame(failure, seen.single())
  }

  @Test
  fun failuresThatAreNotTheWidgetsToHandleAreLeftAlone() {
    // 메모리 부족 같은 것은 삼키지 않는다. 그 뒤로는 무엇도 믿을 수 없다.
    val fatal = OutOfMemoryError("heap")

    val thrown = assertThrows(OutOfMemoryError::class.java) { WidgetWork.runAll(report, failing("check", fatal), step("release")) }

    assertSame(fatal, thrown)
    assertFalse(done.contains("release"))
    assertEquals(emptyList<Throwable>(), seen)
  }
}
