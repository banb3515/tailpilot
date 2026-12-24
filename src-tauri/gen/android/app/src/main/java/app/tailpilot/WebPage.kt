package app.tailpilot

/**
 * WebView 하나가 목록 화면과 호스트의 Viewer 를 오간다(docs/ARCHITECTURE.md 3절).
 * 지금 보이는 페이지가 어느 쪽인지 주소만 보고 가린다.
 */
internal enum class WebPage {
  /** 앱에 들어 있는 목록 화면. */
  LAUNCHER,

  /** 호스트가 내려준 페이지. Viewer 이거나, 그 호스트에 닿지 못해 뜬 오류 화면이다. */
  VIEWER,

  /** 빈 페이지처럼 웹 주소가 아닌 것. */
  OTHER;

  companion object {
    /**
     * Tauri 가 Android 에서 앱에 든 화면을 내주는 호스트 이름.
     * `tauri android dev` 로 띄운 개발 빌드만은 목록 화면을 개발 서버 주소에서 받으므로 [VIEWER] 로
     * 보인다. 그때는 목록 화면에서도 화면이 켜져 있고 기록 정리가 빠진다.
     */
    private const val LAUNCHER_HOST = "tauri.localhost"

    private val WEB_PREFIXES = listOf("http://", "https://")
    private val AUTHORITY_END = charArrayOf('/', '?', '#')

    fun of(url: String?): WebPage {
      val host = webHost(url) ?: return OTHER
      return if (host == LAUNCHER_HOST) LAUNCHER else VIEWER
    }

    /** `http(s)` 주소의 호스트 이름(소문자, 끝의 점 제거). 웹 주소가 아니거나 호스트가 없으면 `null`. */
    private fun webHost(url: String?): String? {
      if (url == null) return null
      val prefix = WEB_PREFIXES.firstOrNull { url.startsWith(it, ignoreCase = true) } ?: return null
      val rest = url.substring(prefix.length)
      val end = rest.indexOfAny(AUTHORITY_END)
      val authority = if (end < 0) rest else rest.substring(0, end)
      val hostAndPort = authority.substringAfterLast('@')
      // IPv6 는 대괄호 안에 콜론이 있으므로 포트를 떼기 전에 따로 가른다.
      val host =
        if (hostAndPort.startsWith("[")) hostAndPort.substringBefore(']') + "]"
        else hostAndPort.substringBefore(':')
      return host.lowercase().trimEnd('.').ifEmpty { null }
    }
  }
}
