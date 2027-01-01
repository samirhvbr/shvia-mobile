import Foundation
import Tauri

private struct Exchange: Decodable {
  let origin: String
  let ticket: String
}

private struct Proof: Encodable {
  let value: String
}

// One short-lived session per exchange. Its serial delegate queue bounds the
// response even if the server sends chunks with no Content-Length.
final class DraftExchange: NSObject, URLSessionDataDelegate {
  private let invoke: Invoke
  private var accepted = false
  private var data = Data()
  private static let limit = 1024
  private static let origins = ["https://ai.shvia.org", "https://ia.shvia.org", "https://ia.blue3.com.br"]

  private init(_ invoke: Invoke) {
    self.invoke = invoke
    super.init()
  }

  static func start(_ invoke: Invoke) {
    do {
      let args = try invoke.parseArgs(Exchange.self)
      guard origins.contains(args.origin), args.ticket.utf8.count == 64,
            args.ticket.utf8.allSatisfy({
              (48...57).contains($0) || (97...102).contains($0) || (65...70).contains($0)
            }),
            let url = URL(string: args.origin + "/api/v1/mobile/drafts/redeem")
      else { throw DraftError.unavailable }
      var request = URLRequest(url: url, cachePolicy: .reloadIgnoringLocalCacheData, timeoutInterval: 8)
      request.httpMethod = "POST"
      request.httpShouldHandleCookies = false
      request.setValue("application/json", forHTTPHeaderField: "Accept")
      request.setValue("application/json", forHTTPHeaderField: "Content-Type")
      request.httpBody = try JSONEncoder().encode(["ticket": args.ticket])

      let config = URLSessionConfiguration.ephemeral
      config.httpCookieStorage = nil
      config.httpShouldSetCookies = false
      config.httpCookieAcceptPolicy = .never
      config.urlCredentialStorage = nil
      config.urlCache = nil
      config.timeoutIntervalForRequest = 8
      config.timeoutIntervalForResource = 8
      let session = URLSession(configuration: config, delegate: DraftExchange(invoke), delegateQueue: nil)
      session.dataTask(with: request).resume()
      session.finishTasksAndInvalidate()
    } catch {
      invoke.reject("Draft service unavailable")
    }
  }

  func urlSession(_ session: URLSession, task: URLSessionTask,
                  willPerformHTTPRedirection response: HTTPURLResponse,
                  newRequest request: URLRequest, completionHandler: @escaping (URLRequest?) -> Void) {
    completionHandler(nil)
  }

  func urlSession(_ session: URLSession, dataTask: URLSessionDataTask,
                  didReceive response: URLResponse, completionHandler: @escaping (URLSession.ResponseDisposition) -> Void) {
    accepted = (response as? HTTPURLResponse)?.statusCode == 200
      && response.expectedContentLength <= Int64(Self.limit)
    completionHandler(accepted ? .allow : .cancel)
  }

  func urlSession(_ session: URLSession, dataTask: URLSessionDataTask, didReceive bytes: Data) {
    guard accepted, bytes.count <= Self.limit - data.count else {
      accepted = false
      dataTask.cancel()
      return
    }
    data.append(bytes)
  }

  func urlSession(_ session: URLSession, task: URLSessionTask, didCompleteWithError error: Error?) {
    guard error == nil, accepted, !data.isEmpty, let value = String(data: data, encoding: .utf8),
          (try? JSONSerialization.jsonObject(with: data)) is [String: Any]
    else {
      invoke.reject("Draft service unavailable")
      return
    }
    invoke.resolve(Proof(value: value))
  }
}
