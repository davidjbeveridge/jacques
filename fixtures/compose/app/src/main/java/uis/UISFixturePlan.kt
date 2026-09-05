// Generated UIS Compose fixture host. Do not edit.
package uis

import androidx.compose.runtime.Composable

enum class UISFixtureState(
    val inspectionState: String,
    val testTag: String,
) {
    Default("default", "uis-compose-fixture-default"),
    Loading("loading", "uis-compose-fixture-loading"),
    Empty("empty", "uis-compose-fixture-empty"),
    Error("error", "uis-compose-fixture-error"),
}

@Composable
fun UISFixtureHost(
    state: UISFixtureState = UISFixtureState.Default,
    content: @Composable (UISFixtureState) -> Unit,
) {
    content(state)
}

// Indexed component IDs (JSON): ["AccountCard"]
