package app.tailpilot

import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class DownloadPolicyTest {
  private val lanPage = "http://192.168.0.10:7444/"
  private val tailnetPage = "https://desk.tail1234.ts.net:7443/display/1"

  @Test
  fun hostPageMayDownloadFromItsOwnOrigin() {
    assertTrue(DownloadPolicy.allows("http://192.168.0.10:7444/api/files/download?token=ABC123", lanPage))
    assertTrue(DownloadPolicy.allows("https://desk.tail1234.ts.net:7443/api/files/download?token=ABC123", tailnetPage))
    assertTrue(DownloadPolicy.allows("https://desk.tail1234.ts.net:443/x", "https://desk.tail1234.ts.net/"))
  }

  @Test
  fun otherOriginsAreRefused() {
    for (url in
      listOf(
        "http://192.168.0.10:7445/api/files/download?token=ABC123",
        "https://192.168.0.10:7444/api/files/download?token=ABC123",
        "http://192.168.0.11:7444/api/files/download?token=ABC123",
        "http://192.168.0.10:7444@example.com/x",
        "http://192.168.0.10.example.com:7444/x",
        "https://example.com/file.zip",
      )) {
      assertFalse(url, DownloadPolicy.allows(url, lanPage))
    }
  }

  @Test
  fun addressesThatCannotBeFetchedAreRefused() {
    for (url in listOf(null, "", "blob:http://192.168.0.10:7444/1b2c", "data:text/plain,x", "file:///sdcard/x")) {
      assertFalse(url, DownloadPolicy.allows(url, lanPage))
    }
  }

  @Test
  fun nothingIsDownloadedUnlessAHostPageIsShown() {
    val launcher = "http://tauri.localhost/"
    assertFalse(DownloadPolicy.allows("http://tauri.localhost/x.zip", launcher))
    assertFalse(DownloadPolicy.allows("http://192.168.0.10:7444/x.zip", launcher))
    assertFalse(DownloadPolicy.allows("http://192.168.0.10:7444/x.zip", null))
    assertFalse(DownloadPolicy.allows("http://192.168.0.10:7444/x.zip", "about:blank"))
  }
}
