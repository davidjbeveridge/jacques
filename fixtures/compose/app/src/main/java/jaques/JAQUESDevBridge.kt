// Generated JAQUES Compose Studio bridge contract. Do not edit.
package jaques

import androidx.compose.runtime.Immutable

@Immutable
data class JAQUESInspectionMetadata(
    val componentId: String,
    val state: String,
    val presentationIds: List<String>,
)

object JAQUESDevBridge {
    const val protocolVersion: String = "jaques-compose-bridge/v1"

    fun metadata(componentId: String, state: String, presentationIds: List<String>): JAQUESInspectionMetadata =
        JAQUESInspectionMetadata(componentId, state, presentationIds)
}
