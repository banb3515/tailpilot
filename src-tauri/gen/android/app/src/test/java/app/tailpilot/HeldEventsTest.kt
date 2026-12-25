package app.tailpilot

import org.junit.Assert.assertEquals
import org.junit.Test

class HeldEventsTest {
  private val received = mutableListOf<String>()
  private val events = HeldEvents<String>()

  @Test
  fun eventsGoStraightThroughOnceSomeoneListens() {
    events.listen(received::add)

    events.send("a")
    events.send("b")

    assertEquals(listOf("a", "b"), received)
  }

  @Test
  fun anEventSentBeforeAnyoneListensIsDeliveredWhenTheyDo() {
    // 바로 가기로 앱을 처음 켜면, 화면이 인텐트를 받을 때 셸은 아직 듣고 있지 않다.
    events.send("shortcut")

    events.listen(received::add)

    assertEquals(listOf("shortcut"), received)
    // 한 번만 전한다.
    events.listen(received::add)
    assertEquals(listOf("shortcut"), received)
  }

  @Test
  fun onlyTheLatestEventIsHeld() {
    events.send("first")
    events.send("second")

    events.listen(received::add)

    assertEquals(listOf("second"), received)
  }

  @Test
  fun aNewListenerReplacesTheOldOne() {
    val old = mutableListOf<String>()
    events.listen(old::add)
    events.listen(received::add)

    events.send("x")

    assertEquals(emptyList<String>(), old)
    assertEquals(listOf("x"), received)
  }
}
