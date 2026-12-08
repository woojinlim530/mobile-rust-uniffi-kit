package dev.mobilerust.core

import androidx.compose.foundation.layout.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.launch
import uniffi.mobile_core.SyncRecord

@Composable
fun MobileCoreDemoScreen(bridge: MobileCoreBridge) {
    val scope = rememberCoroutineScope()
    var status by remember { mutableStateOf("Ready") }
    var searchCount by remember { mutableStateOf(0) }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Text("MobileRust UniFFI Core", style = MaterialTheme.typography.headlineSmall)
        Text("Status: $status · Search hits: $searchCount")

        Button(onClick = {
            scope.launch {
                val decoded = bridge.sealAndOpenDemo("android-session-99".toByteArray())
                status = "AEAD Roundtrip: ${String(decoded)}"
            }
        }) {
            Text("Seal & Verify AEAD")
        }

        Button(onClick = {
            scope.launch {
                val res = bridge.syncAndIndex(
                    local = listOf(SyncRecord("rec-1", """{"text":"16KB Android Rust"}""", 1000L, 1u, "pixel", false)),
                    remote = emptyList(),
                )
                val hits = bridge.searchOffline("16KB Rust")
                searchCount = hits.size
                status = "Merged ${res.merged.size} record(s)"
            }
        }) {
            Text("Run Async Tokio Sync + Search")
        }
    }
}
