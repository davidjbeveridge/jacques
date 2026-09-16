// Generated JAQUES SwiftUI Studio bridge contract. Do not edit.
import Foundation

public struct JAQUESInspectionMetadata: Equatable {
    public let componentId: String
    public let state: String
    public let presentationIds: [String]

    public init(componentId: String, state: String, presentationIds: [String]) {
        self.componentId = componentId
        self.state = state
        self.presentationIds = presentationIds
    }
}

public enum JAQUESDevBridge {
    public static let protocolVersion = "jaques-swiftui-bridge/v1"

    public static func metadata(
        componentId: String,
        state: String,
        presentationIds: [String]
    ) -> JAQUESInspectionMetadata {
        JAQUESInspectionMetadata(
            componentId: componentId,
            state: state,
            presentationIds: presentationIds
        )
    }
}
