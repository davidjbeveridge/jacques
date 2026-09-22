// Generated JACQUES Compose Studio bridge contract. Do not edit.
package jacques

import androidx.compose.runtime.Immutable

@Immutable
data class JACQUESInspectionMetadata(
    val componentId: String,
    val state: String,
    val presentationIds: List<String>,
)

object JACQUESDevBridge {
    const val protocolVersion: String = "jacques-compose-bridge/v1"

    fun metadata(componentId: String, state: String, presentationIds: List<String>): JACQUESInspectionMetadata =
        JACQUESInspectionMetadata(componentId, state, presentationIds)
}
