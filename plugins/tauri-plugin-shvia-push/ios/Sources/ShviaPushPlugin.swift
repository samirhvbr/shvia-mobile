// Push remoto (APNs) do ShvIA Mobile.
//
// O app iOS gerado pelo Tauri não tem AppDelegate em Swift — o delegate é uma
// classe ObjC criada pelo tao em runtime, e ela NÃO implementa os seletores de
// push. Por isso este plugin os ADICIONA via `class_addMethod` (adição, não
// swizzle) no `load()`, antes de qualquer `registerForRemoteNotifications`.
// Whoever answers for the notices is set earlier, in `init()`: see there.
//
// Eventos sobem ao Rust por um `Channel` (registrado via comando `watchToken`):
//   {"type":"token","token":"<hex>"}   — device token do APNs
//   {"type":"route","route":"/..."}    — tap em notificação (userInfo.route)
//   {"type":"error","message":"..."}   — falha de registro
// O Rust injeta o token na página remota; a página nunca fala com este plugin.

import Tauri
import UIKit
import UserNotifications
import WebKit

struct WatchArgs: Decodable {
  let channel: Channel
}

struct SettingsArgs: Decodable {
  let register: Bool
}

class ShviaPushPlugin: Plugin, UNUserNotificationCenterDelegate {
  // O bloco C do class_addMethod não captura `self` do plugin diretamente —
  // referência estática (há um único plugin por app).
  static weak var shared: ShviaPushPlugin?

  // The pending approval (shvia-web, App\Services\Push\ApprovalNotice): the category of the notice and its one button.
  private static let approvalCategory = "SHVIA_APPROVAL"
  private static let denyAction = "SHVIA_DENY"
  // Where the button reports. The notice brings only the path: an address in a notification never chooses the server.
  private static let server = "https://ai.shvia.org"

  private var tokenChannel: Channel?
  private var lastToken: String?
  private var lastError: String?
  // Notification callbacks can precede the creation of the WebView and its channel.
  private let routeLock = NSLock()
  private var pendingRoutes: [(path: String, tapped: Date)] = []

  /// Tauri creates the plugin before iOS finishes launching the app, and calls `load` only when there is a web view. An app that
  /// was closed is woken by the button of a notice with no screen at all, so `load` never runs then: whoever answers for the
  /// notices has to be here, or iOS has nobody to give the tap to and «Negar» does nothing, in silence. Apple asks for the same:
  /// the delegate before the app finishes launching.
  override init() {
    super.init()
    ShviaPushPlugin.shared = self
    let center = UNUserNotificationCenter.current()
    center.delegate = self
    // Refusing asks for the phone to be unlocked. Approving is not here: it is on the page, behind the lock and the sign-in.
    let deny = UNNotificationAction(
      identifier: ShviaPushPlugin.denyAction, title: words("Negar", "Deny"),
      options: [.destructive, .authenticationRequired])
    center.setNotificationCategories([
      UNNotificationCategory(
        identifier: ShviaPushPlugin.approvalCategory, actions: [deny], intentIdentifiers: [], options: [])
    ])
  }

  // Asking Apple for the device token needs the page, which receives it.
  @objc public override func load(webview: WKWebView) {
    injectAppDelegateHooks()
  }

  private func words(_ portuguese: String, _ english: String) -> String {
    return (Locale.preferredLanguages.first ?? "pt").hasPrefix("pt") ? portuguese : english
  }

