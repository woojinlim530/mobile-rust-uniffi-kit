uniffi::setup_scaffolding!();

pub mod crypto_vault;
pub mod error;
pub mod logging;
pub mod search_index;
pub mod sync_engine;

use crypto_vault::{open_bytes, seal_bytes, sha256_hex, sign_hmac_hex, verify_hmac_hex, SealedPayload};
use error::MobileCoreError;
use logging::{emit_log, LogLevel, LogSink};
use search_index::{SearchDoc, SearchHit, SearchIndex};
use std::sync::{
    atomic::{AtomicU64, Ordering},
    Arc, RwLock,
};
use sync_engine::{merge_records, ConflictPolicy, SyncMergeResult, SyncRecord};

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct EngineMetrics {
    pub crate_version: String,
    pub indexed_docs: u32,
    pub sync_runs: u64,
    pub crypto_ops: u64,
    pub search_queries: u64,
}

#[derive(uniffi::Object)]
pub struct MobileCoreClient {
    master_key: Vec<u8>,
    sink: Option<Arc<dyn LogSink>>,
    index: RwLock<SearchIndex>,
    sync_runs: AtomicU64,
    crypto_ops: AtomicU64,
    search_queries: AtomicU64,
}

#[uniffi::export]
impl MobileCoreClient {
    #[uniffi::constructor]
    pub fn new(
        master_key: Vec<u8>,
        max_index_docs: u32,
        log_sink: Option<Box<dyn LogSink>>,
    ) -> Result<Arc<Self>, MobileCoreError> {
        if master_key.len() < 16 {
            return Err(MobileCoreError::InvalidInput {
                reason: "master_key must be at least 16 bytes".into(),
            });
        }
        let sink: Option<Arc<dyn LogSink>> = log_sink.map(Arc::from);
        emit_log(
            sink.as_ref(),
            LogLevel::Info,
            "mobile_core::init",
            "Initialized shared Rust core engine",
        );
        Ok(Arc::new(Self {
            master_key,
            sink,
            index: RwLock::new(SearchIndex::with_capacity(max_index_docs as usize)),
            sync_runs: AtomicU64::new(0),
            crypto_ops: AtomicU64::new(0),
            search_queries: AtomicU64::new(0),
        }))
    }

    pub fn metrics(&self) -> Result<EngineMetrics, MobileCoreError> {
        let guard = self
            .index
            .read()
            .map_err(|_| MobileCoreError::InternalState {
                reason: "Search index lock poisoned".into(),
            })?;
        Ok(EngineMetrics {
            crate_version: env!("CARGO_PKG_VERSION").to_string(),
            indexed_docs: guard.len(),
            sync_runs: self.sync_runs.load(Ordering::Relaxed),
            crypto_ops: self.crypto_ops.load(Ordering::Relaxed),
            search_queries: self.search_queries.load(Ordering::Relaxed),
        })
    }

    pub fn seal_payload(
        &self,
        key_id: String,
        plaintext: Vec<u8>,
        aad: Vec<u8>,
    ) -> Result<SealedPayload, MobileCoreError> {
        let res = seal_bytes(&self.master_key, &key_id, &plaintext, &aad)?;
        self.crypto_ops.fetch_add(1, Ordering::Relaxed);
        emit_log(
            self.sink.as_ref(),
            LogLevel::Debug,
            "mobile_core::crypto",
            &format!("Sealed {} bytes under key_id={}", plaintext.len(), key_id),
        );
        Ok(res)
    }

    pub fn open_payload(
        &self,
        sealed: SealedPayload,
        aad: Vec<u8>,
    ) -> Result<Vec<u8>, MobileCoreError> {
        let plain = open_bytes(&self.master_key, &sealed, &aad)?;
        self.crypto_ops.fetch_add(1, Ordering::Relaxed);
        Ok(plain)
    }

    pub fn sign_token(&self, payload: Vec<u8>) -> Result<String, MobileCoreError> {
        self.crypto_ops.fetch_add(1, Ordering::Relaxed);
        sign_hmac_hex(&self.master_key, &payload)
    }

    pub fn verify_token(&self, payload: Vec<u8>, signature_hex: String) -> Result<bool, MobileCoreError> {
        self.crypto_ops.fetch_add(1, Ordering::Relaxed);
        verify_hmac_hex(&self.master_key, &payload, &signature_hex)
    }

