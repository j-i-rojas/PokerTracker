import java.util.Properties
import org.jetbrains.kotlin.gradle.dsl.JvmTarget

plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.android")
    id("rust")
}

val tauriProperties = Properties().apply {
    val propFile = file("tauri.properties")
    if (propFile.exists()) {
        propFile.inputStream().use { load(it) }
    }
}

// The version alone says which app this is: the PRE one has its own ID, name and
// icon, so that it installs beside the stable one.
val appVersion: String = tauriProperties.getProperty("tauri.android.versionName", "1.0")
val pre = "-pre." in appVersion

// The signing key and its password are kept outside the repository. The path of
// the key is relative to this file.
val keyFolder = File(System.getProperty("user.home"), ".config/poker-tracker")
val keyProperties = Properties().apply {
    val propFile = File(keyFolder, "keystore.properties")
    if (propFile.exists()) {
        propFile.inputStream().use { load(it) }
    }
}
val keyFile = keyProperties.getProperty("storeFile")?.let { keyFolder.resolve(it) }
// Only `scripts/release.sh --unsigned` sets it. Then the key isn't used even if it is there.
val unsigned = System.getenv("UNSIGNED_RELEASE") == "yes"
val hasKey = !unsigned && keyFile?.exists() == true

// Only when a release is really built, so that debug builds need no key.
gradle.taskGraph.whenReady {
    val packages = Regex("(package|bundle|sign).*Release(Bundle)?")
    if (!hasKey && !unsigned && allTasks.any { it.project == project && packages.matches(it.name) }) {
        throw GradleException(file("../../../../scripts/no-signing-key.txt").readText())
    }
}

android {
    compileSdk = 37
    namespace = "io.pokertracker.mobile"
    defaultConfig {
        manifestPlaceholders["usesCleartextTraffic"] = "false"
        applicationId = "io.pokertracker.mobile"
        if (pre) applicationIdSuffix = ".pre"
        manifestPlaceholders["appName"] =
            if (pre) "@string/app_name_pre" else "@string/app_name"
        // Under the icon, where launchers cut a long name short.
        manifestPlaceholders["launcherName"] =
            if (pre) "@string/launcher_name_pre" else "@string/app_name"
        manifestPlaceholders["appIcon"] =
            if (pre) "@mipmap/ic_launcher_pre" else "@mipmap/ic_launcher"
        manifestPlaceholders["appRoundIcon"] =
            if (pre) "@mipmap/ic_launcher_pre_round" else "@mipmap/ic_launcher_round"
        // What Google's Cast console calls the TV's page. PRE has its own page.
        buildConfigField("String", "CAST_APP_ID", if (pre) "\"65600B24\"" else "\"B29D1E8A\"")
        minSdk = 24
        targetSdk = 37
        versionCode = tauriProperties.getProperty("tauri.android.versionCode", "1").toInt()
        versionName = appVersion
    }
    signingConfigs {
        if (hasKey) {
            create("release") {
                storeFile = keyFile
                storePassword = keyProperties.getProperty("storePassword")
                keyAlias = keyProperties.getProperty("keyAlias")
                keyPassword = storePassword
            }
        }
    }
    buildTypes {
        getByName("debug") {
            manifestPlaceholders["usesCleartextTraffic"] = "true"
            isDebuggable = true
            isJniDebuggable = true
            isMinifyEnabled = false
            packaging {
                jniLibs.keepDebugSymbols.add("*/arm64-v8a/*.so")
                jniLibs.keepDebugSymbols.add("*/armeabi-v7a/*.so")
                jniLibs.keepDebugSymbols.add("*/x86/*.so")
                jniLibs.keepDebugSymbols.add("*/x86_64/*.so")
            }
        }
        getByName("release") {
            signingConfig = signingConfigs.findByName("release")
            optimization {
               enable = true
            }
            proguardFiles(
                *fileTree(".") {
                  include("**/*.pro")
                  exclude("build/**")
                }.files.toTypedArray()
            )
        }
    }
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_1_8
        targetCompatibility = JavaVersion.VERSION_1_8
    }
    buildFeatures {
        buildConfig = true
    }
}

kotlin {
    compilerOptions {
        jvmTarget = JvmTarget.JVM_1_8
    }
}

rust {
    rootDirRel = "../../../"
}

dependencies {
    implementation("androidx.webkit:webkit:1.14.0")
    implementation("androidx.appcompat:appcompat:1.7.1")
    implementation("androidx.activity:activity-ktx:1.10.1")
    implementation("com.google.android.material:material:1.12.0")
    implementation("androidx.lifecycle:lifecycle-process:2.10.0")
    // Tried on a real TV with this version. Emulators can't cast.
    implementation("com.google.android.gms:play-services-cast-framework:22.1.0")
    implementation("androidx.mediarouter:mediarouter:1.8.1")
}

apply(from = file("tauri.build.gradle.kts"))
