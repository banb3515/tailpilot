package app.tailpilot

import org.junit.Assert.assertEquals
import org.junit.Test

class WidgetEntriesTest {
  private fun entry(host: String, label: String = host) =
    QuickEntry(id = "https://$host.tail1234.ts.net:7443", label = label)

  @Test
  fun everyConnectableDeviceBecomesARowInTheGivenOrder() {
    val rows = WidgetEntries.rows(listOf(entry("desk", "책상 Mac"), entry("win", "거실 PC")))

    assertEquals(
      listOf(
        WidgetRow(deviceId = "https://desk.tail1234.ts.net:7443", name = "책상 Mac"),
        WidgetRow(deviceId = "https://win.tail1234.ts.net:7443", name = "거실 PC"),
      ),
      rows,
    )
  }

  @Test
  fun aRowKeepsTheOsOfItsDeviceForTheIcon() {
    val mac = entry("desk", "책상 Mac").copy(os = DeviceOs.MACOS)
    val unknown = entry("nas", "NAS")

    val rows = WidgetEntries.rows(listOf(mac, unknown))

    assertEquals(listOf(DeviceOs.MACOS, DeviceOs.UNKNOWN), rows.map(WidgetRow::os))
  }

  @Test
  fun theWidgetShowsMoreDevicesThanTheShortcutsButNoMoreThanTheQuickConnectList() {
    val many = (1..15).map { entry("pc%02d".format(it)) }

    val rows = WidgetEntries.rows(many)

    assertEquals(10, WidgetEntries.MAX_ROWS)
    assertEquals(many.take(10).map { it.id }, rows.map { it.deviceId })
    // 앱 바로 가기는 넷까지다. 위젯은 스크롤되는 목록이라 더 싣는다.
    assertEquals(4, QuickShortcuts.plan(many).size)
  }

  @Test
  fun entriesWithoutAUsableNameOrAddressAreSkipped() {
    val entries =
      listOf(
        QuickEntry(id = "", label = "이름만"),
        entry("blank", "   "),
        QuickEntry(id = "intent://desk#Intent;end", label = "인텐트"),
        QuickEntry(id = "https://" + "x".repeat(QuickShortcuts.MAX_DEVICE_ID_CHARS), label = "긴 주소"),
        entry("desk", "  책상  "),
      )

    assertEquals(listOf(WidgetRow("https://desk.tail1234.ts.net:7443", "책상")), WidgetEntries.rows(entries))
  }

  @Test
  fun theSameDeviceIsListedOnce() {
    val rows = WidgetEntries.rows(listOf(entry("desk", "하나"), entry("desk", "둘"), entry("win")))

    assertEquals(listOf("하나", "win"), rows.map { it.name })
  }

  @Test
  fun overlongNamesAreCutWithAnEllipsis() {
    // 셸이 40자로 줄여 보내지만, 받은 글을 그대로 믿지는 않는다. 화면에서는 한 줄로 더 줄어든다.
    val name = "가".repeat(80)

    val row = WidgetEntries.rows(listOf(entry("desk", name))).single()

    assertEquals("가".repeat(WidgetEntries.NAME_MAX - 1) + "…", row.name)
    val exact = "나".repeat(WidgetEntries.NAME_MAX)
    assertEquals(exact, WidgetEntries.rows(listOf(entry("desk", exact))).single().name)
  }

  @Test
  fun noDevicesMeansNoRows() {
    assertEquals(emptyList<WidgetRow>(), WidgetEntries.rows(emptyList()))
  }
}
