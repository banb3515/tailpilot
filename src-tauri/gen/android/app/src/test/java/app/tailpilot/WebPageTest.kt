package app.tailpilot

import org.junit.Assert.assertEquals
import org.junit.Test

class WebPageTest {
  @Test
  fun launcherIsTheBundledPageOnEitherScheme() {
    assertEquals(WebPage.LAUNCHER, WebPage.of("http://tauri.localhost/"))
    assertEquals(WebPage.LAUNCHER, WebPage.of("https://tauri.localhost/index.html?x=1#top"))
    assertEquals(WebPage.LAUNCHER, WebPage.of("http://tauri.localhost"))
  }

  @Test
  fun launcherHostIsComparedWithoutCaseOrTrailingDot() {
    assertEquals(WebPage.LAUNCHER, WebPage.of("HTTP://Tauri.Localhost./"))
  }

  @Test
  fun hostPagesAreViewers() {
    assertEquals(WebPage.VIEWER, WebPage.of("https://desk.tail1234.ts.net:7443/"))
    assertEquals(WebPage.VIEWER, WebPage.of("https://desk.tail1234.ts.net:7443/display/DISPLAY%201"))
    assertEquals(WebPage.VIEWER, WebPage.of("http://192.168.0.10:7444/t/ABC123"))
    assertEquals(WebPage.VIEWER, WebPage.of("http://[fd7a:115c:a1e0::1]:7444/"))
    assertEquals(WebPage.VIEWER, WebPage.of("http://my_desk.local:7444/"))
  }

  @Test
  fun lookalikeHostsAreNotTheLauncher() {
    assertEquals(WebPage.VIEWER, WebPage.of("http://tauri.localhost.example.com/"))
    assertEquals(WebPage.VIEWER, WebPage.of("http://example.com/tauri.localhost/"))
    assertEquals(WebPage.VIEWER, WebPage.of("http://tauri.localhost@example.com/"))
    assertEquals(WebPage.VIEWER, WebPage.of("http://example.com?next=http://tauri.localhost/"))
    assertEquals(WebPage.VIEWER, WebPage.of("http://example.com#http://tauri.localhost/"))
  }

  @Test
  fun userInfoDoesNotHideTheLauncher() {
    assertEquals(WebPage.LAUNCHER, WebPage.of("http://user@tauri.localhost:80/"))
  }

  @Test
  fun nonWebAddressesAreNeither() {
    assertEquals(WebPage.OTHER, WebPage.of(null))
    assertEquals(WebPage.OTHER, WebPage.of(""))
    assertEquals(WebPage.OTHER, WebPage.of("about:blank"))
    assertEquals(WebPage.OTHER, WebPage.of("data:text/html,tauri.localhost"))
    assertEquals(WebPage.OTHER, WebPage.of("content://app.tailpilot.fileprovider/x"))
    assertEquals(WebPage.OTHER, WebPage.of("http:///no-host"))
  }
}
