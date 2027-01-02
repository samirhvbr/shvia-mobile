import Foundation
import Tauri

private struct Request: Decodable {
  let key: String
  let value: String?
}

private struct ReadResult: Encodable {
  let found: Bool
  let value: String?
}

final class ShviaDraftsPlugin: Plugin {
  private static let storage = DispatchQueue(label: "cloud.blue3.shvia.drafts.storage")

  private func perform(_ invoke: Invoke, operation: @escaping (DraftStore, Request) throws -> ReadResult?) {
    Self.storage.async {
      do {
        let request = try invoke.parseArgs(Request.self)
        if let result = try operation(DraftStore(), request) {
          invoke.resolve(result)
        } else {
          invoke.resolve()
        }
      } catch {
        invoke.reject("Draft service unavailable")
      }
    }
  }

  @objc public func read(_ invoke: Invoke) {
    perform(invoke) { store, request in
      let value = try store.read(request.key)
      return ReadResult(found: value != nil, value: value)
    }
  }

  @objc public func write(_ invoke: Invoke) {
    perform(invoke) { store, request in
      guard let value = request.value else { throw DraftError.unavailable }
      try store.write(request.key, value: value)
      return nil
    }
  }

  @objc public func remove(_ invoke: Invoke) {
    perform(invoke) { store, request in
      try store.remove(request.key)
      return nil
    }
  }

  @objc public func redeem(_ invoke: Invoke) {
    DraftExchange.start(invoke)
  }
}

@_cdecl("init_plugin_shvia_drafts")
func initPluginShviaDrafts() -> Plugin {
  ShviaDraftsPlugin()
}
