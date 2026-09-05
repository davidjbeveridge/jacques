// Generated UIS SwiftUI Studio bridge contract. Do not edit.
import Foundation

public struct UISInspectionMetadata: Equatable {
    public let componentId: String
    public let state: String
    public let presentationIds: [String]

    public init(componentId: String, state: String, presentationIds: [String]) {
        self.componentId = componentId
        self.state = state
        self.presentationIds = presentationIds
    }
}

public enum UISDevBridge {
    public static let protocolVersion = "uis-swiftui-bridge/v1"

    public static func metadata(
        componentId: String,
        state: String,
        presentationIds: [String]
    ) -> UISInspectionMetadata {
        UISInspectionMetadata(
            componentId: componentId,
            state: state,
            presentationIds: presentationIds
        )
    }
}
