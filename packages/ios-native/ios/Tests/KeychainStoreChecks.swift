import Foundation

// Run against the real macOS Security framework with an isolated random service.
// Device Keychain behavior remains a separate iPhone acceptance check.
@main struct KeychainStoreChecks {
    static func expect(_ value: Bool) { precondition(value) }
    static func main() throws {
        let service = "brush.test." + UUID().uuidString
        let store = KeychainSessionStore(service: service, account: "session")
        let other = KeychainSessionStore(service: service, account: "other")
        defer { try? store.clear(); try? other.clear() }
        expect(try store.read() == nil)
        try store.write("first")
        expect(try store.read() == "first")
        expect(try other.read() == nil)
        try store.write("second")
        expect(try store.read() == "second")
        do {
            try store.write(String(repeating: "字", count: 2000))
            preconditionFailure("Oversized record accepted")
        } catch SessionStoreError.invalidRecord {}
        expect(try store.read() == "second")
        try store.clear()
        try store.clear()
        expect(try store.read() == nil)
        print("Keychain: empty, write, update, isolation, size limit, clear checks passed")
    }
}
