// swift-tools-version:5.5
import PackageDescription

let package = Package(
  name: "tauri-plugin-shvia-drafts",
  platforms: [
    .iOS(.v15)
  ],
  products: [
    .library(
      name: "tauri-plugin-shvia-drafts",
      type: .static,
      targets: ["tauri-plugin-shvia-drafts"])
  ],
  dependencies: [
    .package(name: "Tauri", path: "../.tauri/tauri-api")
  ],
  targets: [
    .target(
      name: "tauri-plugin-shvia-drafts",
      dependencies: [
        .byName(name: "Tauri")
      ],
      path: "Sources")
  ]
)
