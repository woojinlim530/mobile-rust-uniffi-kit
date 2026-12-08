package dev.mobilerust.core

import android.util.Log
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import uniffi.mobile_core.ConflictPolicy
import uniffi.mobile_core.EngineMetrics
import uniffi.mobile_core.LogLevel
import uniffi.mobile_core.LogSink
import uniffi.mobile_core.MobileCoreClient
import uniffi.mobile_core.SearchDoc
import uniffi.mobile_core.SearchHit
import uniffi.mobile_core.SyncMergeResult
import uniffi.mobile_core.SyncRecord

class AndroidLogcatSink(private val tag: String = "MobileRustCore") : LogSink {
    override fun log(level: LogLevel, target: String, message: String) {
        val line = "[$target] $message"
        when (level) {
            LogLevel.DEBUG -> Log.d(tag, line)
            LogLevel.INFO -> Log.i(tag, line)
            LogLevel.WARN -> Log.w(tag, line)
            LogLevel.ERROR -> Log.e(tag, line)
        }
    }
}

/**
 * Idiomatic Kotlin Coroutines facade over UniFFI `MobileCoreClient`.
 */
class MobileCoreBridge(
    masterKey: ByteArray,
    maxIndexDocs: UInt = 1000u,
    logSink: LogSink = AndroidLogcatSink(),
) {
    private val client = MobileCoreClient(masterKey, maxIndexDocs, logSink)

    suspend fun sealAndOpenDemo(plaintext: ByteArray, aad: ByteArray = "android-v1".toByteArray()): ByteArray =
        withContext(Dispatchers.Default) {
            val sealed = client.sealPayload("session-key", plaintext, aad)
            client.openPayload(sealed, aad)
        }

    suspend fun syncAndIndex(
        local: List<SyncRecord>,
        remote: List<SyncRecord>,
        policy: ConflictPolicy = ConflictPolicy.LAST_WRITE_WINS,
    ): SyncMergeResult = client.syncAndIndexAsync(local, remote, policy)

    suspend fun upsertDocuments(docs: List<SearchDoc>): UInt =
        withContext(Dispatchers.Default) { client.upsertDocuments(docs) }

    suspend fun searchOffline(query: String, limit: UInt = 20u): List<SearchHit> =
        withContext(Dispatchers.Default) { client.search(query, limit) }

    fun metrics(): EngineMetrics = client.metrics()
}
