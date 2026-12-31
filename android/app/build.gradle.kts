plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.android")
}

// -Pabi=x86 builds for the emulator; TVs are ARM, many of them with 32-bit apps only.
val abis = (findProperty("abi") as String?)?.split(",") ?: listOf("arm64-v8a", "armeabi-v7a")

android {
    namespace = "io.github.shahab7e.binge"
    compileSdk = 36
    defaultConfig {
        applicationId = "io.github.shahab7e.binge"
        minSdk = 23
        targetSdk = 36
        versionCode = 1
        versionName = "0.1.0"
        ndk { abiFilters += abis }
        resourceConfigurations += listOf("en")
    }
    signingConfigs {
        create("release") {
            // Android accepts an update only with the same key as before.
            System.getenv("BINGE_KEYSTORE")?.let {
                storeFile = file(it)
                storePassword = System.getenv("BINGE_KEYSTORE_PASSWORD")
                keyAlias = "binge"
                keyPassword = System.getenv("BINGE_KEYSTORE_PASSWORD")
            }
        }
    }
    buildTypes {
        release {
            isMinifyEnabled = true
            // Only the version for the emulator, so that the test can put a library into it.
            isDebuggable = abis == listOf("x86")
            isShrinkResources = true
            proguardFiles(getDefaultProguardFile("proguard-android-optimize.txt"), "rules.pro")
            signingConfig = signingConfigs.getByName(if (System.getenv("BINGE_KEYSTORE") != null) "release" else "debug")
        }
    }
    compileOptions { sourceCompatibility = JavaVersion.VERSION_17; targetCompatibility = JavaVersion.VERSION_17 }
    kotlinOptions { jvmTarget = "17" }
    // The same five Persian fonts the desktop version brings; one of them is enough here.
    sourceSets["main"].assets.srcDir(layout.buildDirectory.dir("fonts"))
    packaging { resources.excludes += listOf("META-INF/**", "org/bouncycastle/pqc/**", "org/bouncycastle/x509/**") }
}

val fonts by tasks.registering(Copy::class) {
    from(rootDir.resolve("../public/fonts")) { include("Vazirmatn-Regular.ttf", "Vazirmatn-Medium.ttf", "Vazirmatn-Bold.ttf", "LICENSE-Vazirmatn.txt") }
    into(layout.buildDirectory.dir("fonts"))
}
tasks.named("preBuild") { dependsOn(fonts) }

dependencies {
    val media3 = "1.9.0"
    implementation("androidx.media3:media3-exoplayer:$media3")
    implementation("androidx.media3:media3-ui:$media3")
    implementation("org.jellyfin.media3:media3-ffmpeg-decoder:1.9.0+1")
    implementation("androidx.recyclerview:recyclerview:1.4.0")
    implementation("com.hierynomus:smbj:0.14.0")
    implementation("com.google.zxing:core:3.5.3")
    implementation("org.slf4j:slf4j-nop:2.0.17")
}
