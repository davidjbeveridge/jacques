// Generated JACQUES SwiftUI Studio bridge contract. Do not edit.
import Foundation

public struct JACQUESInspectionMetadata: Equatable {
    public let componentId: String
    public let state: String
    public let presentationIds: [String]

    public init(componentId: String, state: String, presentationIds: [String]) {
        self.componentId = componentId
        self.state = state
        self.presentationIds = presentationIds
    }
}

public enum JACQUESDevBridge {
    public static let protocolVersion = "jacques-swiftui-bridge/v1"

    public static func metadata(
        componentId: String,
        state: String,
        presentationIds: [String]
    ) -> JACQUESInspectionMetadata {
        JACQUESInspectionMetadata(
            componentId: componentId,
            state: state,
            presentationIds: presentationIds
        )
    }
}
