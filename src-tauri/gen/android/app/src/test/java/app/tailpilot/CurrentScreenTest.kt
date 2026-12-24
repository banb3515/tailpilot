package app.tailpilot

import org.junit.Assert.assertNull
import org.junit.Assert.assertSame
import org.junit.Test

class CurrentScreenTest {
  /** 액티비티 자리에 쓰는 것. 같은지는 내용이 아니라 같은 객체인지로 가린다. */
  private class Screen

  @Test
  fun nothingIsCurrentUntilAScreenIsAttached() {
    assertNull(CurrentScreen<Screen>().get())
  }

  @Test
  fun theAttachedScreenIsCurrentUntilItIsDetached() {
    val current = CurrentScreen<Screen>()
    val screen = Screen()

    current.attach(screen)
    assertSame(screen, current.get())

    current.detach(screen)
    assertNull(current.get())
  }

  @Test
  fun aRecreatedScreenReplacesTheOldOne() {
    val current = CurrentScreen<Screen>()
    val old = Screen()
    val recreated = Screen()

    current.attach(old)
    current.detach(old)
    current.attach(recreated)

    assertSame(recreated, current.get())
  }

  @Test
  fun anOldScreenLeavingLateDoesNotClearTheNewOne() {
    val current = CurrentScreen<Screen>()
    val old = Screen()
    val recreated = Screen()

    current.attach(old)
    current.attach(recreated)
    current.detach(old)

    assertSame(recreated, current.get())
  }
}
