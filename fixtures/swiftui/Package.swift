// swift-tools-version: 6.0
import PackageDescription

let package = Package(
    name: "UISSwiftUIFixture",
    platforms: [.macOS(.v14)],
    products: [
        .library(name: "UISSwiftUIFixture", targets: ["UISSwiftUIFixture"]),
        .executable(name: "UISSwiftUIFixtureApp", targets: ["UISSwiftUIFixtureApp"]),
    ],
    targets: [
        .target(name: "UISSwiftUIFixture", path: "Sources"),
        .executableTarget(
            name: "UISSwiftUIFixtureApp",
            dependencies: ["UISSwiftUIFixture"],
            path: "App"
        ),
        .executableTarget(
            name: "UISSwiftUIFixtureVerification",
            dependencies: ["UISSwiftUIFixture"],
            path: "Verification"
        ),
    ]
)
