import CryptoKit
import Foundation
import Security

enum DraftError: Error { case unavailable }

// Accessed only on the plugin's serial storage queue. The installation UUID
// lives in the protected container. A Keychain item left by a previous
// installation cannot identify the key for a fresh container.
struct DraftStore {
  private static let service = "cloud.blue3.shvia.drafts.v1"
  private static let maxValue = 4 * 1024 * 1024
  private let directory: URL
  private let files = FileManager.default

  init() throws {
    let support = try FileManager.default.url(
      for: .applicationSupportDirectory, in: .userDomainMask,
      appropriateFor: nil, create: true)
    let root = support.appendingPathComponent("shvia-drafts-v1", isDirectory: true)
    let attributes: [FileAttributeKey: Any] = [.protectionKey: FileProtectionType.complete]
    try FileManager.default.createDirectory(
      at: root, withIntermediateDirectories: true, attributes: attributes)
    try FileManager.default.setAttributes(attributes, ofItemAtPath: root.path)
    try Self.excludeFromBackup(root)
    directory = root
  }

  private static func excludeFromBackup(_ location: URL) throws {
    var url = location
    var flags = URLResourceValues()
    flags.isExcludedFromBackup = true
    try url.setResourceValues(flags)
  }

  private func file(_ account: String) throws -> URL {
    guard account.utf8.count == 64, account.utf8.allSatisfy({
      (48...57).contains($0) || (97...102).contains($0)
    }) else { throw DraftError.unavailable }
    return directory.appendingPathComponent(account + ".vault")
  }

  private func readFile(_ url: URL, limit: Int) throws -> Data? {
    // A locked or unreadable directory must never look like an empty store.
    let names = try files.contentsOfDirectory(atPath: directory.path)
    guard names.contains(url.lastPathComponent) else { return nil }
    let attributes = try files.attributesOfItem(atPath: url.path)
    guard attributes[.type] as? FileAttributeType == .typeRegular,
          let size = attributes[.size] as? NSNumber, (1...limit).contains(size.intValue)
    else { throw DraftError.unavailable }
    let bytes = try Data(contentsOf: url)
    guard bytes.count == size.intValue else { throw DraftError.unavailable }
    return bytes
  }

  private func save(_ data: Data, at url: URL) throws {
    // The directory is already excluded before creating even a temporary file.
    try data.write(to: url, options: [.atomic, .completeFileProtection])
    try Self.excludeFromBackup(url)
  }

  private func installationKey(create: Bool) throws -> SymmetricKey {
    let marker = directory.appendingPathComponent("installation")
    let account: String
    let service: [String: Any] = [
      kSecClass as String: kSecClassGenericPassword,
      kSecAttrService as String: Self.service,
      kSecAttrSynchronizable as String: false
    ]
    let hasVaults = try files.contentsOfDirectory(atPath: directory.path).contains { $0.hasSuffix(".vault") }

    if let data = try readFile(marker, limit: 36) {
      guard let value = String(data: data, encoding: .utf8),
            UUID(uuidString: value)?.uuidString == value else { throw DraftError.unavailable }
      account = value
    } else {
      guard create, !hasVaults else { throw DraftError.unavailable }
      let status = SecItemDelete(service as CFDictionary)
      guard status == errSecSuccess || status == errSecItemNotFound else { throw DraftError.unavailable }
      account = UUID().uuidString
      try save(Data(account.utf8), at: marker)
    }

    var item = service
    item[kSecAttrAccount as String] = account
    var query = item
    query[kSecReturnData as String] = true
    query[kSecMatchLimit as String] = kSecMatchLimitOne
    var result: CFTypeRef?
    let status = SecItemCopyMatching(query as CFDictionary, &result)
    if status == errSecSuccess {
      guard let bytes = result as? Data, bytes.count == 32 else { throw DraftError.unavailable }
      return SymmetricKey(data: bytes)
    }
    guard status == errSecItemNotFound, create, !hasVaults else { throw DraftError.unavailable }
    let key = SymmetricKey(size: .bits256)
    item[kSecAttrAccessible as String] = kSecAttrAccessibleWhenUnlockedThisDeviceOnly
    item[kSecValueData as String] = key.withUnsafeBytes { Data($0) }
    guard SecItemAdd(item as CFDictionary, nil) == errSecSuccess else { throw DraftError.unavailable }
    return key
  }

  private func aad(_ account: String) -> Data { Data("shvia-drafts-v1:\(account)".utf8) }

  func read(_ account: String) throws -> String? {
    let url = try file(account)
    // CryptoKit's combined representation has a 12-byte nonce and a 16-byte tag.
    guard let bytes = try readFile(url, limit: Self.maxValue + 28) else { return nil }
    let box = try AES.GCM.SealedBox(combined: bytes)
    let data = try AES.GCM.open(box, using: installationKey(create: false), authenticating: aad(account))
    guard !data.isEmpty, data.count <= Self.maxValue, let value = String(data: data, encoding: .utf8)
    else { throw DraftError.unavailable }
    return value
  }

  func write(_ account: String, value: String) throws {
    let url = try file(account)
    guard (1...Self.maxValue).contains(value.utf8.count) else { throw DraftError.unavailable }
    let box = try AES.GCM.seal(Data(value.utf8), using: installationKey(create: true), authenticating: aad(account))
    guard let bytes = box.combined else { throw DraftError.unavailable }
    try save(bytes, at: url)
  }

  func remove(_ account: String) throws {
    let url = try file(account)
    if try files.contentsOfDirectory(atPath: directory.path).contains(url.lastPathComponent) {
      try files.removeItem(at: url)
    }
  }
}
