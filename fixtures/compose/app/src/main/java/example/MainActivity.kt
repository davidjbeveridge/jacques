package example

import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.compose.foundation.layout.Column
import androidx.compose.material3.Text
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import uis.ProvideUISPresentation
import uis.UISDevBridge
import uis.UISFixtureHost
import uis.UISFixtureState

class MainActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        setContent {
            ProvideUISPresentation {
                UISFixtureHost { fixtureState ->
                    val accountState = fixtureState.toAccountCardState()
                    val inspection = UISDevBridge.metadata(
                        componentId = "AccountCard",
                        state = fixtureState.inspectionState,
                        presentationIds = listOf("color.text"),
                    )
                    Column(modifier = Modifier.testTag(fixtureState.testTag)) {
                        AccountCard(state = accountState)
                        Text(
                            text = "UIS inspection: ${inspection.componentId} ${inspection.state}",
                            modifier = Modifier
                                .semantics {
                                    contentDescription = "UIS inspection state ${inspection.state}"
                                }
                                .testTag("uis-compose-inspection-output"),
                        )
                    }
                }
            }
        }
    }
}

private fun UISFixtureState.toAccountCardState(): AccountCardState = when (this) {
    UISFixtureState.Default -> AccountCardState.Ready
    UISFixtureState.Loading -> AccountCardState.Loading
    UISFixtureState.Empty -> AccountCardState.Empty
    UISFixtureState.Error -> AccountCardState.Error
}
