import SwiftUI
import JAQUESSwiftUIFixture

@main
struct JAQUESSwiftUIFixtureApp: App {
    var body: some Scene {
        WindowGroup("JAQUES SwiftUI Fixture") {
            FixtureHostView()
        }
        .defaultSize(width: 640, height: 420)
    }
}

private struct FixtureHostView: View {
    @State private var state: JAQUESFixtureState = .defaultState

    private var inspection: JAQUESInspectionMetadata {
        JAQUESDevBridge.metadata(
            componentId: "AccountCard",
            state: state.rawValue,
            presentationIds: ["color.text"]
        )
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 18) {
            Text("JAQUES SwiftUI Fixture")
                .font(.title2)
                .accessibilityIdentifier("jaques-swiftui-fixture-title")

            GroupBox("Fixture state") {
                HStack {
                    ForEach(JAQUESFixtureState.allCases, id: \.self) { candidate in
                        Button(candidate.actionTitle) {
                            state = candidate
                        }
                        .accessibilityIdentifier("jaques-swiftui-state-\(candidate.rawValue)")
                        .accessibilityLabel(candidate.actionTitle)
                    }
                }
            }

            JAQUESFixtureHost(state: state) { fixtureState in
                VStack(alignment: .leading, spacing: 8) {
                    Text("Fixture state: \(fixtureState.displayName)")
                        .accessibilityIdentifier("jaques-swiftui-state-output")
                    AccountCard()
                    Text("State detail: \(fixtureState.detail)")
                        .foregroundStyle(.secondary)
                        .accessibilityIdentifier("jaques-swiftui-state-detail")
                }
            }
            .jaquesPresentation(JAQUESPresentationValues(color_text: "#102030"))

            GroupBox("Inspection") {
                Text(
                    "Inspection: \(inspection.componentId) • \(inspection.state) • \(inspection.presentationIds.joined(separator: ", "))"
                )
                .accessibilityIdentifier("jaques-swiftui-inspection-output")
            }
        }
        .padding(24)
        .frame(minWidth: 640, minHeight: 420, alignment: .topLeading)
        .accessibilityIdentifier("jaques-swiftui-fixture-root")
    }
}

private extension JAQUESFixtureState {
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
