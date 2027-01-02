package {{package}}

// Activity lifecycle callbacks must stop using a failed view before it is destroyed.
internal class WebViewSlot<T : Any, R> {
    var permissionListener: ((Boolean?) -> Unit)? = null
    var activityListener: ((R?) -> Unit)? = null
    var current: T? = null
        set(value) {
            if (field !== value) {
                permissionListener = null
                activityListener = null
            }
            field = value
        }

    fun permissionResult(granted: Boolean) {
        val listener = permissionListener
        permissionListener = null
        listener?.invoke(granted)
    }

    fun activityResult(result: R) {
        val listener = activityListener
        activityListener = null
        listener?.invoke(result)
    }

    fun discard(view: T, dispose: () -> Unit, onLoss: () -> Unit) {
        val active = current === view
        if (active) current = null
        dispose()
        if (active && current == null) onLoss()
    }
}
