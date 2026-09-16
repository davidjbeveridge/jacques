import JAQUESSwiftUIFixture

func require(_ condition: @autoclosure () -> Bool, _ message: String) {
    guard condition() else {
        fatalError(message)
    }
}

require(JAQUESPresentationValues().color_text == "#102030", "default presentation value changed")
require(
    JAQUESPresentationValues(color_text: "#abcdef").color_text == "#abcdef",
    "presentation override changed"
)

let metadata = JAQUESDevBridge.metadata(
    componentId: "AccountCard",
    state: JAQUESFixtureState.loading.rawValue,
    presentationIds: ["color.text"]
)
require(metadata.componentId == "AccountCard", "bridge component changed")
require(metadata.state == "loading", "bridge state changed")
require(metadata.presentationIds == ["color.text"], "bridge presentation IDs changed")
require(
    JAQUESFixtureState.allCases.map(\.rawValue) == ["defaultState", "loading", "empty", "error"],
    "fixture state set changed"
)

print("swiftui fixture verification passed")
