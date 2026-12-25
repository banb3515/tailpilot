package app.tailpilot

import androidx.annotation.Keep

/**
 * 앱이 떠 있지 않아도 장치를 다시 확인하는 네이티브 함수(docs/ARCHITECTURE.md 8절의 「홈 화면 위젯」).
 *
 * 앱의 네이티브 라이브러리를 같이 쓴다. 라이브러리를 읽어 들이는 것만으로는 아무것도 시작되지 않는다. 앱(Tauri)은
 * 화면이 만들어질 때 따로 시작한다. 이 함수는 화면도 앱 상태도 쓰지 않고, 넘겨받은 폴더의 `hosts.json` 을 읽기만 한다.
 * 이름은 Rust 쪽(`android_widget.rs`)의 내보낸 함수와 글자까지 같아야 한다.
 */
@Keep
internal object WidgetNative {
  init {
    System.loadLibrary("tailpilot_lib")
  }

  /**
   * [dataDir] 은 앱 데이터 폴더(`Context.getDataDir()`), [limitMillis] 는 기다릴 시간의 한도다.
   * 답은 JSON 이다: `{ status: "ok", checkedAt, entries: [{ id, label, os }] }`, `{ status: "timedOut" }`,
   * `{ status: "failed", reason }`. 한도까지 부른 스레드를 붙잡으므로 화면(UI) 스레드에서 부르지 않는다.
   */
  @JvmStatic external fun refresh(dataDir: String, limitMillis: Long): String?
}
