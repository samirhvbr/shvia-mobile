package cloud.blue3.shvia

import android.Manifest
import android.content.pm.PackageManager
import android.os.SystemClock
import android.util.Log
import android.view.ViewGroup
import android.webkit.WebView
import android.widget.Button
import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.filters.SdkSuppress
import androidx.test.platform.app.InstrumentationRegistry
import java.util.concurrent.atomic.AtomicBoolean
import org.junit.Assert.assertNotSame
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Assume.assumeTrue
import org.junit.Test
import org.junit.runner.RunWith

// Run only on an isolated DEV installation with a multiprocess WebView.
@RunWith(AndroidJUnit4::class)
@SdkSuppress(minSdkVersion = 29)
class RendererExitTest {
  @Test fun rendererExitKeepsTheAppAliveAndRetryBuildsANewView() {
    val context = InstrumentationRegistry.getInstrumentation().targetContext
    assumeTrue(context.packageName == "cloud.blue3.shvia.dev")
    val offline = context.checkSelfPermission(Manifest.permission.INTERNET) == PackageManager.PERMISSION_DENIED
    // Closing the last Activity exits Tao's process before JUnit can report.
    // Run this test alone with waitForActivitiesToComplete=false. Android tears
    // down the instrumented process after reporting the result.
    val scenario = ActivityScenario.launch(MainActivity::class.java)
    if (offline) scenario.awaitLocalShell()
    lateinit var first: WebView
    scenario.await("a running WebView renderer") { activity ->
      val view = activity.webView() ?: return@await false
      if (view.url.isNullOrEmpty()) return@await false
      val process = view.webViewRenderProcess ?: return@await false
      if (!process.terminate()) return@await false
      first = view
      true
    }
    Log.i("ShviaRendererTest", "Renderer termination requested")
    scenario.await("native recovery after renderer exit") { activity ->
      val retry = activity.findViewById<Button>(R.id.retry_webview) ?: return@await false
      assertNull(first.parent)
      assertNull(activity.webView())
      assertTrue(retry.isEnabled && retry.performClick())
      true
    }
    Log.i("ShviaRendererTest", "Native recovery shown and retry tapped")
    scenario.await("a new WebView after manual retry") { activity ->
      val next = activity.webView() ?: return@await false
      assertNotSame(first, next)
      assertNull(activity.findViewById<Button>(R.id.retry_webview))
      !next.url.isNullOrEmpty() && next.webViewRenderProcess != null
    }
    if (offline) scenario.awaitLocalShell()
    Log.i("ShviaRendererTest", "Replacement WebView ready")
  }

  private fun ActivityScenario<MainActivity>.awaitLocalShell() {
    val loaded = AtomicBoolean(false)
    await("the local ShvIA document") { activity ->
      val view = activity.webView() ?: return@await false
      if (loaded.get()) return@await true
      view.evaluateJavascript(
        "document.readyState === 'complete' && !!document.getElementById('bootstrap')"
      ) { result -> if (result == "true") loaded.set(true) }
      false
    }
    Log.i("ShviaRendererTest", "Local ShvIA document loaded")
  }

  private fun MainActivity.webView(): WebView? =
    findViewById<ViewGroup>(android.R.id.content).getChildAt(0) as? WebView

  private fun ActivityScenario<MainActivity>.await(label: String, ready: (MainActivity) -> Boolean) {
    val deadline = SystemClock.elapsedRealtime() + 120_000L
    while (SystemClock.elapsedRealtime() < deadline) {
      var found = false
      onActivity { found = ready(it) }
      if (found) return
      SystemClock.sleep(250)
    }
    error("Timed out waiting for $label")
  }
}
