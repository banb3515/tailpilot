package app.tailpilot

/**
 * 위젯의 일을 그 자리에 가둔다(docs/ARCHITECTURE.md 8절의 「홈 화면 위젯」). 화면을 건드리지 않는 계산만 둔다.
 *
 * 위젯의 리시버와 일꾼 스레드는 앱과 같은 프로세스에서 돈다. 거기서 새어 나간 예외는 프로세스를 끝내고,
 * 보고 있던 원격 화면(작은 창 포함)도 같이 끊긴다. 그리고 한 단계가 실패했다고 뒤의 단계를 건너뛰면
 * 붙잡아 둔 브로드캐스트를 놓지 못해 시스템이 앱을 응답 없음으로 처리한다.
 */
internal object WidgetWork {
  /**
   * [steps] 를 차례로 돌린다. 한 단계가 실패하면 [onFailure] 에 알리고 다음 단계로 넘어간다.
   *
   * 받는 것은 예외(`Exception`)와, 네이티브 라이브러리를 쓸 수 없을 때의 오류(`LinkageError`: 라이브러리가 없거나
   * 함수 이름이 어긋났거나, 읽어 들이다 실패한 클래스를 다시 썼다)다. 메모리 부족 같은 그 밖의 오류는 받지 않는다.
   * 멈추라는 요청(`InterruptedException`)을 받았으면 스레드의 그 표시를 되돌려 둔다.
   */
  fun runAll(onFailure: (Throwable) -> Unit, vararg steps: () -> Unit) {
    for (step in steps) {
      try {
        step()
      } catch (e: InterruptedException) {
        Thread.currentThread().interrupt()
        onFailure(e)
      } catch (e: Exception) {
        onFailure(e)
      } catch (e: LinkageError) {
        onFailure(e)
      }
    }
  }

  /** [read] 의 값을 돌려준다. 읽지 못하면 [onFailure] 에 알리고 `null` 을 돌려준다. 받는 것은 [runAll] 과 같다. */
  fun <T> valueOrNull(onFailure: (Throwable) -> Unit, read: () -> T): T? {
    var value: T? = null
    runAll(onFailure, { value = read() })
    return value
  }
}
