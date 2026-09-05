import SwiftUI
import UISSwiftUIFixture

@main
struct UISSwiftUIFixtureApp: App {
    var body: some Scene {
        WindowGroup("UIS SwiftUI Fixture") {
            FixtureHostView()
        }
        .defaultSize(width: 640, height: 420)
    }
}

private struct FixtureHostView: View {
    @State private var state: UISFixtureState = .defaultState

    private var inspection: UISInspectionMetadata {
        UISDevBridge.metadata(
            componentId: "AccountCard",
            state: state.rawValue,
            presentationIds: ["color.text"]
        )
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 18) {
            Text("UIS SwiftUI Fixture")
                .font(.title2)
                .accessibilityIdentifier("uis-swiftui-fixture-title")

            GroupBox("Fixture state") {
                HStack {
                    ForEach(UISFixtureState.allCases, id: \.self) { candidate in
                        Button(candidate.actionTitle) {
                            state = candidate
                        }
                        .accessibilityIdentifier("uis-swiftui-state-\(candidate.rawValue)")
                        .accessibilityLabel(candidate.actionTitle)
                    }
                }
            }

            UISFixtureHost(state: state) { fixtureState in
                VStack(alignment: .leading, spacing: 8) {
                    Text("Fixture state: \(fixtureState.displayName)")
                        .accessibilityIdentifier("uis-swiftui-state-output")
                    AccountCard()
                    Text("State detail: \(fixtureState.detail)")
                        .foregroundStyle(.secondary)
                        .accessibilityIdentifier("uis-swiftui-state-detail")
                }
            }
            .uisPresentation(UISPresentationValues(color_text: "#102030"))

            GroupBox("Inspection") {
                Text(
                    "Inspection: \(inspection.componentId) • \(inspection.state) • \(inspection.presentationIds.joined(separator: ", "))"
                )
                .accessibilityIdentifier("uis-swiftui-inspection-output")
            }
        }
        .padding(24)
        .frame(minWidth: 640, minHeight: 420, alignment: .topLeading)
        .accessibilityIdentifier("uis-swiftui-fixture-root")
    }
}

private extension UISFixtureState {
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
