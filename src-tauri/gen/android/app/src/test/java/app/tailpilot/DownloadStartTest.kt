package app.tailpilot

import org.junit.Assert.assertNull
import org.junit.Assert.assertSame
import org.junit.Assert.assertThrows
import org.junit.Test

class DownloadStartTest {
  @Test
  fun aStartThatReturnsIsNotAFailure() {
    var isStarted = false

    val failure = DownloadStart.failureOf { isStarted = true }

    assertNull(failure)
    assertSame(true, isStarted)
  }

  /**
   * 다운로드 제공자가 꺼진 API 36 에뮬레이터에서 `setDestinationInExternalPublicDir` 가 NullPointerException 을
   * 냈고, 잡는 목록에 없어서 앱이 죽었다. 어떤 실행 중 예외든 밖으로 새지 않아야 한다.
   */
  @Test
  fun anyRuntimeExceptionIsHandedBackInsteadOfThrown() {
    val errors =
      listOf(
        NullPointerException("ContentProviderClient.call on a null object"),
        IllegalArgumentException("Unknown URL content://downloads/my_downloads"),
        IllegalStateException("Unable to create directory"),
        SecurityException("not allowed"),
        UnsupportedOperationException("no download manager"),
      )

    for (error in errors) {
      assertSame(error.javaClass.simpleName, error, DownloadStart.failureOf { throw error })
    }
  }

  /** 메모리 부족 같은 오류는 「시작하지 못함」으로 바꾸지 않는다. */
  @Test
  fun errorsThatAreNotRuntimeExceptionsStillPropagate() {
    val error = OutOfMemoryError("test")

    val thrown = assertThrows(OutOfMemoryError::class.java) { DownloadStart.failureOf { throw error } }

    assertSame(error, thrown)
  }
}
