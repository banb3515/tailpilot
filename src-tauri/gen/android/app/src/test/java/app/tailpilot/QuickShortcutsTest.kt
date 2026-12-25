package app.tailpilot

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class QuickShortcutsTest {
  private fun entry(host: String, label: String = host) =
    QuickEntry(id = "https://$host.tail1234.ts.net:7443", label = label)

  private fun requested(
    action: String? = QuickShortcuts.ACTION_CONNECT,
    deviceId: String? = DESK,
    isFromHistory: Boolean = false,
  ): String? = QuickShortcuts.requestedDevice(action, deviceId, isFromHistory)

  @Test
  fun aShortcutKeepsTheOsOfItsDeviceForTheIcon() {
    val mac = entry("desk", "책상 Mac").copy(os = DeviceOs.MACOS)
    val windows = entry("win", "거실 PC").copy(os = DeviceOs.WINDOWS)

    val specs = QuickShortcuts.plan(listOf(mac, windows, entry("nas", "NAS")))

    assertEquals(listOf(DeviceOs.MACOS, DeviceOs.WINDOWS, DeviceOs.UNKNOWN), specs.map(ShortcutSpec::os))
  }

  @Test
  fun everyConnectableDeviceBecomesAShortcutInTheGivenOrder() {
    val specs = QuickShortcuts.plan(listOf(entry("desk", "책상 Mac"), entry("win", "거실 PC")))

    assertEquals(
      listOf(
        ShortcutSpec(deviceId = "https://desk.tail1234.ts.net:7443", shortLabel = "책상 Mac", longLabel = "책상 Mac", rank = 0),
        ShortcutSpec(deviceId = "https://win.tail1234.ts.net:7443", shortLabel = "거실 PC", longLabel = "거실 PC", rank = 1),
      ),
      specs,
    )
  }

  @Test
  fun noDevicesMeansNoShortcuts() {
    assertEquals(emptyList<ShortcutSpec>(), QuickShortcuts.plan(emptyList()))
  }

  @Test
  fun atMostFourShortcutsArePublished() {
    val many = (1..9).map { entry("pc$it") }

    val specs = QuickShortcuts.plan(many)

    assertEquals(4, QuickShortcuts.MAX_SHORTCUTS)
    assertEquals(many.take(4).map { it.id }, specs.map { it.deviceId })
    assertEquals(listOf(0, 1, 2, 3), specs.map { it.rank })
    // 런처가 더 적게 받는 기기에서는 그만큼만 낸다. 더 많이 달라고 해도 넷을 넘지 않는다.
    assertEquals(2, QuickShortcuts.plan(many, limit = 2).size)
    assertEquals(4, QuickShortcuts.plan(many, limit = 15).size)
    assertEquals(0, QuickShortcuts.plan(many, limit = 0).size)
    assertEquals(0, QuickShortcuts.plan(many, limit = -1).size)
  }

  @Test
  fun longNamesAreCutWithAnEllipsis() {
    val name = "가".repeat(50)

    val spec = QuickShortcuts.plan(listOf(entry("desk", name))).single()

    assertEquals("가".repeat(QuickShortcuts.SHORT_LABEL_MAX - 1) + "…", spec.shortLabel)
    assertEquals("가".repeat(QuickShortcuts.LONG_LABEL_MAX - 1) + "…", spec.longLabel)
    // 딱 맞는 길이는 줄이지 않는다.
    val exact = "나".repeat(QuickShortcuts.SHORT_LABEL_MAX)
    assertEquals(exact, QuickShortcuts.plan(listOf(entry("desk", exact))).single().shortLabel)
  }

  @Test
  fun cuttingCountsWholeCharactersAndLeavesNoTrailingBlank() {
    // 이모지는 UTF-16 으로 두 칸이다. 가운데에서 자르면 깨진 글자가 남는다.
    val emoji = "🖥".repeat(30)
    val spec = QuickShortcuts.plan(listOf(entry("desk", emoji))).single()
    assertEquals("🖥".repeat(QuickShortcuts.SHORT_LABEL_MAX - 1) + "…", spec.shortLabel)

    val spaced = "a".repeat(QuickShortcuts.SHORT_LABEL_MAX - 2) + " " + "b".repeat(10)
    val cut = QuickShortcuts.plan(listOf(entry("desk", spaced))).single().shortLabel
    assertEquals("a".repeat(QuickShortcuts.SHORT_LABEL_MAX - 2) + "…", cut)
  }

  @Test
  fun entriesWithoutAUsableNameOrAddressAreSkipped() {
    val entries =
      listOf(
        QuickEntry(id = "", label = "이름만"),
        QuickEntry(id = "   ", label = "빈 주소"),
        entry("blank", "   "),
        QuickEntry(id = "https://" + "x".repeat(QuickShortcuts.MAX_DEVICE_ID_CHARS), label = "긴 주소"),
        entry("desk", "  책상  "),
      )

    val specs = QuickShortcuts.plan(entries)

    assertEquals(listOf("https://desk.tail1234.ts.net:7443"), specs.map { it.deviceId })
    assertEquals("책상", specs.single().shortLabel)
    assertEquals(0, specs.single().rank)
  }

  @Test
  fun theSameDeviceIsListedOnce() {
    val specs = QuickShortcuts.plan(listOf(entry("desk", "하나"), entry("desk", "둘"), entry("win")))

    assertEquals(listOf("하나", "win"), specs.map { it.shortLabel })
  }

  @Test
  fun aShortcutIntentNamesTheDeviceToConnect() {
    assertEquals(DESK, requested())
    assertEquals("http://192.168.0.10:7444", requested(deviceId = " http://192.168.0.10:7444 "))
  }

  @Test
  fun otherIntentsAreNotConnectRequests() {
    assertNull(requested(action = "android.intent.action.MAIN"))
    assertNull(requested(action = null))
    assertNull(requested(action = "android.intent.action.VIEW"))
    // 대소문자까지 같아야 한다.
    assertNull(requested(action = QuickShortcuts.ACTION_CONNECT.lowercase()))
  }

  @Test
  fun aRequestWithoutAUsableDeviceIsIgnored() {
    assertNull(requested(deviceId = null))
    assertNull(requested(deviceId = ""))
    assertNull(requested(deviceId = "   "))
    assertNull(requested(deviceId = "https://" + "x".repeat(QuickShortcuts.MAX_DEVICE_ID_CHARS)))
    // 웹 주소 모양이 아닌 것은 셸에 넘기지도 않는다. 아는 장치인지는 셸이 다시 확인한다.
    assertNull(requested(deviceId = "intent://desk#Intent;end"))
    assertNull(requested(deviceId = "javascript:alert(1)"))
    assertNull(requested(deviceId = "desk.tail1234.ts.net"))
  }

  @Test
  fun anIntentReplayedFromRecentsDoesNotConnectAgain() {
    // 최근 앱 목록에서 다시 열면 시스템이 처음 실행한 인텐트를 그대로 다시 준다.
    assertNull(requested(isFromHistory = true))
  }

  @Test
  fun theIntentNamesBelongToThisApp() {
    assertTrue(QuickShortcuts.ACTION_CONNECT.startsWith("app.tailpilot."))
    assertTrue(QuickShortcuts.EXTRA_DEVICE_ID.startsWith("app.tailpilot."))
  }

  private companion object {
    const val DESK = "https://desk.tail1234.ts.net:7443"
  }
}
