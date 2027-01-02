package cloud.blue3.shvia.drafts

import android.app.Activity
import app.tauri.annotation.Command
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Invoke
import app.tauri.plugin.JSObject
import app.tauri.plugin.Plugin
import java.net.CookieHandler
import java.net.URL
import java.util.concurrent.Executors
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicBoolean
import java.util.concurrent.atomic.AtomicReference
import javax.net.ssl.HttpsURLConnection
import org.json.JSONObject

private const val FAILURE = "Draft service unavailable"

@TauriPlugin
class ShviaDraftsPlugin(activity: Activity) : Plugin(activity) {
    private val context = activity.applicationContext
    private val store by lazy { DraftStore(context) }

    companion object {
        // Serialization also covers activity recreation. No UI thread waits on disk or network.
        private val storage = Executors.newSingleThreadExecutor()
        private val exchanges = Executors.newSingleThreadExecutor()
        private val timer = Executors.newSingleThreadScheduledExecutor()
    }

    private fun perform(invoke: Invoke, operation: (String, JSObject) -> JSObject?) {
        storage.execute {
            try {
                val args = invoke.getArgs()
                val result = operation(args.get("key") as String, args)
                if (result == null) invoke.resolve() else invoke.resolve(result)
            } catch (_: Exception) {
                invoke.reject(FAILURE)
            }
        }
    }

    @Command
    fun read(invoke: Invoke) = perform(invoke) { account, _ ->
        val value = store.read(account)
        JSObject().apply {
            put("found", value != null)
            if (value != null) put("value", value)
        }
    }

    @Command
    fun write(invoke: Invoke) = perform(invoke) { account, args ->
        store.write(account, args.get("value") as String)
        null
    }

    @Command
    fun remove(invoke: Invoke) = perform(invoke) { account, _ ->
        store.remove(account)
        null
    }

    @Command
    fun redeem(invoke: Invoke) {
        val done = AtomicBoolean()
        val active = AtomicReference<HttpsURLConnection>()
        // A connection/read timeout alone would allow a slow response to
        // exceed the total deadline. Reply exactly once even on cancellation.
        val timeout = timer.schedule({
            if (done.compareAndSet(false, true)) {
                invoke.reject(FAILURE)
                active.get()?.disconnect()
            }
        }, 8, TimeUnit.SECONDS)
        exchanges.execute {
            try {
                if (done.get()) return@execute
                val args = invoke.getArgs()
                val origin = args.get("origin") as String
                val ticket = args.get("ticket") as String
                checkExchange(origin, ticket)
                // HttpURLConnection has no per-request cookie jar switch.
                // Decline rather than share or mutate any global cookie jar.
                check(CookieHandler.getDefault() == null)
                val connection = URL("$origin/api/v1/mobile/drafts/redeem").openConnection() as HttpsURLConnection
                active.set(connection)
                val body = JSONObject().put("ticket", ticket).toString().encodeToByteArray()
                connection.apply {
                    instanceFollowRedirects = false
                    useCaches = false
                    allowUserInteraction = false
                    connectTimeout = 8000
                    readTimeout = 8000
                    requestMethod = "POST"
                    doOutput = true
                    setRequestProperty("Accept", "application/json")
                    setRequestProperty("Content-Type", "application/json")
                    setFixedLengthStreamingMode(body.size)
                }
                if (done.get()) return@execute
                connection.outputStream.use { it.write(body) }
                check(connection.responseCode == 200)
                val value = connection.inputStream.use { proofBody(it) }
                JSONObject(value)
                val result = JSObject().apply { put("value", value) }
                if (done.compareAndSet(false, true)) invoke.resolve(result)
            } catch (_: Exception) {
                if (done.compareAndSet(false, true)) invoke.reject(FAILURE)
            } finally {
                timeout.cancel(false)
                active.getAndSet(null)?.disconnect()
            }
        }
    }
}
