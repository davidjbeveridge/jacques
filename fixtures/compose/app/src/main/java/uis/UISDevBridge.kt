// Generated UIS Compose Studio bridge contract. Do not edit.
package uis

import androidx.compose.runtime.Immutable

@Immutable
data class UISInspectionMetadata(
    val componentId: String,
    val state: String,
    val presentationIds: List<String>,
)

object UISDevBridge {
    const val protocolVersion: String = "uis-compose-bridge/v1"

    fun metadata(componentId: String, state: String, presentationIds: List<String>): UISInspectionMetadata =
        UISInspectionMetadata(componentId, state, presentationIds)
}
