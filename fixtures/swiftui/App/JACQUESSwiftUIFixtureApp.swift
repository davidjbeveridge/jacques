import SwiftUI
import JACQUESSwiftUIFixture

@main
struct JACQUESSwiftUIFixtureApp: App {
    var body: some Scene {
        WindowGroup("JACQUES SwiftUI Fixture") {
            FixtureHostView()
        }
        .defaultSize(width: 640, height: 420)
    }
}

private struct FixtureHostView: View {
    @State private var state: JACQUESFixtureState = .defaultState

    private var inspection: JACQUESInspectionMetadata {
        JACQUESDevBridge.metadata(
            componentId: "AccountCard",
            state: state.rawValue,
            presentationIds: ["color.text"]
        )
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 18) {
            Text("JACQUES SwiftUI Fixture")
                .font(.title2)
                .accessibilityIdentifier("jacques-swiftui-fixture-title")

            GroupBox("Fixture state") {
                HStack {
                    ForEach(JACQUESFixtureState.allCases, id: \.self) { candidate in
                        Button(candidate.actionTitle) {
                            state = candidate
                        }
                        .accessibilityIdentifier("jacques-swiftui-state-\(candidate.rawValue)")
                        .accessibilityLabel(candidate.actionTitle)
                    }
                }
            }

            JACQUESFixtureHost(state: state) { fixtureState in
                VStack(alignment: .leading, spacing: 8) {
                    Text("Fixture state: \(fixtureState.displayName)")
                        .accessibilityIdentifier("jacques-swiftui-state-output")
                    AccountCard()
                    Text("State detail: \(fixtureState.detail)")
                        .foregroundStyle(.secondary)
                        .accessibilityIdentifier("jacques-swiftui-state-detail")
                }
            }
            .jacquesPresentation(JACQUESPresentationValues(color_text: "#102030"))

            GroupBox("Inspection") {
                Text(
                    "Inspection: \(inspection.componentId) • \(inspection.state) • \(inspection.presentationIds.joined(separator: ", "))"
                )
                .accessibilityIdentifier("jacques-swiftui-inspection-output")
            }
        }
        .padding(24)
        .frame(minWidth: 640, minHeight: 420, alignment: .topLeading)
        .accessibilityIdentifier("jacques-swiftui-fixture-root")
    }
}

private extension JACQUESFixtureState {
    var actionTitle: String {
        switch self {
        case .defaultState:
            "Default"
        case .loading:
            "Loading"
        case .empty:
            "Empty"
        case .error:
            "Error"
        }
    }

    var displayName: String {
        switch self {
        case .defaultState:
            "Default"
        case .loading:
            "Loading"
        case .empty:
            "Empty"
        case .error:
            "Error"
        }
    }

    var detail: String {
        switch self {
        case .defaultState:
            "Ready for account data"
        case .loading:
            "Loading account data"
        case .empty:
            "No account data"
        case .error:
            "Account data unavailable"
        }
    }
}
