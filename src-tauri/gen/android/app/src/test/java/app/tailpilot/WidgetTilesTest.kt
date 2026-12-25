package app.tailpilot

import org.junit.Assert.assertEquals
import org.junit.Test

class WidgetTilesTest {
  @Test
  fun everyTileLookSurvivesTheTripThroughTheAddress() {
    for (style in TileStyle.values()) {
      for (lines in 1..2) {
        val look = TileLook(style, lines)
        assertEquals(look, WidgetTiles.decode(WidgetTiles.encode(look)))
      }
    }
  }

  @Test
  fun differentLooksGetDifferentAddresses() {
    // 주소가 같으면 홈 화면이 같은 목록으로 보고 앞의 모양을 그대로 쓴다.
    val addresses =
      TileStyle.values().flatMap { style -> (1..2).map { WidgetTiles.encode(TileLook(style, it)) } }

    assertEquals(addresses.size, addresses.toSet().size)
  }

  @Test
  fun anAddressThatCannotBeReadFallsBackToTheWideTile() {
    for (address in listOf(null, "", "tailpilot-widget://tiles/", "tailpilot-widget://tiles/huge/1", "https://desk.tail1234.ts.net/full/1", "tailpilot-widget://tiles/full/x")) {
      assertEquals(address, WidgetTiles.DEFAULT, WidgetTiles.decode(address))
    }
    // 줄 수는 타일에 들어가는 만큼으로 맞춘다.
    assertEquals(TileLook(TileStyle.COMPACT, 2), WidgetTiles.decode("tailpilot-widget://tiles/compact/9"))
  }
}
