package cloud.blue3.shvia

import android.content.Intent
import android.os.Bundle
import android.os.SystemClock
import android.widget.Button
import androidx.activity.enableEdgeToEdge
import androidx.annotation.Keep

class MainActivity : TauriActivity() {
  private val picker = PickerReturn()
  private val recovery = RendererRecovery(picker)

  override fun onCreate(savedInstanceState: Bundle?) {
    enableEdgeToEdge()
    super.onCreate(savedInstanceState)
  }

  override fun onWebViewLost() {
    if (isFinishing || isDestroyed) return
    recovery.onLoss {
      setPickerReturn(false)
      setContentView(R.layout.webview_recovery)
      findViewById<Button>(R.id.retry_webview).setOnClickListener { button ->
        if (!isFinishing && !isDestroyed) {
          recovery.retry {
            button.isEnabled = false
            // Wry recreates the original local shell, which runs the lock before navigation.
            recreate()
          }
        }
      }
    }
  }

  // Both Wry's file input and Tauri's save dialog use AndroidX activity-result launchers.
  // Observe the actual launch, after it succeeds. Leave all result handling to the launcher.
  @Suppress("DEPRECATION", "OVERRIDE_DEPRECATION")
  override fun startActivityForResult(intent: Intent, requestCode: Int, options: Bundle?) {
    super.startActivityForResult(intent, requestCode, options)
    picker.launched(intent.action, requestCode, SystemClock.elapsedRealtime())
  }

  @Suppress("DEPRECATION", "OVERRIDE_DEPRECATION")
  override fun onActivityResult(requestCode: Int, resultCode: Int, data: Intent?) {
    picker.result(requestCode)
    super.onActivityResult(requestCode, resultCode, data)
  }

  override fun onNewIntent(intent: Intent) {
    // A new launch of the app is a separate entry even if a picker was open.
    picker.consume(SystemClock.elapsedRealtime())
    super.onNewIntent(intent)
  }

  @Keep private external fun setPickerReturn(matched: Boolean)

  override fun onResume() {
    // Wry posts the Rust Resumed event inside super.onResume().
    setPickerReturn(picker.consume(SystemClock.elapsedRealtime()))
    super.onResume()
  }
}