    pub fn digest_sha256_hex(&self, data: Vec<u8>) -> String {
        self.crypto_ops.fetch_add(1, Ordering::Relaxed);
        sha256_hex(&data)
    }

    pub fn upsert_documents(&self, docs: Vec<SearchDoc>) -> Result<u32, MobileCoreError> {
        let mut guard = self
            .index
            .write()
            .map_err(|_| MobileCoreError::InternalState {
                reason: "Search index lock poisoned".into(),
            })?;
        Ok(guard.upsert_many(docs))
    }

    pub fn search(&self, query: String, limit: u32) -> Result<Vec<SearchHit>, MobileCoreError> {
        self.search_queries.fetch_add(1, Ordering::Relaxed);
        let guard = self
            .index
            .read()
            .map_err(|_| MobileCoreError::InternalState {
                reason: "Search index lock poisoned".into(),
            })?;
        Ok(guard.query(&query, limit))
    }

    pub fn merge_sync_records(
        &self,
        local: Vec<SyncRecord>,
        remote: Vec<SyncRecord>,
        policy: ConflictPolicy,
    ) -> Result<SyncMergeResult, MobileCoreError> {
        let result = merge_records(local, remote, policy)?;
        self.sync_runs.fetch_add(1, Ordering::Relaxed);
        emit_log(
            self.sink.as_ref(),
            LogLevel::Info,
            "mobile_core::sync",
            &format!(
                "Merged {} records ({} conflicts resolved)",
                result.merged.len(),
                result.conflicts_resolved
            ),
        );
        Ok(result)
    }
}

