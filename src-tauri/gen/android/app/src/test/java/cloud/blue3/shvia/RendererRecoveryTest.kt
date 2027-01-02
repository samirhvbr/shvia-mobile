package cloud.blue3.shvia

import android.content.Intent
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Test

class RendererRecoveryTest {
  private val picker = PickerReturn()
  private val recovery = RendererRecovery(picker)

  @Test fun aLossOnlyShowsOnePromptAndNeverRestartsByItself() {
    var prompts = 0
    var restarts = 0
    recovery.retry { restarts++ }
    repeat(2) { recovery.onLoss { prompts++ } }
    assertEquals(1, prompts)
    assertEquals(0, restarts)
  }

  @Test fun retryIsExplicitAndSingleUseEvenDuringRecreation() {
    var restarts = 0
    recovery.onLoss {}
    recovery.retry {
      restarts++
      recovery.retry { restarts++ }
    }
    recovery.onLoss { error("The retiring Activity must not show another prompt") }
    recovery.retry { restarts++ }
    assertEquals(1, restarts)
  }

  @Test fun lossCancelsAnAlreadyMatchedPickerResultBeforeShowingThePrompt() {
    picker.launched(Intent.ACTION_OPEN_DOCUMENT, 7, 100L)
    picker.result(7)
    recovery.onLoss { assertFalse(picker.consume(110L)) }
  }

  @Test fun lateResultsCannotPermitAnUnlockedResume() {
    picker.launched(Intent.ACTION_GET_CONTENT, 12, 100L)
    recovery.onLoss {}
    picker.result(12)
    assertFalse(picker.consume(120L))
    recovery.retry {
      picker.launched(Intent.ACTION_CREATE_DOCUMENT, 13, 130L)
      picker.result(13)
      assertFalse(picker.consume(140L))
    }
  }
}
