package app.tailpilot

/**
 * 다운로드를 시작하는 호출을 감싸, 시작하지 못한 것을 예외 대신 값으로 돌려준다.
 *
 * 시스템의 다운로드 관리자는 꺼져 있거나 저장할 곳을 만들 수 없을 때 버전마다 다른 예외를 던지고, 문서에
 * 없는 것도 있다. API 36 에뮬레이터에서 다운로드 제공자(「다운로드 관리자」 앱)를 끄면
 * `setDestinationInExternalPublicDir` 가 NullPointerException 을 냈다. 다운로드는 화면(UI) 스레드에서
 * 시작하므로 하나라도 새면 앱이 죽는다. 그래서 실행 중 예외는 종류를 가리지 않고 돌려준다.
 */
internal object DownloadStart {
  /** 시작했으면 `null`, 시작하지 못했으면 그때의 예외. */
  fun failureOf(start: () -> Unit): RuntimeException? =
    try {
      start()
      null
    } catch (e: RuntimeException) {
      e
    }
}
