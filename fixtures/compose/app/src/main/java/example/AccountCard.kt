package example

import androidx.compose.runtime.Composable
import androidx.compose.runtime.Immutable
import androidx.compose.material3.Text
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import uis.LocalUISPresentation

@Immutable
data class AccountCardModel(
    val accountName: String,
    val balanceLabel: String,
)

enum class AccountCardState(
    val accessibleLabel: String,
    val testTag: String,
) {
    Loading("Loading account", "uis-compose-account-card-loading"),
    Ready("Account", "uis-compose-account-card-ready"),
    Empty("No account", "uis-compose-account-card-empty"),
    Error("Account unavailable", "uis-compose-account-card-error"),
}

@Composable
fun AccountCard(
    state: AccountCardState = AccountCardState.Ready,
    model: AccountCardModel? = null,
    modifier: Modifier = Modifier,
) {
    val presentation = LocalUISPresentation.current
    val label = when (state) {
        AccountCardState.Loading -> state.accessibleLabel
        AccountCardState.Ready -> model?.accountName ?: state.accessibleLabel
        AccountCardState.Empty -> state.accessibleLabel
        AccountCardState.Error -> state.accessibleLabel
    }
    Text(
        text = "$label · ${presentation.color_text}",
        modifier = modifier
            .semantics { contentDescription = "Account card: ${state.accessibleLabel}" }
            .testTag(state.testTag),
    )
}
