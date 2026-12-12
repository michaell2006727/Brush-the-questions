// swift-tools-version:5.5
import PackageDescription

let package = Package(
    name: "tauri-plugin-brush-ios",
    platforms: [.iOS(.v15)],
    products: [.library(name: "tauri-plugin-brush-ios", type: .static, targets: ["tauri-plugin-brush-ios"])],
    dependencies: [.package(name: "Tauri", path: "../.tauri/tauri-api")],
    targets: [.target(name: "tauri-plugin-brush-ios", dependencies: [.byName(name: "Tauri")], path: "Sources")]
)
