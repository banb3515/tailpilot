package app.tailpilot

import java.io.ByteArrayOutputStream
import java.nio.charset.Charset

/**
 * 받을 파일의 이름을 정한다.
 *
 * 이름은 호스트가 보낸 값(`Content-Disposition`)에서 오므로 믿지 않는다. 결과는 언제나 폴더가 없는
 * 이름 하나라서 다운로드 폴더 밖을 가리킬 수 없다. 같은 이름이 이미 있을 때 번호를 붙여 피하는 일은
 * 시스템의 다운로드 관리자가 한다.
 */
internal object DownloadName {
  const val FALLBACK = "download"

  /** 이름의 UTF-8 길이 한도. 파일 시스템의 한도(255바이트)에서 겹칠 때 붙는 번호 자리를 남긴 값이다. */
  const val MAX_BYTES = 200

  /** 이보다 긴 「확장자」는 확장자로 보지 않고 이름과 같이 자른다. */
  private const val MAX_EXTENSION_CHARS = 16
  private const val REPLACEMENT = '_'
  private const val HEX_DIGITS = "0123456789abcdef"

  /** 공유 저장소(FAT 계열 포함)에서 파일 이름에 쓸 수 없는 글자. 경로 구분자는 그 전에 잘려 나간다. */
  private val RESERVED = setOf('"', '*', ':', '<', '>', '?', '|')

  /** 글자 방향을 바꾸는 제어 문자. 이름 끝의 확장자를 다른 것처럼 보이게 하는 데 쓰인다. */
  private val DIRECTION_MARKS =
    setOf('\u061C', '\u200E', '\u200F') + ('\u202A'..'\u202E') + ('\u2066'..'\u2069')

  /** 따옴표 안의 `\x`. */
  private val ESCAPED_CHAR = Regex("""\\(.)""")

  /** 둘 이상 이어진 점. */
  private val DOT_RUN = Regex("""\.{2,}""")

  /** `filename*` 에 올 수 있는 문자 집합(RFC 5987). */
  private val EXTENDED_CHARSETS = mapOf("utf-8" to Charsets.UTF_8, "iso-8859-1" to Charsets.ISO_8859_1)

  /**
   * `Content-Disposition` 의 이름을 쓰고, 없으면 주소의 마지막 경로 조각을, 그것도 없으면 [FALLBACK] 을 쓴다.
   * 호스트(TailRemote)는 ASCII 로 바꾼 `filename` 과 원래 이름인 `filename*` 을 같이 보낸다.
   */
  fun of(contentDisposition: String?, url: String?): String =
    sanitize(fromHeader(contentDisposition) ?: fromUrl(url) ?: "")

  private fun fromHeader(header: String?): String? {
    if (header.isNullOrBlank()) return null
    val parameters = parameters(header)
    val named = { name: String -> parameters.firstOrNull { it.first == name }?.second }
    return named("filename*")?.let(::decodeExtended) ?: named("filename")
  }

  /** 첫 조각(`attachment`) 뒤의 `이름=값` 들. 이름은 소문자로, 값은 따옴표를 벗겨 돌려준다. */
  private fun parameters(header: String): List<Pair<String, String>> =
    segments(header).drop(1).mapNotNull { segment ->
      val equals = segment.indexOf('=')
      if (equals < 0) return@mapNotNull null
      segment.substring(0, equals).trim().lowercase() to unquote(segment.substring(equals + 1).trim())
    }

  /** 따옴표 밖의 `;` 에서 나눈다. 따옴표 안에서 `\\` 뒤의 글자는 그대로 둔다(`\\"` 는 따옴표를 닫지 않는다). */
  private fun segments(header: String): List<String> {
    val segments = mutableListOf<String>()
    val current = StringBuilder()
    var isQuoted = false
    var isEscaped = false
    for (char in header) {
      if (char == ';' && !isQuoted) {
        segments.add(current.toString())
        current.clear()
        continue
      }
      current.append(char)
      when {
        isEscaped -> isEscaped = false
        isQuoted && char == '\\' -> isEscaped = true
        char == '"' -> isQuoted = !isQuoted
      }
    }
    segments.add(current.toString())
    return segments
  }

  /** 따옴표로 싼 값이면 따옴표를 벗기고 `\x` 를 `x` 로 푼다. */
  private fun unquote(value: String): String {
    if (!value.startsWith('"')) return value
    return value.substring(1).removeSuffix("\"").replace(ESCAPED_CHAR, "$1")
  }

