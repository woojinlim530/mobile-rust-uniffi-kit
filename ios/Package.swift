// swift-tools-version: 5.9
import PackageDescription

let package = Package(
    name: "MobileCoreKit",
    platforms: [
        .iOS(.v15),
        .macOS(.v13),
    ],
    products: [
        .library(
            name: "MobileCoreKit",
            targets: ["MobileCoreKit"]
        ),
    ],
    targets: [
        // Built automatically via `scripts/build_ios.sh` (or downloaded from CI artifact)
        .binaryTarget(
            name: "MobileCoreFFI",
            path: "Frameworks/MobileCoreFFI.xcframework"
        ),
        .target(
            name: "MobileCoreKit",
            dependencies: ["MobileCoreFFI"],
            path: "Sources/MobileCoreKit"
        ),
    ]
)
