package app.tailpilot

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class PipPolicyTest {
  private fun offered(
    isHostDocumentShown: Boolean = true,
    page: WebPage = WebPage.VIEWER,
    isSettingOn: Boolean = true,
    sdkInt: Int = PipPolicy.AUTO_ENTER_SDK,
    deviceSupportsPip: Boolean = true,
  ): Boolean =
    PipPolicy.shouldOffer(isHostDocumentShown, page, isSettingOn, sdkInt, deviceSupportsPip)

  @Test
  fun aRemoteScreenIsKeptInASmallWindowWhenTheSettingIsOn() {
    assertTrue(offered())
  }

  @Test
  fun theLauncherIsNeverKeptInASmallWindow() {
    // 셸이 아직 호스트의 문서를 보지 못했다(여는 중, 닿지 못해 뜬 오류 화면).
    assertFalse(offered(isHostDocumentShown = false))
    // 셸의 소식이 늦어도, 지금 주소가 목록 화면이면 남기지 않는다.
    assertFalse(offered(page = WebPage.LAUNCHER))
    assertFalse(offered(page = WebPage.OTHER))
  }

  @Test
  fun nothingChangesWhenTheSettingIsOff() {
    assertFalse(offered(isSettingOn = false))
  }

  @Test
  fun devicesWithoutSmallWindowsAreLeftAlone() {
    assertFalse(offered(deviceSupportsPip = false))
    // 작은 창의 모양을 정해 줄 수 있는 것은 Android 8.0 부터다.
    assertFalse(offered(sdkInt = 24))
    assertFalse(offered(sdkInt = 25))
    assertTrue(offered(sdkInt = PipPolicy.MIN_SDK))
    assertEquals(26, PipPolicy.MIN_SDK)
  }

  @Test
  fun theSystemEntersByItselfFromAndroid12AndTheAppAsksBeforeThat() {
    assertEquals(31, PipPolicy.AUTO_ENTER_SDK)
    assertFalse(PipPolicy.entersByItself(26))
    assertFalse(PipPolicy.entersByItself(30))
    assertTrue(PipPolicy.entersByItself(31))
    assertTrue(PipPolicy.entersByItself(37))
  }

  @Test
  fun theScreenStaysOnOnlyWhileARemoteScreenFillsIt() {
    assertTrue(PipPolicy.keepsScreenOn(WebPage.VIEWER, isInPip = false))
    // 작은 창에서는 창에 표시를 걸지 않는다. 영상이 나오는 동안 화면을 켜 두는 것은 WebView 쪽이다.
    assertFalse(PipPolicy.keepsScreenOn(WebPage.VIEWER, isInPip = true))
    assertFalse(PipPolicy.keepsScreenOn(WebPage.LAUNCHER, isInPip = false))
    assertFalse(PipPolicy.keepsScreenOn(WebPage.LAUNCHER, isInPip = true))
    assertFalse(PipPolicy.keepsScreenOn(WebPage.OTHER, isInPip = false))
  }

  @Test
  fun theSmallWindowTakesTheShapeOfTheRemoteScreen() {
    assertEquals(AspectRatio(2560, 1440), PipPolicy.aspectRatio(2560, 1440))
    assertEquals(AspectRatio(1440, 900), PipPolicy.aspectRatio(1440, 900))
    // 세로로 세운 모니터.
    assertEquals(AspectRatio(1080, 1920), PipPolicy.aspectRatio(1080, 1920))
  }

  @Test
  fun shapesAndroidRefusesAreBroughtToTheNearestItAccepts() {
    // Android 는 1:2.39 에서 2.39:1 사이만 받는다.
    assertEquals(AspectRatio(239, 100), PipPolicy.aspectRatio(5120, 1440))
    assertEquals(AspectRatio(100, 239), PipPolicy.aspectRatio(1000, 3000))
    // 딱 끝에 걸친 값은 그대로 둔다.
    assertEquals(AspectRatio(2390, 1000), PipPolicy.aspectRatio(2390, 1000))
    assertEquals(AspectRatio(1000, 2390), PipPolicy.aspectRatio(1000, 2390))
    assertEquals(AspectRatio(239, 100), PipPolicy.aspectRatio(2391, 1000))
    assertEquals(AspectRatio(100, 239), PipPolicy.aspectRatio(1000, 2391))
  }

  @Test
  fun anUnknownStreamSizeGetsTheUsualScreenShape() {
    assertEquals(AspectRatio(16, 9), PipPolicy.DEFAULT_ASPECT)
    for ((width, height) in listOf(0 to 0, 1920 to 0, 0 to 1080, -1 to 1080, 1920 to -1)) {
      assertEquals("$width x $height", PipPolicy.DEFAULT_ASPECT, PipPolicy.aspectRatio(width, height))
    }
  }

  @Test
  fun hugeSizesDoNotOverflow() {
    assertEquals(AspectRatio(239, 100), PipPolicy.aspectRatio(Int.MAX_VALUE, 1))
    assertEquals(AspectRatio(100, 239), PipPolicy.aspectRatio(1, Int.MAX_VALUE))
    assertEquals(
      AspectRatio(Int.MAX_VALUE, Int.MAX_VALUE),
      PipPolicy.aspectRatio(Int.MAX_VALUE, Int.MAX_VALUE),
    )
  }
}
