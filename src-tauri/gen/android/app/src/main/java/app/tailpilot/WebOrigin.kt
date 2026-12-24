package app.tailpilot

/**
 * `http(s)` 주소의 출처. 호스트 이름은 소문자에 끝의 점을 뗀 것이고, 포트가 없으면 그 형식의 기본 포트다.
 *
 * WebView 가 알려 주는 주소(지금 페이지, 받으려는 파일)를 가르는 데 쓴다. Android 의 `Uri` 를 쓰지 않아
 * 기기 없이 테스트할 수 있다.
 */
internal data class WebOrigin(val scheme: String, val host: String, val port: Int) {
  companion object {
    private val DEFAULT_PORTS = mapOf("http" to 80, "https" to 443)
    private const val SCHEME_END = "://"
    private const val MAX_PORT = 65535

    /** 호스트와 포트가 끝나는 글자. 역슬래시도 브라우저에서는 경로의 시작이다. */
    private val AUTHORITY_END = charArrayOf('/', '?', '#', '\\')

    /** 웹 주소가 아니거나 호스트·포트를 읽을 수 없으면 `null`. */
    fun of(url: String?): WebOrigin? {
      if (url == null) return null
      val schemeEnd = url.indexOf(SCHEME_END)
      if (schemeEnd <= 0) return null
      val scheme = url.substring(0, schemeEnd).lowercase()
      val defaultPort = DEFAULT_PORTS[scheme] ?: return null
      val rest = url.substring(schemeEnd + SCHEME_END.length)
      val end = rest.indexOfAny(AUTHORITY_END)
      val authority = if (end < 0) rest else rest.substring(0, end)
      val hostAndPort = authority.substringAfterLast('@')
      val hostEnd = hostEnd(hostAndPort) ?: return null
      val host = hostAndPort.substring(0, hostEnd).lowercase().trimEnd('.')
      val port = port(hostAndPort.substring(hostEnd), defaultPort) ?: return null
      return if (host.isEmpty()) null else WebOrigin(scheme, host, port)
    }

    /** 호스트 이름이 끝나는 자리. IPv6 는 대괄호 안에 콜론이 있으므로 닫는 괄호까지가 이름이다. */
    private fun hostEnd(hostAndPort: String): Int? {
      if (hostAndPort.startsWith("[")) {
        val close = hostAndPort.indexOf(']')
        return if (close < 0) null else close + 1
      }
      val colon = hostAndPort.indexOf(':')
      return if (colon < 0) hostAndPort.length else colon
    }

    /** 호스트 이름 뒤에 남은 `:포트`. 비어 있으면 기본 포트이고, 숫자가 아니거나 범위를 벗어나면 `null`. */
    private fun port(suffix: String, defaultPort: Int): Int? {
      if (suffix.isEmpty() || suffix == ":") return defaultPort
      val digits = suffix.removePrefix(":")
      if (digits.length == suffix.length || !digits.all { it in '0'..'9' }) return null
      return digits.toIntOrNull()?.takeIf { it <= MAX_PORT }
    }
  }
}
