package app.tailpilot

import org.junit.Assert.assertEquals
import org.junit.Test

class WidgetTilesTest {
  /** 모양마다, 줄 수마다, 가장 낮은 높이와 잰 크기에서 나오는 높이 몇 가지마다, OS 줄이 있고 없고마다 하나씩. */
  private val looks: List<TileLook> =
    TileStyle.values().flatMap { style ->
      (1..2).flatMap { lines ->
        listOf(56, 59, 83, 168, 253).flatMap { height ->
          listOf(true, false).map { showsOs -> TileLook(style, lines, height, showsOs) }
        }
      }
    }

  @Test
  fun everyTileLookSurvivesTheTripThroughTheAddress() {
    for (look in looks) {
      assertEquals(look, WidgetTiles.decode(WidgetTiles.encode(look)))
    }
  }

  @Test
  fun differentLooksGetDifferentAddresses() {
    // 주소가 같으면 홈 화면이 같은 목록으로 보고 앞의 모양을 그대로 쓴다. 높이만 달라도 다른 목록이어야 한다.
    val addresses = looks.map(WidgetTiles::encode)

    assertEquals(addresses.size, addresses.toSet().size)
  }

  @Test
  fun theAddressSaysEverythingTheTileNeeds() {
    assertEquals(
      "tailpilot-widget://tiles/roomy/2/83/os",
      WidgetTiles.encode(TileLook(TileStyle.ROOMY, nameLines = 2, heightDp = 83, showsOs = true)),
    )
    assertEquals(
      "tailpilot-widget://tiles/compact/1/56/name",
      WidgetTiles.encode(TileLook(TileStyle.COMPACT, nameLines = 1, heightDp = 56, showsOs = false)),
    )
  }

  @Test
  fun anAddressThatCannotBeReadFallsBackToTheWideTile() {
    val broken =
      listOf(
        null,
        "",
        "tailpilot-widget://tiles/",
        "tailpilot-widget://tiles/huge/1",
        "https://desk.tail1234.ts.net/full/1",
        "tailpilot-widget://tiles/full/x",
        "tailpilot-widget://tiles/full/1/tall/os",
        "tailpilot-widget://tiles/full/1/83/maybe",
        "tailpilot-widget://tiles/full/1//os",
      )
    for (address in broken) {
      assertEquals(address, WidgetTiles.DEFAULT, WidgetTiles.decode(address))
    }
    // 읽을 수 없을 때의 타일은 전과 같은 56dp 의 넓은 타일이다.
    assertEquals(TileLook(TileStyle.FULL, nameLines = 1, heightDp = 56, showsOs = true), WidgetTiles.DEFAULT)
  }

  @Test
  fun anAddressFromBeforeTilesCouldGrowIsStillRead() {
    // 앱을 새로 깔아도 홈 화면은 앞서 받은 주소로 목록 서비스에 붙을 수 있다. 그 주소에는 높이와 OS 줄이 없다.
    assertEquals(
      TileLook(TileStyle.FULL, nameLines = 1, heightDp = 56, showsOs = true),
      WidgetTiles.decode("tailpilot-widget://tiles/full/1"),
    )
    assertEquals(
      TileLook(TileStyle.COMPACT, nameLines = 2, heightDp = 56, showsOs = false),
      WidgetTiles.decode("tailpilot-widget://tiles/compact/2"),
    )
    // 높이까지만 적힌 주소도 읽는다. OS 줄은 그 모양의 기본대로다.
    assertEquals(
      TileLook(TileStyle.FULL, nameLines = 1, heightDp = 80, showsOs = true),
      WidgetTiles.decode("tailpilot-widget://tiles/full/1/80"),
    )
  }

  @Test
  fun numbersOutOfRangeAreBroughtBackIntoIt() {
    // 줄 수는 타일에 들어가는 만큼으로 맞춘다.
    assertEquals(
      TileLook(TileStyle.COMPACT, nameLines = 2, heightDp = 56, showsOs = false),
      WidgetTiles.decode("tailpilot-widget://tiles/compact/9"),
    )
    // 높이는 56dp 보다 낮아지지 않고, 말이 안 되게 큰 값은 상한에서 자른다.
    assertEquals(56, WidgetTiles.decode("tailpilot-widget://tiles/full/1/9/os").heightDp)
    assertEquals(56, WidgetTiles.decode("tailpilot-widget://tiles/full/1/-40/os").heightDp)
    assertEquals(WidgetTiles.MAX_HEIGHT_DP, WidgetTiles.decode("tailpilot-widget://tiles/full/1/999999/os").heightDp)
    assertEquals(600, WidgetTiles.decode("tailpilot-widget://tiles/stacked/2/600/os").heightDp)
  }
}
