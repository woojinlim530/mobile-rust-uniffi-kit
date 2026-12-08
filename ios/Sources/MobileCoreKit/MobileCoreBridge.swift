import Foundation
import OSLog

/// Routes logs emitted from Rust (`mobile_core`) directly into Apple's unified OSLog system.
public final class AppleOSLogSink: LogSink, @unchecked Sendable {
    private let logger = Logger(subsystem: "dev.mobilerust.core", category: "RustCore")

    public init() {}

    public func log(level: LogLevel, target: String, message: String) {
        switch level {
        case .debug:
            logger.debug("[\(target, privacy: .public)] \(message, privacy: .public)")
        case .info:
            logger.info("[\(target, privacy: .public)] \(message, privacy: .public)")
        case .warn:
            logger.warning("[\(target, privacy: .public)] \(message, privacy: .public)")
        case .error:
            logger.error("[\(target, privacy: .public)] \(message, privacy: .public)")
        }
    }
}

/// Thread-safe high-level facade wrapping UniFFI-generated `MobileCoreClient`.
@MainActor
public final class MobileCoreViewModel: ObservableObject {
    @Published public private(set) var metrics: EngineMetrics?
    @Published public private(set) var lastSearchHits: [SearchHit] = []
    @Published public private(set) var lastError: String?

    private let client: MobileCoreClient

    public init(masterKey: Data, maxDocs: UInt32 = 1000) throws {
        self.client = try MobileCoreClient(
            masterKey: masterKey,
            maxIndexDocs: maxDocs,
            logSink: AppleOSLogSink()
        )
        self.metrics = try? client.metrics()
    }

    public func encryptAndVerifyDemo(plaintext: String) throws -> String {
        let data = Data(plaintext.utf8)
        let aad = Data("ios-vault-v1".utf8)
        let sealed = try client.sealPayload(keyId: "session-key", plaintext: data, aad: aad)
        let opened = try client.openPayload(sealed: sealed, aad: aad)
        self.metrics = try? client.metrics()
        return String(decoding: opened, as: UTF8.self)
    }

    public func runOfflineSync(local: [SyncRecord], remote: [SyncRecord]) async {
        do {
            _ = try await client.syncAndIndexAsync(
                local: local,
                remote: remote,
                policy: .lastWriteWins
            )
            self.metrics = try client.metrics()
            self.lastError = nil
        } catch {
            self.lastError = error.localizedDescription
        }
    }

    public func searchOffline(query: String, limit: UInt32 = 20) {
        do {
            self.lastSearchHits = try client.search(query: query, limit: limit)
            self.metrics = try client.metrics()
            self.lastError = nil
        } catch {
            self.lastError = error.localizedDescription
        }
    }
}