  /// Adiciona `didRegisterForRemoteNotifications.../didFail...` na classe do
  /// AppDelegate do tao. `class_addMethod` retorna false se o seletor já
  /// existir (ex.: uma futura versão do tao implementá-lo) — nesse caso NÃO
  /// sobrescrevemos e registramos o erro, para o problema aparecer no canal em
  /// vez de sumir silenciosamente.
  private func injectAppDelegateHooks() {
    guard let delegate = UIApplication.shared.delegate else { return }
    let cls: AnyClass = type(of: delegate)

    let didRegisterSel = sel_registerName("application:didRegisterForRemoteNotificationsWithDeviceToken:")
    let didRegisterBlock: @convention(block) (AnyObject, UIApplication, NSData) -> Void = { _, _, tokenData in
      let hex = (tokenData as Data).map { String(format: "%02.2hhx", $0) }.joined()
      ShviaPushPlugin.shared?.deliverToken(hex)
    }
    let addedRegister = class_addMethod(
      cls, didRegisterSel, imp_implementationWithBlock(didRegisterBlock as Any), "v@:@@")

    let didFailSel = sel_registerName("application:didFailToRegisterForRemoteNotificationsWithError:")
    let didFailBlock: @convention(block) (AnyObject, UIApplication, NSError) -> Void = { _, _, error in
      ShviaPushPlugin.shared?.deliverError(error.localizedDescription)
    }
    let addedFail = class_addMethod(
      cls, didFailSel, imp_implementationWithBlock(didFailBlock as Any), "v@:@@")

    if !addedRegister || !addedFail {
      deliverError("AppDelegate do tao já implementa os seletores de push — plugin precisa migrar de class_addMethod para swizzle")
    }
  }

  private func deliverToken(_ hex: String) {
    // Buffer only until the channel attaches. Rust owns the live token and
    // drops it when Settings denies access or a permission check fails.
    routeLock.lock()
    let channel = tokenChannel
    lastToken = channel == nil ? hex : nil
    lastError = nil
    routeLock.unlock()
    try? channel?.send(["type": "token", "token": hex])
  }

  private func deliverError(_ message: String) {
    routeLock.lock()
    let channel = tokenChannel
    lastToken = nil
    lastError = channel == nil ? message : nil
    routeLock.unlock()
    try? channel?.send(["type": "error", "message": message])
  }

  private func deliverRoute(_ route: String) {
    let prefix = "/aprovacao/"
    guard route.hasPrefix(prefix), UUID(uuidString: String(route.dropFirst(prefix.count))) != nil
    else { return }

    routeLock.lock()
    if let channel = tokenChannel {
      routeLock.unlock()
      channel.send(["type": "route", "route": route, "ageMs": 0] as JsonObject)
      return
    }
    defer { routeLock.unlock() }
    let now = Date()
    pendingRoutes.removeAll { now.timeIntervalSince($0.tapped) >= 600 }
    if pendingRoutes.contains(where: { $0.path == route }) { return }
    if pendingRoutes.count == 8 { pendingRoutes.removeFirst() }
    pendingRoutes.append((route, now))
  }

  /// Attach the channel and hand over each distinct tap once. Rust owns the
  /// remaining wait for a signed-in, unlocked page.
  @objc public func watchToken(_ invoke: Invoke) throws {
    let args = try invoke.parseArgs(WatchArgs.self)
    routeLock.lock()
    tokenChannel = args.channel
    let token = lastToken
    let error = lastError
    lastToken = nil
    lastError = nil
    let taps = pendingRoutes
    pendingRoutes.removeAll()
    routeLock.unlock()

    if let t = token { try? args.channel.send(["type": "token", "token": t]) }
    if let e = error { try? args.channel.send(["type": "error", "message": e]) }
    for tap in taps {
      let age = Date().timeIntervalSince(tap.tapped)
      guard age >= 0, age < 600 else { continue }
      args.channel.send(["type": "route", "route": tap.path, "ageMs": Int(age * 1000)] as JsonObject)
    }
    invoke.resolve()
  }

  private func granted(_ invoke: Invoke, register: Bool) {
    if register {
      DispatchQueue.main.async {
        UIApplication.shared.registerForRemoteNotifications()
      }
    }
    invoke.resolve(["status": "granted"])
  }

  /// Only the first eligible page load may request permission.
  @objc public func requestPermission(_ invoke: Invoke) throws {
    UNUserNotificationCenter.current().requestAuthorization(options: [.alert, .badge, .sound]) { granted, error in
      if error != nil {
        invoke.reject("Notification authorization failed")
      } else if granted {
        self.granted(invoke, register: true)
      } else {
        invoke.resolve(["status": "denied"])
      }
    }
  }

