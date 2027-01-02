package cloud.blue3.shvia

import android.content.Intent
import android.provider.MediaStore
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class PickerReturnTest {
  @Test fun onlyThePickerResultCanSkipOneResume() {
    listOf(Intent.ACTION_GET_CONTENT, Intent.ACTION_OPEN_DOCUMENT, Intent.ACTION_CREATE_DOCUMENT,
      MediaStore.ACTION_IMAGE_CAPTURE, MediaStore.ACTION_VIDEO_CAPTURE).forEach { action ->
      val picker = PickerReturn()
      picker.launched(action, 42, 100L)
      picker.result(42)
      assertTrue(action, picker.consume(160L))
      assertFalse(action, picker.consume(161L))
    }
  }

  @Test fun noResultOrUnrelatedResultRequiresTheLock() {
    val picker = PickerReturn()
    picker.launched(Intent.ACTION_GET_CONTENT, 12, 40L)
    assertFalse(picker.consume(60L))
    picker.result(12)
    assertFalse(picker.consume(65L))
    picker.launched(Intent.ACTION_GET_CONTENT, 12, 70L)
    picker.result(13)
    assertFalse(picker.consume(100L))
  }

  @Test fun noLaunchOrOtherActivityCannotSpareTheLock() {
    val picker = PickerReturn()
    picker.result(12)
    assertFalse(picker.consume(1L))
    picker.launched(Intent.ACTION_VIEW, 12, 2L)
    picker.result(12)
    assertFalse(picker.consume(3L))
    picker.launched(Intent.ACTION_GET_CONTENT, -1, 4L)
    picker.result(-1)
    assertFalse(picker.consume(5L))
  }

  @Test fun expiryAndOverlappingLaunchesFailClosed() {
    val picker = PickerReturn()
    picker.launched(Intent.ACTION_CREATE_DOCUMENT, 42, 10L)
    picker.result(42)
    assertFalse(picker.consume(600_010L))
    picker.launched(Intent.ACTION_GET_CONTENT, 53, 1L)
    picker.launched(Intent.ACTION_VIEW, 54, 2L)
    picker.result(53)
    assertFalse(picker.consume(4L))
  }
}
