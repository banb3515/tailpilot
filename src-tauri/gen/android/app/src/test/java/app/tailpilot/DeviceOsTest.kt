package app.tailpilot

import org.junit.Assert.assertEquals
import org.junit.Test

class DeviceOsTest {
  @Test
  fun theNamesTheShellSendsAreRead() {
    assertEquals(DeviceOs.MACOS, DeviceOs.of("macos"))
    assertEquals(DeviceOs.WINDOWS, DeviceOs.of("windows"))
    assertEquals(DeviceOs.LINUX, DeviceOs.of("linux"))
  }

  @Test
  fun anythingElseIsAnUnknownDeviceNotAGuess() {
    // 셸이 모르는 장치는 칸을 비워 보낸다. JSON 의 null 은 글자 "null" 로 읽힐 수 있다.
    for (raw in listOf(null, "", "  ", "null", "android", "mac", "darwin")) {
      assertEquals(raw, DeviceOs.UNKNOWN, DeviceOs.of(raw))
    }
  }

  @Test
  fun theStoredNameReadsBackAsTheSameOs() {
    for (os in DeviceOs.values()) {
      assertEquals(os, DeviceOs.of(os.wire))
    }
  }
}
