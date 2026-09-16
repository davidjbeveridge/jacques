// swift-tools-version: 6.0
import PackageDescription

let package = Package(
    name: "JAQUESSwiftUIFixture",
    platforms: [.macOS(.v14)],
    products: [
        .library(name: "JAQUESSwiftUIFixture", targets: ["JAQUESSwiftUIFixture"]),
        .executable(name: "JAQUESSwiftUIFixtureApp", targets: ["JAQUESSwiftUIFixtureApp"]),
    ],
    targets: [
        .target(name: "JAQUESSwiftUIFixture", path: "Sources"),
        .executableTarget(
            name: "JAQUESSwiftUIFixtureApp",
            dependencies: ["JAQUESSwiftUIFixture"],
            path: "App"
        ),
        .executableTarget(
            name: "JAQUESSwiftUIFixtureVerification",
            dependencies: ["JAQUESSwiftUIFixture"],
            path: "Verification"
        ),
    ]
)
