package app.tailpilot

/**
 * 화면에서 생긴 일을 듣는 쪽(셸)에 넘긴다. 듣는 쪽이 아직 없으면 마지막 것 하나를 들고 있다가 넘긴다.
 *
 * 앱 바로 가기로 앱을 처음 켜면 화면이 인텐트를 받을 때 셸은 아직 듣고 있지 않다. 그 요청을 잃지 않으려는
 * 것이다. 그 전의 일은 뒤의 일로 덮어쓴다(마지막으로 고른 장치만 연다).
 *
 * 화면(UI) 스레드에서만 쓴다.
 */
internal class HeldEvents<E : Any> {
  private var listener: ((E) -> Unit)? = null
  private var held: E? = null

  /** 듣는 쪽을 붙인다. 들고 있던 일이 있으면 바로 넘긴다. */
  fun listen(listener: (E) -> Unit) {
    this.listener = listener
    held?.let(listener)
    held = null
  }

  fun send(event: E) {
    val listener = listener
    if (listener == null) held = event else listener(event)
  }
}
