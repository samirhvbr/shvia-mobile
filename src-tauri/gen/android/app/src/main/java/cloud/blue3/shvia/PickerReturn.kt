package cloud.blue3.shvia

import android.content.Intent
import android.provider.MediaStore

// One MainActivity, one trip to a system picker. Nothing survives Activity recreation.
// The system result may be OK or cancelled. The request code identifies both outcomes.
internal class PickerReturn {
  private var request: Int? = null
  private var launchedAt = 0L
  private var returned = false

  fun launched(action: String?, code: Int, now: Long) {
    returned = false
    request = when (action) {
      Intent.ACTION_GET_CONTENT, Intent.ACTION_OPEN_DOCUMENT, Intent.ACTION_CREATE_DOCUMENT,
      MediaStore.ACTION_IMAGE_CAPTURE, MediaStore.ACTION_VIDEO_CAPTURE -> code.takeIf { it >= 0 }
      else -> null
    }
    launchedAt = now
  }

  fun result(code: Int) {
    returned = request == code
    request = null
  }

  fun consume(now: Long): Boolean {
    val skip = returned && now - launchedAt in 0L until 600_000L
    request = null
    returned = false
    return skip
  }
}
