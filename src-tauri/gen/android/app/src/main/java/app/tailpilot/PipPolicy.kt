package app.tailpilot

/** 작은 창(PIP)의 가로세로 비. */
internal data class AspectRatio(val width: Int, val height: Int)

/**
 * 원격 화면을 보다가 앱을 벗어날 때 작은 창(PIP)으로 남길지 정하는 규칙(docs/ARCHITECTURE.md 8절).
 * 화면을 건드리지 않는 계산만 둔다.
 */
internal object PipPolicy {
  /** 작은 창의 모양을 앱이 정해 줄 수 있게 된 버전(Android 8.0). 그 아래에서는 쓰지 않는다. */
  const val MIN_SDK = 26

  /** 앱이 부르지 않아도, 홈으로 나갈 때 시스템이 스스로 작은 창으로 바꿔 주는 버전(Android 12). */
  const val AUTO_ENTER_SDK = 31

  /** 원격 화면의 크기를 아직 모를 때 쓰는 모양. 컴퓨터 화면은 거의 가로로 길다. */
  val DEFAULT_ASPECT = AspectRatio(16, 9)

  // Android 가 받는 가장 넓은 모양은 2.39:1 이고, 가장 좁은 모양은 그 역수다. 벗어난 값을 주면 예외가 난다.
  private const val WIDEST_WIDTH = 239
  private const val WIDEST_HEIGHT = 100

  /**
   * 지금 앱을 벗어나면 작은 창으로 남길 것인가.
   *
   * 호스트의 문서가 떴다는 것은 셸이 알려 준다([isHostDocumentShown]). 그 소식은 화면보다 늦게 올 수 있어서
   * 지금 주소가 호스트의 것인지도 같이 본다([page]). 목록 화면은 어느 쪽으로도 작은 창이 되지 않는다.
   */
  fun shouldOffer(
    isHostDocumentShown: Boolean,
    page: WebPage,
    isSettingOn: Boolean,
    sdkInt: Int,
    deviceSupportsPip: Boolean,
  ): Boolean =
    isSettingOn &&
      isHostDocumentShown &&
      page == WebPage.VIEWER &&
      deviceSupportsPip &&
      sdkInt >= MIN_SDK

  /**
   * 손대지 않아도 화면이 꺼지지 않게 창에 표시를 걸 것인가. 원격 화면이 화면을 채우고 있을 때만이다.
   * 작은 창에서는 걸지 않는다. 그래도 영상이 나오는 작은 창은 화면을 켜 둔다(`MainActivity.keepScreenOn`).
   */
  fun keepsScreenOn(page: WebPage, isInPip: Boolean): Boolean = page == WebPage.VIEWER && !isInPip

  /** 시스템이 스스로 작은 창으로 바꿔 주는가. 아니면 앱이 벗어나는 순간에 직접 부른다. */
  fun entersByItself(sdkInt: Int): Boolean = sdkInt >= AUTO_ENTER_SDK

  /**
   * 원격 화면의 크기에 맞춘 작은 창의 모양. 크기를 모르면 [DEFAULT_ASPECT] 이고,
   * Android 가 받지 않는 모양은 받는 것 가운데 가장 가까운 것으로 바꾼다.
   */
  fun aspectRatio(width: Int, height: Int): AspectRatio {
    if (width <= 0 || height <= 0) return DEFAULT_ASPECT
    val wide = width.toLong() * WIDEST_HEIGHT
    val tall = height.toLong() * WIDEST_HEIGHT
    return when {
      wide > height.toLong() * WIDEST_WIDTH -> AspectRatio(WIDEST_WIDTH, WIDEST_HEIGHT)
      tall > width.toLong() * WIDEST_WIDTH -> AspectRatio(WIDEST_HEIGHT, WIDEST_WIDTH)
      else -> AspectRatio(width, height)
    }
  }
}
