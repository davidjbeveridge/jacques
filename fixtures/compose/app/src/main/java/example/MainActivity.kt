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
import jaques.ProvideJAQUESPresentation
import jaques.JAQUESDevBridge
import jaques.JAQUESFixtureHost
import jaques.JAQUESFixtureState

class MainActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        setContent {
            ProvideJAQUESPresentation {
                JAQUESFixtureHost { fixtureState ->
                    val accountState = fixtureState.toAccountCardState()
                    val inspection = JAQUESDevBridge.metadata(
                        componentId = "AccountCard",
                        state = fixtureState.inspectionState,
                        presentationIds = listOf("color.text"),
                    )
                    Column(modifier = Modifier.testTag(fixtureState.testTag)) {
                        AccountCard(state = accountState)
                        Text(
                            text = "JAQUES inspection: ${inspection.componentId} ${inspection.state}",
                            modifier = Modifier
                                .semantics {
                                    contentDescription = "JAQUES inspection state ${inspection.state}"
                                }
                                .testTag("jaques-compose-inspection-output"),
                        )
                    }
                }
            }
        }
    }
}

private fun JAQUESFixtureState.toAccountCardState(): AccountCardState = when (this) {
    JAQUESFixtureState.Default -> AccountCardState.Ready
    JAQUESFixtureState.Loading -> AccountCardState.Loading
    JAQUESFixtureState.Empty -> AccountCardState.Empty
    JAQUESFixtureState.Error -> AccountCardState.Error
}