  /** `문자집합'언어'퍼센트로 적은 이름`. 읽을 수 없으면 `null` 을 돌려 `filename` 을 쓰게 한다. */
  private fun decodeExtended(value: String): String? {
    val parts = value.split('\'', limit = 3)
    if (parts.size != 3) return null
    val charset = EXTENDED_CHARSETS[parts[0].trim().lowercase()] ?: return null
    return percentDecode(parts[2], charset)
  }

  private fun fromUrl(url: String?): String? {
    if (url == null) return null
    val withoutQuery = url.substringBefore('#').substringBefore('?')
    val afterScheme = withoutQuery.substringAfter("://")
    val pathStart = afterScheme.indexOf('/')
    // 경로가 없는 주소(`http://host`)에서 호스트 이름이 파일 이름이 되지 않게 한다.
    if (pathStart < 0) return null
    val last = afterScheme.substring(pathStart + 1).substringAfterLast('/')
    if (last.isEmpty()) return null
    return percentDecode(last, Charsets.UTF_8) ?: last
  }

  /** `%XX` 를 풀어 `charset` 으로 읽는다. `%` 뒤가 16진수 두 자리가 아니면 `null`. */
  private fun percentDecode(text: String, charset: Charset): String? {
    val bytes = ByteArrayOutputStream(text.length)
    var index = 0
    while (index < text.length) {
      if (text[index] == '%') {
        val high = hexValue(text.getOrNull(index + 1))
        val low = hexValue(text.getOrNull(index + 2))
        if (high < 0 || low < 0) return null
        bytes.write(high * 16 + low)
        index += 3
      } else {
        val end = text.indexOf('%', index).let { if (it < 0) text.length else it }
        bytes.write(text.substring(index, end).toByteArray(charset))
        index = end
      }
    }
    return String(bytes.toByteArray(), charset)
  }

  /** 16진수 한 자리의 값. 16진수가 아니면 -1. */
  private fun hexValue(char: Char?): Int = if (char == null) -1 else HEX_DIGITS.indexOf(char.lowercaseChar())

  /**
   * 폴더를 떼고, 쓸 수 없는 글자를 바꾸고, 숨김 파일이 되지 않게 앞의 점을 떼고, 길이를 맞춘다.
   *
   * 이어진 점은 하나로 줄인다. Android 10 의 다운로드 관리자는 저장할 경로에 `..` 이 들어 있기만 해도
   * (`report..final.pdf`) 요청을 거절한다.
   */
  fun sanitize(raw: String): String {
    val leaf = raw.substringAfterLast('/').substringAfterLast('\\')
    val cleaned =
      leaf
        .filterNot { it.isISOControl() || it in DIRECTION_MARKS }
        .map { if (it in RESERVED) REPLACEMENT else it }
        .joinToString("")
        .replace(DOT_RUN, ".")
    return limit(cleaned.trimStart(::isEdge).trimEnd(::isEdge)).ifEmpty { FALLBACK }
  }

  /** 이름의 앞뒤에 둘 수 없는 글자. 앞의 점은 숨김 파일을 만들고, 뒤의 점과 공백은 FAT 계열에서 사라진다. */
  private fun isEdge(char: Char): Boolean = char == '.' || char.isWhitespace()

  /**
   * [MAX_BYTES] 를 넘으면 확장자는 남기고 이름 쪽을 글자 단위로 자른다.
   * 자른 자리에 남은 점과 공백은 뗀다. 두면 확장자의 점과 이어지거나 이름이 점으로 끝난다.
   */
  private fun limit(name: String): String {
    if (utf8Size(name) <= MAX_BYTES) return name
    val dot = name.lastIndexOf('.')
    val hasExtension = dot > 0 && name.length - dot <= MAX_EXTENSION_CHARS
    val extension = if (hasExtension) name.substring(dot) else ""
    val stem = name.substring(0, name.length - extension.length)
    return cut(stem, MAX_BYTES - utf8Size(extension)).trimEnd(::isEdge) + extension
  }

  /** UTF-8 로 `maxBytes` 를 넘지 않는 가장 긴 앞부분. 글자(코드 포인트) 중간에서 자르지 않는다. */
  private fun cut(text: String, maxBytes: Int): String {
    var bytes = 0
    var end = 0
    while (end < text.length) {
      val codePoint = text.codePointAt(end)
      val size = String(Character.toChars(codePoint)).toByteArray(Charsets.UTF_8).size
      if (bytes + size > maxBytes) break
      bytes += size
      end += Character.charCount(codePoint)
    }
    return text.substring(0, end)
  }

  private fun utf8Size(text: String): Int = text.toByteArray(Charsets.UTF_8).size
}
