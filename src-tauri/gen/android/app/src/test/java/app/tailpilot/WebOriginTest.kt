package app.tailpilot

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class WebOriginTest {
  private val tailnetPage = "https://desk.tail1234.ts.net:7443/display/1"

  @Test
  fun originIsSchemeHostAndPort() {
    assertEquals(WebOrigin("https", "desk.tail1234.ts.net", 7443), WebOrigin.of(tailnetPage))
    assertEquals(WebOrigin("http", "192.168.0.10", 7444), WebOrigin.of("http://192.168.0.10:7444/t/ABC123?x=1#y"))
    assertEquals(WebOrigin("http", "[fd7a:115c:a1e0::1]", 7444), WebOrigin.of("http://[fd7a:115c:a1e0::1]:7444/"))
    assertEquals(WebOrigin("http", "my_desk.local", 7444), WebOrigin.of("http://my_desk.local:7444"))
  }

  @Test
  fun missingPortIsTheDefaultOfTheScheme() {
    assertEquals(WebOrigin.of("https://desk.tail1234.ts.net:443/"), WebOrigin.of("https://desk.tail1234.ts.net/"))
    assertEquals(WebOrigin.of("http://192.168.0.10:80/"), WebOrigin.of("http://192.168.0.10"))
    assertEquals(WebOrigin("http", "192.168.0.10", 80), WebOrigin.of("http://192.168.0.10:/"))
  }

  @Test
  fun hostIsComparedWithoutCaseTrailingDotOrUserInfo() {
    val expected = WebOrigin("https", "desk.tail1234.ts.net", 7443)
    assertEquals(expected, WebOrigin.of("HTTPS://Desk.Tail1234.TS.net.:7443/"))
    assertEquals(expected, WebOrigin.of("https://user:secret@desk.tail1234.ts.net:7443/"))
    // 역슬래시는 브라우저에서 경로의 시작이다. 그 뒤의 `@` 는 호스트를 바꾸지 못한다.
    assertEquals(expected, WebOrigin.of("https://desk.tail1234.ts.net:7443\\@example.com/"))
  }

  @Test
  fun addressesThatAreNotWebPagesHaveNoOrigin() {
    for (url in listOf(null, "", "about:blank", "blob:http://192.168.0.10:7444/1b2c", "data:text/plain,x")) {
      assertNull(url, WebOrigin.of(url))
    }
    for (url in listOf("content://app.tailpilot.fileprovider/x", "file:///sdcard/x", "http:///no-host")) {
      assertNull(url, WebOrigin.of(url))
    }
    for (url in listOf("http://192.168.0.10:abc/", "http://192.168.0.10:70000/", "http://192.168.0.10:-1/")) {
      assertNull(url, WebOrigin.of(url))
    }
  }
}
