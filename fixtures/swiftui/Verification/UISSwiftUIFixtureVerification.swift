import UISSwiftUIFixture

func require(_ condition: @autoclosure () -> Bool, _ message: String) {
    guard condition() else {
        fatalError(message)
    }
}

require(UISPresentationValues().color_text == "#102030", "default presentation value changed")
require(
    UISPresentationValues(color_text: "#abcdef").color_text == "#abcdef",
    "presentation override changed"
)

let metadata = UISDevBridge.metadata(
    componentId: "AccountCard",
    state: UISFixtureState.loading.rawValue,
    presentationIds: ["color.text"]
)
require(metadata.componentId == "AccountCard", "bridge component changed")
require(metadata.state == "loading", "bridge state changed")
require(metadata.presentationIds == ["color.text"], "bridge presentation IDs changed")
require(
    UISFixtureState.allCases.map(\.rawValue) == ["defaultState", "loading", "empty", "error"],
    "fixture state set changed"
)

print("swiftui fixture verification passed")