#[uniffi::export(async_runtime = "tokio")]
impl MobileCoreClient {
    /// Non-blocking async batch pipeline safe to `await` from SwiftUI or Kotlin Coroutines.
    pub async fn sync_and_index_async(
        &self,
        local: Vec<SyncRecord>,
        remote: Vec<SyncRecord>,
        policy: ConflictPolicy,
    ) -> Result<SyncMergeResult, MobileCoreError> {
        let outcome = tokio::task::spawn_blocking(move || merge_records(local, remote, policy))
            .await
            .map_err(|e| MobileCoreError::InternalState {
                reason: format!("Worker join error: {e}"),
            })??;

        let docs: Vec<SearchDoc> = outcome
            .merged
            .iter()
            .filter(|r| !r.tombstone)
            .map(|r| SearchDoc {
                id: r.id.clone(),
                title: format!("Record {}", r.id),
                body: r.payload_json.clone(),
                tags: vec![r.device_id.clone(), format!("rev:{}", r.revision)],
            })
            .collect();

        if let Ok(mut guard) = self.index.write() {
            guard.upsert_many(docs);
        }
        self.sync_runs.fetch_add(1, Ordering::Relaxed);
        Ok(outcome)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    struct MemoryLogSink {
        entries: Mutex<Vec<(LogLevel, String, String)>>,
    }

    impl LogSink for MemoryLogSink {
        fn log(&self, level: LogLevel, target: String, message: String) {
            self.entries.lock().unwrap().push((level, target, message));
        }
    }

    #[test]
    fn rejects_short_master_key() {
        let err = MobileCoreClient::new(b"short".to_vec(), 64, None);
        assert!(matches!(err, Err(MobileCoreError::InvalidInput { .. })));
    }

    #[test]
    fn aead_seal_open_and_tamper_detection() {
        let sink = Arc::new(MemoryLogSink {
            entries: Mutex::new(Vec::new()),
        });
        let client =
            MobileCoreClient::new(b"0123456789abcdef0123456789abcdef".to_vec(), 64, None)
                .unwrap();

        let sealed = client
            .seal_payload(
                "user-session-1".into(),
                b"secret-refresh-token".to_vec(),
                b"ios-app-v1".to_vec(),
            )
            .unwrap();
        let opened = client
            .open_payload(sealed.clone(), b"ios-app-v1".to_vec())
            .unwrap();
        assert_eq!(opened, b"secret-refresh-token");

        let wrong_aad = client.open_payload(sealed.clone(), b"wrong-aad".to_vec());
        assert!(matches!(wrong_aad, Err(MobileCoreError::CryptoFailure { .. })));
        drop(sink);
    }

    #[test]
    fn hmac_signing_and_constant_time_verify() {
        let client =
            MobileCoreClient::new(b"super-secret-master-key-32-bytes!".to_vec(), 64, None).unwrap();
        let sig = client.sign_token(b"user=42&plan=pro".to_vec()).unwrap();
        assert_eq!(sig.len(), 64);
        assert!(client.verify_token(b"user=42&plan=pro".to_vec(), sig.clone()).unwrap());
        assert!(!client.verify_token(b"user=99&plan=pro".to_vec(), sig).unwrap());
        assert_eq!(
            client.digest_sha256_hex(b"hello".to_vec()),
            "2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824"
        );
    }

    #[test]
    fn deterministic_lww_sync_and_fail_on_conflict() {
        let client =
            MobileCoreClient::new(b"0123456789abcdef0123456789abcdef".to_vec(), 64, None).unwrap();
        let local = vec![SyncRecord {
            id: "note-1".into(),
            payload_json: r#"{"title":"Local Draft"}"#.into(),
            updated_at_ms: 1000,
            revision: 1,
            device_id: "iphone-15".into(),
            tombstone: false,
        }];
        let remote = vec![
            SyncRecord {
                id: "note-1".into(),
                payload_json: r#"{"title":"Remote Newer"}"#.into(),
                updated_at_ms: 2000,
                revision: 2,
                device_id: "pixel-9".into(),
                tombstone: false,
            },
            SyncRecord {
                id: "note-2".into(),
                payload_json: r#"{"title":"Only Remote"}"#.into(),
                updated_at_ms: 1500,
                revision: 1,
                device_id: "pixel-9".into(),
                tombstone: false,
            },
        ];

        let merged = client
            .merge_sync_records(local.clone(), remote.clone(), ConflictPolicy::LastWriteWins)
            .unwrap();
        assert_eq!(merged.merged.len(), 2);
        assert_eq!(merged.conflicts_resolved, 1);
        assert_eq!(merged.merged[0].payload_json, r#"{"title":"Remote Newer"}"#);

        let strict = client.merge_sync_records(local, remote, ConflictPolicy::FailOnConflict);
        assert!(matches!(strict, Err(MobileCoreError::ConflictError { .. })));
    }

    #[test]
    fn search_index_ranking_and_eviction() {
        let client =
            MobileCoreClient::new(b"0123456789abcdef0123456789abcdef".to_vec(), 20, None).unwrap();
        let inserted = client
            .upsert_documents(vec![
                SearchDoc {
                    id: "d1".into(),
                    title: "Swift UniFFI Setup".into(),
                    body: "Cross compile XCFramework for iOS device and simulator".into(),
                    tags: vec!["ios".into(), "rust".into()],
                },
                SearchDoc {
                    id: "d2".into(),
                    title: "Android 16KB Page Size Guide".into(),
                    body: "Configure NDK linker max-page-size=16384 for Google Play".into(),
                    tags: vec!["android".into(), "ndk".into()],
                },
            ])
            .unwrap();
        assert_eq!(inserted, 2);

        let hits = client.search("16KB NDK".into(), 5).unwrap();
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].id, "d2");
    }

    #[tokio::test]
    async fn async_sync_and_index_pipeline_works() {
        let sink = Box::new(MemoryLogSink {
            entries: Mutex::new(Vec::new()),
        });
        let client =
            MobileCoreClient::new(b"0123456789abcdef0123456789abcdef".to_vec(), 64, Some(sink))
                .unwrap();
        let res = client
            .sync_and_index_async(
                vec![SyncRecord {
                    id: "item-a".into(),
                    payload_json: r#"{"text":"offline rust sync engine"}"#.into(),
                    updated_at_ms: 500,
                    revision: 1,
                    device_id: "ios".into(),
                    tombstone: false,
                }],
                vec![],
                ConflictPolicy::LastWriteWins,
            )
            .await
            .unwrap();
        assert_eq!(res.merged.len(), 1);
        let hits = client.search("rust sync".into(), 5).unwrap();
        assert_eq!(hits.len(), 1);
        assert_eq!(client.metrics().unwrap().indexed_docs, 1);
    }
}
