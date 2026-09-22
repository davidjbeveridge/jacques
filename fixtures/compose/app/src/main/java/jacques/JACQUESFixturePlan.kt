// Generated JACQUES Compose fixture host. Do not edit.
package jacques

import androidx.compose.runtime.Composable

enum class JACQUESFixtureState(
    val inspectionState: String,
    val testTag: String,
) {
    Default("default", "jacques-compose-fixture-default"),
    Loading("loading", "jacques-compose-fixture-loading"),
    Empty("empty", "jacques-compose-fixture-empty"),
    Error("error", "jacques-compose-fixture-error"),
}

@Composable
fun JACQUESFixtureHost(
    state: JACQUESFixtureState = JACQUESFixtureState.Default,
    content: @Composable (JACQUESFixtureState) -> Unit,
) {
    content(state)
}

// Indexed component IDs (JSON): ["AccountCard"]
