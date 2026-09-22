// swift-tools-version: 6.0
import PackageDescription

let package = Package(
    name: "JACQUESSwiftUIFixture",
    platforms: [.macOS(.v14)],
    products: [
        .library(name: "JACQUESSwiftUIFixture", targets: ["JACQUESSwiftUIFixture"]),
        .executable(name: "JACQUESSwiftUIFixtureApp", targets: ["JACQUESSwiftUIFixtureApp"]),
    ],
    targets: [
        .target(name: "JACQUESSwiftUIFixture", path: "Sources"),
        .executableTarget(
            name: "JACQUESSwiftUIFixtureApp",
            dependencies: ["JACQUESSwiftUIFixture"],
            path: "App"
        ),
        .executableTarget(
            name: "JACQUESSwiftUIFixtureVerification",
            dependencies: ["JACQUESSwiftUIFixture"],
            path: "Verification"
        ),
    ]
)
