package cloud.blue3.shvia

// One instance per Activity. A fresh local shell gets its own recovery state.
internal class RendererRecovery(private val picker: PickerReturn) {
  private enum class State { ACTIVE, WAITING, RESTARTING }
  private var state = State.ACTIVE

  fun onLoss(show: () -> Unit) {
    if (state != State.ACTIVE) return
    state = State.WAITING
    picker.retire()
    show()
  }

  fun retry(recreate: () -> Unit) {
    if (state != State.WAITING) return
    state = State.RESTARTING
    recreate()
  }
}
