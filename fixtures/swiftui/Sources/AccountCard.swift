import SwiftUI

public struct AccountCard: View {
    @Environment(\.jacquesPresentationValues) private var presentation

    public init() {}

    public var body: some View {
        Text(presentation.color_text)
            .accessibilityIdentifier("jacques-swiftui-account-card-token")
    }
}
