import SwiftUI

public struct AccountCard: View {
    @Environment(\.uisPresentationValues) private var presentation

    public init() {}

    public var body: some View {
        Text(presentation.color_text)
            .accessibilityIdentifier("uis-swiftui-account-card-token")
    }
}
