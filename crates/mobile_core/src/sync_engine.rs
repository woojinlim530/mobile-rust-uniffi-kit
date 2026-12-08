use crate::error::MobileCoreError;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum ConflictPolicy {
    LastWriteWins,
    PreferLocal,
    PreferRemote,
    FailOnConflict,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct SyncRecord {
    pub id: String,
    pub payload_json: String,
    pub updated_at_ms: i64,
    pub revision: u64,
    pub device_id: String,
    pub tombstone: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct SyncMergeResult {
    pub merged: Vec<SyncRecord>,
    pub conflicts_resolved: u32,
    pub local_kept: u32,
    pub remote_kept: u32,
}

pub fn merge_records(
    local: Vec<SyncRecord>,
    remote: Vec<SyncRecord>,
    policy: ConflictPolicy,
) -> Result<SyncMergeResult, MobileCoreError> {
    let mut map: BTreeMap<String, SyncRecord> = BTreeMap::new();
    let mut local_kept: u32 = 0;
    let mut remote_kept: u32 = 0;
    let mut conflicts_resolved: u32 = 0;

    for rec in local {
        if rec.id.trim().is_empty() {
            return Err(MobileCoreError::InvalidInput {
                reason: "SyncRecord id cannot be empty".into(),
            });
        }
        // Validate JSON syntax once in Rust rather than failing later inside UI code.
        serde_json::from_str::<serde_json::Value>(&rec.payload_json).map_err(|e| {
            MobileCoreError::SerializationError {
                reason: format!("Invalid JSON on local record '{}': {e}", rec.id),
            }
        })?;
        map.insert(rec.id.clone(), rec);
        local_kept += 1;
    }

    for rem in remote {
        if rem.id.trim().is_empty() {
            return Err(MobileCoreError::InvalidInput {
                reason: "Remote SyncRecord id cannot be empty".into(),
            });
        }
        serde_json::from_str::<serde_json::Value>(&rem.payload_json).map_err(|e| {
            MobileCoreError::SerializationError {
                reason: format!("Invalid JSON on remote record '{}': {e}", rem.id),
            }
        })?;

        match map.get(&rem.id) {
            None => {
                map.insert(rem.id.clone(), rem);
                remote_kept += 1;
            }
            Some(loc) => {
                if loc == &rem {
                    continue;
                }
                if policy == ConflictPolicy::FailOnConflict {
                    return Err(MobileCoreError::ConflictError {
                        reason: format!(
                            "Conflict on record '{}' (local rev={}, remote rev={})",
                            rem.id, loc.revision, rem.revision
                        ),
                    });
                }
                conflicts_resolved += 1;
                let pick_remote = match policy {
                    ConflictPolicy::PreferRemote => true,
                    ConflictPolicy::PreferLocal => false,
                    ConflictPolicy::LastWriteWins => {
                        if rem.updated_at_ms != loc.updated_at_ms {
                            rem.updated_at_ms > loc.updated_at_ms
                        } else if rem.revision != loc.revision {
                            rem.revision > loc.revision
                        } else {
                            rem.device_id > loc.device_id
                        }
                    }
                    ConflictPolicy::FailOnConflict => unreachable!(),
                };
                if pick_remote {
                    local_kept = local_kept.saturating_sub(1);
                    remote_kept += 1;
                    map.insert(rem.id.clone(), rem);
                }
            }
        }
    }

    Ok(SyncMergeResult {
        merged: map.into_values().collect(),
        conflicts_resolved,
        local_kept,
        remote_kept,
    })
}
