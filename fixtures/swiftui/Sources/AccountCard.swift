import SwiftUI

public struct AccountCard: View {
    @Environment(\.jaquesPresentationValues) private var presentation

    public init() {}

    public var body: some View {
        Text(presentation.color_text)
            .accessibilityIdentifier("jaques-swiftui-account-card-token")
    }
}
