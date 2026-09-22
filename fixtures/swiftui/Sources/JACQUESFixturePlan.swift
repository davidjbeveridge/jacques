// Generated JACQUES SwiftUI fixture host. Do not edit.
import SwiftUI

public enum JACQUESFixtureState: String, CaseIterable {
    case defaultState
    case loading
    case empty
    case error
}

public struct JACQUESFixtureHost<Content: View>: View {
    public let state: JACQUESFixtureState
    private let content: (JACQUESFixtureState) -> Content

    public init(
        state: JACQUESFixtureState = .defaultState,
        @ViewBuilder content: @escaping (JACQUESFixtureState) -> Content
    ) {
        self.state = state
        self.content = content
    }

    public var body: some View {
        content(state)
    }
}

// Indexed component IDs (JSON): ["AccountCard"]
