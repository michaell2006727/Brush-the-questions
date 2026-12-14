import Foundation
import Security
import Tauri
import UIKit
import UniformTypeIdentifiers

private struct WriteArgs: Decodable { let value: String }

/// Credentials never cross into JavaScript: the Rust auth commands own the token.
final class CredentialsPlugin: Plugin, UIDocumentPickerDelegate {
    private var selection: Invoke?
    private var store: KeychainSessionStore {
        KeychainSessionStore(service: Bundle.main.bundleIdentifier ?? "com.brushquestions.authpreview",
                             account: "brush.auth.session.v1")
    }

    @objc public func read(_ invoke: Invoke) {
        do { invoke.resolve(["value": try store.read() as Any? ?? NSNull()]) }
        catch { invoke.reject("SECURE_STORAGE") }
    }

    @objc public func write(_ invoke: Invoke) throws {
        let args = try invoke.parseArgs(WriteArgs.self)
        do { try store.write(args.value); invoke.resolve(["value": NSNull()]) }
        catch { invoke.reject("SECURE_STORAGE") }
    }

    @objc public func clear(_ invoke: Invoke) {
        do { try store.clear(); invoke.resolve(["value": NSNull()]) }
        catch { invoke.reject("SECURE_STORAGE") }
    }

    // iOS apps are dismissed by the user; no process termination API is called.
    @objc public func finish(_ invoke: Invoke) { invoke.resolve(["value": NSNull()]) }

    @objc public func pickImportDocument(_ invoke: Invoke) {
        DispatchQueue.main.async {
            guard self.selection == nil, let controller = self.manager.viewController,
                  controller.presentedViewController == nil else {
                invoke.reject("UNAVAILABLE"); return
            }
            self.selection = invoke
            let picker = UIDocumentPickerViewController(forOpeningContentTypes: [.item], asCopy: true)
            picker.allowsMultipleSelection = false
            picker.delegate = self
            controller.present(picker, animated: true)
        }
    }

    func documentPickerWasCancelled(_ controller: UIDocumentPickerViewController) {
        let invoke = selection; selection = nil
        invoke?.resolve(["canceled": true])
    }

    func documentPicker(_ controller: UIDocumentPickerViewController, didPickDocumentsAt urls: [URL]) {
        guard let invoke = selection else { return }
        selection = nil
        guard let url = urls.first else { invoke.resolve(["canceled": true]); return }
        DispatchQueue.global(qos: .userInitiated).async {
            let scoped = url.startAccessingSecurityScopedResource()
            defer { if scoped { url.stopAccessingSecurityScopedResource() } }
            do {
                let maxBytes = 10 * 1024 * 1024
                let file = try FileHandle(forReadingFrom: url)
                defer { try? file.close() }
                // Bound allocation even for an oversized or changing provider file.
                var data = Data()
                while data.count <= maxBytes {
                    let chunk = try file.read(upToCount: min(8192, maxBytes + 1 - data.count)) ?? Data()
                    if chunk.isEmpty { break }
                    data.append(chunk)
                }
                var response: [String: Any] = ["filename": url.lastPathComponent, "size": data.count]
                if data.count <= maxBytes { response["data"] = data.base64EncodedString() }
                invoke.resolve(response)
            } catch { invoke.reject("UNAVAILABLE") }
        }
    }
}

@_cdecl("init_plugin_brush_ios")
public func initPlugin() -> Plugin { CredentialsPlugin() }
