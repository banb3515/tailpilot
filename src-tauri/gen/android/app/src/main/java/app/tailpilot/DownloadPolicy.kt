package app.tailpilot

/**
 * Viewer 에서 받아도 되는 파일인지 가린다. 데스크톱의 규칙(`src-tauri/src/viewer/desktop.rs` 의 `handle_download`)과 같다.
 * 지금 보고 있는 호스트가 자기 출처에서 내주는 파일만 받는다.
 */
internal object DownloadPolicy {
  /**
   * `downloadUrl` 은 WebView 가 받으려던 파일의 주소(다른 곳으로 넘겨졌으면 마지막 주소),
   * `pageUrl` 은 지금 WebView 에 떠 있는 페이지의 주소다.
   *
   * `blob:` 이나 `data:` 처럼 다시 요청할 수 없는 주소도 거절한다. 호스트(TailRemote)는 파일을
   * `/api/files/download` 로 내주므로 쓰이지 않는다.
   */
  fun allows(downloadUrl: String?, pageUrl: String?): Boolean {
    if (WebPage.of(pageUrl) != WebPage.VIEWER) return false
    val wanted = WebOrigin.of(downloadUrl) ?: return false
    return wanted == WebOrigin.of(pageUrl)
  }
}
