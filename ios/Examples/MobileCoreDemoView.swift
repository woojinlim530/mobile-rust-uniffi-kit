import SwiftUI

public struct MobileCoreDemoView: View {
    @StateObject private var vm: MobileCoreViewModel
    @State private var query = "16KB"
    @State private var cryptoStatus = "Tap Encrypt & Verify"

    public init(masterKey: Data = Data("0123456789abcdef0123456789abcdef".utf8)) {
        let model = try! MobileCoreViewModel(masterKey: masterKey)
        _vm = StateObject(wrappedValue: model)
    }

    public var body: some View {
        NavigationStack {
            List {
                Section("Rust Core Metrics") {
                    if let m = vm.metrics {
                        Text("Version: \(m.crateVersion)")
                        Text("Indexed Docs: \(m.indexedDocs) · Syncs: \(m.syncRuns) · Crypto Ops: \(m.cryptoOps)")
                    }
                }

                Section("Pure-Rust AEAD Crypto") {
                    Text(cryptoStatus).font(.caption)
                    Button("Encrypt & Decrypt Secret") {
                        do {
                            let roundtrip = try vm.encryptAndVerifyDemo(plaintext: "ios-token-12345")
                            cryptoStatus = "Verified: \(roundtrip)"
                        } catch {
                            cryptoStatus = "Failed: \(error.localizedDescription)"
                        }
                    }
                }

                Section("Async Tokio Sync & Fuzzy Search") {
                    Button("Run Async Batch Sync + Index") {
                        Task {
                            await vm.runOfflineSync(
                                local: [
                                    SyncRecord(
                                        id: "doc-1",
                                        payloadJson: #"{"note":"Android 16KB page size guide"}"#,
                                        updatedAtMs: 1000,
                                        revision: 1,
                                        deviceId: "iphone",
                                        tombstone: false
                                    )
                                ],
                                remote: [
                                    SyncRecord(
                                        id: "doc-1",
                                        payloadJson: #"{"note":"Android 16KB page size guide (updated)"}"#,
                                        updatedAtMs: 2000,
                                        revision: 2,
                                        deviceId: "mac",
                                        tombstone: false
                                    )
                                ]
                            )
                            vm.searchOffline(query: query)
                        }
                    }
                    TextField("Search query", text: $query)
                    ForEach(vm.lastSearchHits, id: \.id) { hit in
                        VStack(alignment: .leading) {
                            Text(hit.title).font(.headline)
                            Text("Score: \(hit.score, specifier: "%.2f")").font(.caption)
                        }
                    }
                }
            }
            .navigationTitle("MobileRust Core")
        }
    }
}
