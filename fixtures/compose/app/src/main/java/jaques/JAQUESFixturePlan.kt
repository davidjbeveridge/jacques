// Generated JAQUES Compose fixture host. Do not edit.
package jaques

import androidx.compose.runtime.Composable

enum class JAQUESFixtureState(
    val inspectionState: String,
    val testTag: String,
) {
    Default("default", "jaques-compose-fixture-default"),
    Loading("loading", "jaques-compose-fixture-loading"),
    Empty("empty", "jaques-compose-fixture-empty"),
    Error("error", "jaques-compose-fixture-error"),
}

@Composable
fun JAQUESFixtureHost(
    state: JAQUESFixtureState = JAQUESFixtureState.Default,
    content: @Composable (JAQUESFixtureState) -> Unit,
) {
    content(state)
}

// Indexed component IDs (JSON): ["AccountCard"]
