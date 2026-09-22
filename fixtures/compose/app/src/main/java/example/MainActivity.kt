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
import jacques.ProvideJACQUESPresentation
import jacques.JACQUESDevBridge
import jacques.JACQUESFixtureHost
import jacques.JACQUESFixtureState

class MainActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        setContent {
            ProvideJACQUESPresentation {
                JACQUESFixtureHost { fixtureState ->
                    val accountState = fixtureState.toAccountCardState()
                    val inspection = JACQUESDevBridge.metadata(
                        componentId = "AccountCard",
                        state = fixtureState.inspectionState,
                        presentationIds = listOf("color.text"),
                    )
                    Column(modifier = Modifier.testTag(fixtureState.testTag)) {
                        AccountCard(state = accountState)
                        Text(
                            text = "JACQUES inspection: ${inspection.componentId} ${inspection.state}",
                            modifier = Modifier
                                .semantics {
                                    contentDescription = "JACQUES inspection state ${inspection.state}"
                                }
                                .testTag("jacques-compose-inspection-output"),
                        )
                    }
                }
            }
        }
    }
}

private fun JACQUESFixtureState.toAccountCardState(): AccountCardState = when (this) {
    JACQUESFixtureState.Default -> AccountCardState.Ready
    JACQUESFixtureState.Loading -> AccountCardState.Loading
    JACQUESFixtureState.Empty -> AccountCardState.Empty
    JACQUESFixtureState.Error -> AccountCardState.Error
}
