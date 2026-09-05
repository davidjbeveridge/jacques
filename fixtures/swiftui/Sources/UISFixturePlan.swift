// Generated UIS SwiftUI fixture host. Do not edit.
import SwiftUI

public enum UISFixtureState: String, CaseIterable {
    case defaultState
    case loading
    case empty
    case error
}

public struct UISFixtureHost<Content: View>: View {
    public let state: UISFixtureState
    private let content: (UISFixtureState) -> Content

    public init(
        state: UISFixtureState = .defaultState,
        @ViewBuilder content: @escaping (UISFixtureState) -> Content
    ) {
        self.state = state
        self.content = content
    }

    public var body: some View {
        content(state)
    }
}

// Indexed component IDs (JSON): ["AccountCard"]
