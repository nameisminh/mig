plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.android")
}

// Release signing: keystore and password live outside the repo, in ~/.gradle/gradle.properties
// (MIG_KEYSTORE, MIG_KEYSTORE_PASSWORD). Keep that keystore: updates must be signed with it.
val keystore = providers.gradleProperty("MIG_KEYSTORE").orNull

// One version for both halves: the app offers itself an update when a release is newer than it,
// so an app left behind on an old number would keep offering the same update for ever.
val release = Regex("""(?m)^version = "(\d+)\.(\d+)\.(\d+)"""").find(rootProject.file("../Cargo.toml").readText())!!
    .groupValues.drop(1).map(String::toInt)

// the love page is the one the love server hands to a browser
val lovePage by tasks.registering(Copy::class) {
    from(rootProject.file("../love/src/page.html")) { rename { "love.html" } }
    into(layout.buildDirectory.dir("love"))
}
tasks.named("preBuild") { dependsOn(lovePage) }

android {
    sourceSets["main"].assets.srcDir(layout.buildDirectory.dir("love"))
    namespace = "io.github.nameisminh.mig"
    compileSdk = 35

    defaultConfig {
        applicationId = "io.github.nameisminh.mig"
        minSdk = 24
        targetSdk = 34
        // 1.2.0 -> 10200 (must grow with every release for the update to install)
        versionCode = release[0] * 10000 + release[1] * 100 + release[2]
        versionName = release.joinToString(".")
    }

    signingConfigs {
        if (keystore != null) {
            create("release") {
                storeFile = file(keystore)
                storePassword = providers.gradleProperty("MIG_KEYSTORE_PASSWORD").get()
                keyAlias = "mig"
                keyPassword = storePassword
            }
        }
    }

    buildTypes {
        create("preview") {
            signingConfig = signingConfigs.getByName("debug")
            isDebuggable = false
            applicationIdSuffix = ".preview"
            versionNameSuffix = "-preview"
        }
        release {
            isMinifyEnabled = true
            isShrinkResources = true
            proguardFiles(getDefaultProguardFile("proguard-android-optimize.txt"), "proguard-rules.pro")
            signingConfig = signingConfigs.findByName("release")
        }
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
    kotlinOptions {
        jvmTarget = "17"
    }
}

dependencies {
    implementation("com.journeyapps:zxing-android-embedded:4.3.0")
    // zxing's scanner asks for the camera through androidx.core but does not pull it in:
    // without it the scan screen crashes the moment it opens
    implementation("androidx.core:core:1.13.1")
}
