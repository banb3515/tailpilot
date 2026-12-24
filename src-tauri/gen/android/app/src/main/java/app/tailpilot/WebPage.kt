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
     * 보인다. 그때는 목록 화면에서도 화면이 켜져 있고, 기록 정리와 뒤로 가기로 대화상자 닫기가 빠진다.
     */
    const val LAUNCHER_HOST = "tauri.localhost"

    fun of(url: String?): WebPage {
      val origin = WebOrigin.of(url) ?: return OTHER
      return if (origin.host == LAUNCHER_HOST) LAUNCHER else VIEWER
    }
  }
}