  /// Returning from Settings must never display another authorization prompt.
  @objc public func readPermission(_ invoke: Invoke) throws {
    let args = try invoke.parseArgs(SettingsArgs.self)
    UNUserNotificationCenter.current().getNotificationSettings { settings in
      switch settings.authorizationStatus {
      case .authorized, .provisional, .ephemeral:
        self.granted(invoke, register: args.register)
      case .denied:
        invoke.resolve(["status": "denied"])
      case .notDetermined:
        invoke.resolve(["status": "undetermined"])
      @unknown default:
        invoke.reject("Unknown notification authorization status")
      }
    }
  }

  // Notificação chegando com o app em PRIMEIRO plano: mostra mesmo assim
  // (banner + som) — sem isto o push some quando o usuário está no app.
  public func userNotificationCenter(
    _ center: UNUserNotificationCenter,
    willPresent notification: UNNotification,
    withCompletionHandler completionHandler: @escaping (UNNotificationPresentationOptions) -> Void
  ) {
    if #available(iOS 14.0, *) {
      completionHandler([.banner, .sound, .badge])
    } else {
      completionHandler([.alert, .sound, .badge])
    }
  }

  // Tap na notificação: extrai a rota do payload (`data.route` no servidor
  // vira `userInfo["route"]` aqui) e sobe pro Rust navegar.
  public func userNotificationCenter(
    _ center: UNUserNotificationCenter,
    didReceive response: UNNotificationResponse,
    withCompletionHandler completionHandler: @escaping () -> Void
  ) {
    // UIKit works on the answer: off the main thread it can end the app as it opens.
    let done = { DispatchQueue.main.async { completionHandler() } }
    let userInfo = response.notification.request.content.userInfo
    if response.actionIdentifier == ShviaPushPlugin.denyAction {
      deny(userInfo, done)
      return
    }
    if let route = userInfo["route"] as? String {
      deliverRoute(route)
    }
    done()
  }

  /// The «Negar» button. iOS runs it with the app in the background, and gives it until `done`. The address was signed by the
  /// server for this request and this phone, and only refuses: no session and no credential of the person is used or kept.
  private func deny(_ userInfo: [AnyHashable: Any], _ done: @escaping () -> Void) {
    let route = userInfo["route"] as? String
    guard let path = userInfo["deny"] as? String, path.hasPrefix("/push/aprovacao/"),
      let url = URL(string: ShviaPushPlugin.server + path)
    else {
      tellNotDenied(nil, route)
      done()
      return
    }
    var request = URLRequest(url: url, cachePolicy: .reloadIgnoringLocalCacheData, timeoutInterval: 20)
    request.httpMethod = "POST"
    request.setValue("application/json", forHTTPHeaderField: "Accept")
    URLSession(configuration: .ephemeral).dataTask(with: request) { data, response, _ in
      let refused = (response as? HTTPURLResponse)?.statusCode != 200
      let answer = refused ? nil : (try? JSONSerialization.jsonObject(with: data ?? Data())) as? [String: Any]
      let state = answer?["estado"] as? String
      DispatchQueue.main.async {
        if state != "negado" { self.tellNotDenied(state, route) }
        done()
      }
    }.resume()
  }

  /// The person tapped «Negar» and the agent was not stopped by it: say so, and let the tap open the request.
  private func tellNotDenied(_ state: String?, _ route: String?) {
    let content = UNMutableNotificationContent()
    content.title = words("Não foi negado pelo aviso", "Not denied from the notification")
    switch state {
    case "ja_decidido": content.body = words("Este pedido já tinha sido decidido.", "This request had already been decided.")
    case "expirado": content.body = words("Este pedido expirou.", "This request has expired.")
    default: content.body = words("Toque para abrir o pedido e decidir.", "Tap to open the request and decide.")
    }
    content.sound = .default
    if let route = route { content.userInfo = ["route": route] }
    UNUserNotificationCenter.current().add(
      UNNotificationRequest(identifier: UUID().uuidString, content: content, trigger: nil))
  }
}

@_cdecl("init_plugin_shvia_push")
func initPluginShviaPush() -> Plugin {
  return ShviaPushPlugin()
}
