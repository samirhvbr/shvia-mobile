package cloud.blue3.shvia

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertSame
import org.junit.Test

class WebViewSlotTest {
  private data class View(val id: String = "main")
  private val original = View()
  private val slot = WebViewSlot<View, String>().apply { current = original }

  @Test fun lifecycleLosesAccessBeforeDestructionAndRecovery() {
    val steps = mutableListOf<String>()
    slot.discard(original, {
      assertNull(slot.current)
      steps.add("disposed")
    }, {
      assertNull(slot.current)
      steps.add("prompt")
    })
    assertEquals(listOf("disposed", "prompt"), steps)
  }

  @Test fun staleCallbackDisposesOnlyTheOldInstanceEvenWhenIdsMatch() {
    val replacement = View()
    slot.current = replacement
    var calls = 0
    slot.discard(original, { calls++ }, { error("Unexpected recovery") })
    assertEquals(1, calls)
    assertSame(replacement, slot.current)
  }

  @Test fun replacementDuringDisposalCannotBeCoveredByAnOldPrompt() {
    val replacement = View()
    slot.discard(original, { slot.current = replacement }, { error("Unexpected recovery") })
    assertSame(replacement, slot.current)
  }

  @Test fun latePermissionAndPickerResultsCannotReachADestroyedView() {
    slot.permissionListener = { error("Camera permission outlived its view") }
    slot.activityListener = { error("Picker outlived its view") }
    slot.discard(original, {
      slot.permissionResult(true)
      slot.activityResult("during destruction")
    }, {})
    slot.current = View()
    slot.permissionResult(true)
    slot.activityResult("after retry")
  }

  @Test fun staleLossPreservesCurrentResultsAndEachResultIsDeliveredOnce() {
    slot.current = View()
    val results = mutableListOf<String>()
    slot.permissionListener = { results.add("permission=$it") }
    slot.activityListener = { results.add("picker=$it") }
    slot.discard(original, {}, { error("Unexpected recovery") })
    repeat(2) {
      slot.permissionResult(true)
      slot.activityResult("ok")
    }
    assertEquals(listOf("permission=true", "picker=ok"), results)
  }
}
