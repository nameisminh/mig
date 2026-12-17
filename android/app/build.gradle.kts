plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.android")
}

// Release signing: keystore and password live outside the repo, in ~/.gradle/gradle.properties
// (MIG_KEYSTORE, MIG_KEYSTORE_PASSWORD). Keep that keystore: updates must be signed with it.
val keystore = providers.gradleProperty("MIG_KEYSTORE").orNull

android {
    namespace = "io.github.nameisminh.mig"
    compileSdk = 35

    defaultConfig {
        applicationId = "io.github.nameisminh.mig"
        minSdk = 24
        targetSdk = 34
        // from versionName: 0.15.0 -> 1500 (must grow with every release for the update to install)
        versionCode = 2710
        versionName = "0.27.10"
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
