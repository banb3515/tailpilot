package app.tailpilot

import java.lang.ref.WeakReference

/**
 * 지금 살아 있는 화면(액티비티)을 가리킨다.
 *
 * Tauri 는 Kotlin 플러그인을 앱이 뜰 때 한 번만 만들고 그때의 액티비티를 넘긴다. 매니페스트에 적지 못한
 * 구성 변경으로 액티비티가 다시 만들어지면 플러그인은 사라진 액티비티를 들고 있게 된다. 창을 건드리는
 * 명령은 그 액티비티 대신 여기서 지금 화면을 찾는다.
 *
 * 화면(UI) 스레드에서만 쓴다.
 */
internal class CurrentScreen<T : Any> {
  private var screen: WeakReference<T>? = null

  fun get(): T? = screen?.get()

  /** 화면이 만들어질 때 부른다. */
  fun attach(created: T) {
    screen = WeakReference(created)
  }

  /** 화면이 사라질 때 부른다. 그 사이에 새 화면이 붙었으면 그대로 둔다. */
  fun detach(destroyed: T) {
    if (screen?.get() === destroyed) screen = null
  }
}
