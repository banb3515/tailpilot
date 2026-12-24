package app.tailpilot

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class DownloadNameTest {
  private val downloadUrl = "http://192.168.0.10:7444/api/files/download?token=ABC123"

  private fun nameFor(contentDisposition: String?, url: String? = downloadUrl): String =
    DownloadName.of(contentDisposition, url)

  @Test
  fun hostHeaderWithBothFormsUsesTheUtf8Name() {
    // 호스트(TailRemote v2.4.0)는 ASCII 로 바꾼 이름과 UTF-8 이름을 같이 보낸다.
    val header = "attachment; filename=\"__.txt\"; filename*=UTF-8''%ED%95%9C%EA%B8%80.txt"
    assertEquals("한글.txt", nameFor(header))
    assertEquals("report.pdf", nameFor("attachment; filename=\"report.pdf\"; filename*=UTF-8''report.pdf"))
  }

  @Test
  fun plainFileNameIsReadQuotedOrBare() {
    assertEquals("my file.txt", nameFor("attachment; filename=\"my file.txt\""))
    assertEquals("plain.txt", nameFor("attachment; filename=plain.txt"))
    assertEquals("upper.txt", nameFor("ATTACHMENT; FILENAME=\"upper.txt\""))
    assertEquals("spaced.txt", nameFor("attachment ;  filename = \"spaced.txt\" "))
  }

  @Test
  fun quotedNameMayHoldSemicolonsAndEscapes() {
    assertEquals("a;b.txt", nameFor("attachment; filename=\"a;b.txt\"; size=3"))
    assertEquals("a_b.txt", nameFor("attachment; filename=\"a\\\"b.txt\""))
  }

  @Test
  fun unreadableUtf8NameFallsBackToThePlainOne() {
    assertEquals("plain.txt", nameFor("attachment; filename=\"plain.txt\"; filename*=UTF-8''%ZZ.txt"))
    assertEquals("plain.txt", nameFor("attachment; filename=\"plain.txt\"; filename*=KOI8-R''%C1.txt"))
    assertEquals("plain.txt", nameFor("attachment; filename=\"plain.txt\"; filename*=broken"))
    assertEquals("café.txt", nameFor("attachment; filename*=iso-8859-1'en'caf%E9.txt"))
  }

  @Test
  fun directoriesInTheNameCannotLeaveTheDownloadFolder() {
    assertEquals("passwd", nameFor("attachment; filename=\"../../etc/passwd\""))
    assertEquals("evil.sh", nameFor("attachment; filename*=UTF-8''..%2F..%2Fevil.sh"))
    assertEquals("evil.bat", nameFor("attachment; filename=\"..\\\\..\\\\evil.bat\""))
    assertEquals("evil.bat", nameFor("attachment; filename*=UTF-8''C%3A%5Cx%5Cevil.bat"))
    assertEquals("x", nameFor("attachment; filename=\"/sdcard/Android/data/x\""))
  }

  @Test
  fun dotNamesAndEmptyNamesBecomeTheFallback() {
    for (name in listOf("..", ".", "", "   ", "...", "../", "/")) {
      assertEquals(name, DownloadName.FALLBACK, nameFor("attachment; filename=\"$name\""))
    }
  }

  @Test
  fun hiddenAndOddNamesAreMadePlain() {
    assertEquals("bashrc", nameFor("attachment; filename=\".bashrc\""))
    assertEquals("ab.txt", nameFor("attachment; filename*=UTF-8''a%00b%0A.txt"))
    assertEquals("a_b_c_.txt", nameFor("attachment; filename=\"a:b*c?.txt\""))
    assertEquals("a_b_c_d.txt", nameFor("attachment; filename*=UTF-8''a%3Cb%3Ec%7Cd.txt"))
    assertEquals("name.txt", nameFor("attachment; filename=\"  name.txt. \""))
    // 글자 방향을 뒤집어 확장자를 속이는 제어 문자는 뺀다.
    assertEquals("evilfdp.exe", nameFor("attachment; filename*=UTF-8''evil%E2%80%AEfdp.exe"))
  }

  @Test
  fun dotsInARowBecomeOneDot() {
    // Android 10 의 다운로드 관리자는 저장할 경로에 `..` 이 들어 있기만 해도 요청을 거절한다.
    assertEquals("report.final.pdf", nameFor("attachment; filename=\"report..final.pdf\""))
    assertEquals("a.b.txt", nameFor("attachment; filename=\"a....b.txt\""))
    assertEquals("v1.2.tar.gz", nameFor("attachment; filename*=UTF-8''v1..2.tar..gz"))
    assertEquals("a.b", nameFor(null, "http://192.168.0.10:7444/files/a%2E%2Eb"))
  }

  @Test
  fun cuttingALongNameLeavesNoDotsInARowAndNoDotAtTheEnd() {
    // 자른 자리가 점 바로 뒤일 때: 확장자를 다시 붙이면 `..` 이 되고, 확장자가 없으면 점으로 끝난다.
    val cutBeforeExtension = nameFor("attachment; filename=\"${"x".repeat(195)}.${"y".repeat(50)}.txt\"")
    assertEquals("x".repeat(195) + ".txt", cutBeforeExtension)

    val cutWithoutExtension = nameFor("attachment; filename=\"${"x".repeat(199)}.${"y".repeat(50)}\"")
    assertEquals("x".repeat(199), cutWithoutExtension)

    val cutAfterSpace = nameFor("attachment; filename=\"${"x".repeat(199)} ${"y".repeat(50)}\"")
    assertEquals("x".repeat(199), cutAfterSpace)
  }

  @Test
  fun withoutAHeaderTheLastPathPieceOfTheAddressIsUsed() {
    val fileUrl = "http://192.168.0.10:7444/files/My%20Doc.pdf?x=1#top"
    assertEquals("My Doc.pdf", nameFor(null, fileUrl))
    // 머리글이 비었거나 이름이 없을 때도 주소에서 가져온다.
    assertEquals("My Doc.pdf", nameFor("", fileUrl))
    assertEquals("My Doc.pdf", nameFor("attachment", fileUrl))
    // 호스트의 실제 주소(`/api/files/download`)는 마지막 조각이 FALLBACK 과 같은 글자라서,
    // 이 줄만으로는 주소에서 왔는지 FALLBACK 인지 가릴 수 없다. 위의 세 줄이 그것을 가린다.
    assertEquals("download", nameFor(null))
    assertEquals(DownloadName.FALLBACK, nameFor(null, "http://192.168.0.10:7444/"))
    assertEquals(DownloadName.FALLBACK, nameFor(null, "http://192.168.0.10:7444"))
    assertEquals(DownloadName.FALLBACK, nameFor(null, null))
    assertEquals("evil", nameFor(null, "http://192.168.0.10:7444/a/..%2F..%2Fevil"))
  }

  @Test
  fun longNamesAreCutButKeepTheirExtension() {
    val long = "가".repeat(200) + ".tar.gz"
    val name = nameFor("attachment; filename*=UTF-8''" + percentEncode(long))
    assertTrue(name, name.toByteArray(Charsets.UTF_8).size <= DownloadName.MAX_BYTES)
    assertTrue(name, name.endsWith(".gz"))
    assertTrue(name, name.startsWith("가가가"))
    // 잘린 자리에 깨진 글자가 남지 않는다.
    assertEquals(name, String(name.toByteArray(Charsets.UTF_8), Charsets.UTF_8))

    val noExtension = nameFor("attachment; filename=\"" + "x".repeat(500) + "\"")
    assertEquals(DownloadName.MAX_BYTES, noExtension.length)
  }

  private fun percentEncode(text: String): String =
    text.toByteArray(Charsets.UTF_8).joinToString("") { "%%%02X".format(it.toInt() and 0xFF) }
}
