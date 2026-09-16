// Generated JAQUES SwiftUI fixture host. Do not edit.
import SwiftUI

public enum JAQUESFixtureState: String, CaseIterable {
    case defaultState
    case loading
    case empty
    case error
}

public struct JAQUESFixtureHost<Content: View>: View {
    public let state: JAQUESFixtureState
    private let content: (JAQUESFixtureState) -> Content

    public init(
        state: JAQUESFixtureState = .defaultState,
        @ViewBuilder content: @escaping (JAQUESFixtureState) -> Content
    ) {
        self.state = state
        self.content = content
    }

    public var body: some View {
        content(state)
    }
}

// Indexed component IDs (JSON): ["AccountCard"]
