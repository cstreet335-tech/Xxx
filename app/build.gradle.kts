plugins {
    id("com.android.application")
}

val rustTarget = "aarch64-linux-android"
val rustRoot = rootProject.projectDir
val rustBinary = rustRoot.resolve("target/$rustTarget/release/game_boost_ctl")
val generatedRustAssets = layout.buildDirectory.dir("generated/rustAssets")
val sdkRoot = System.getenv("ANDROID_SDK_ROOT")
    ?: System.getenv("ANDROID_HOME")
    ?: "${System.getProperty("user.home")}/Android/Sdk"
val rustLinker = file(
    "$sdkRoot/ndk/27.2.12479018/toolchains/llvm/prebuilt/linux-x86_64/bin/aarch64-linux-android26-clang"
)
val rustCargo = file("${System.getProperty("user.home")}/.cargo/bin/cargo")

android {
    namespace = "com.cstreet335.gameboost"
    compileSdk = 35
    ndkVersion = "27.2.12479018"

    defaultConfig {
        applicationId = "com.cstreet335.gameboost"
        minSdk = 26
        targetSdk = 35
        versionCode = 1
        versionName = "1.0"
        ndk {
            abiFilters += "arm64-v8a"
        }
    }

    buildTypes {
        release {
            isMinifyEnabled = false
            signingConfig = signingConfigs.getByName("debug")
        }
    }

    sourceSets.getByName("main").assets.srcDir(generatedRustAssets)
}

val buildRustHelper by tasks.registering(Exec::class) {
    inputs.files(
        fileTree(rustRoot) {
            include("Cargo.toml", "Cargo.lock", "src/**")
        }
    )
    outputs.file(generatedRustAssets.map { it.file("arm64-v8a/game_boost_ctl") })
    workingDir = rustRoot
    commandLine(
        rustCargo.absolutePath,
        "build",
        "--release",
        "--target",
        rustTarget,
        "--bin",
        "game_boost_ctl"
    )
    environment("CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER", rustLinker.absolutePath)
    doFirst {
        if (!rustCargo.isFile) {
            throw GradleException("Rustup Cargo was not found at ${rustCargo.absolutePath}")
        }
        if (!rustLinker.isFile) {
            throw GradleException("Android NDK linker was not found at ${rustLinker.absolutePath}")
        }
    }
    doLast {
        copy {
            from(rustBinary)
            into(generatedRustAssets.get().dir("arm64-v8a"))
        }
    }
}

tasks.named("preBuild").configure {
    dependsOn(buildRustHelper)
}
