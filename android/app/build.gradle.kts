plugins {
  alias(libs.plugins.android.application)
  alias(libs.plugins.compose.compiler)
  alias(libs.plugins.kotlin.serialization)
}

val unifiedVersion: String = run {
  val cargoToml = rootProject.file("../Cargo.toml")
  if (cargoToml.exists()) {
    Regex("""(?m)^version\s*=\s*"([^"]+)"""")
      .find(cargoToml.readText())
      ?.groupValues?.getOrNull(1)
      ?.trim()
      ?.takeIf { it.isNotEmpty() }
      ?: "2.12.0"
  } else {
    "2.12.0"
  }
}

val unifiedVersionCode: Int = run {
  val parts = unifiedVersion.split(".")
  val maj = parts.getOrNull(0)?.takeWhile { it.isDigit() }?.toIntOrNull() ?: 2
  val min = parts.getOrNull(1)?.takeWhile { it.isDigit() }?.toIntOrNull() ?: 12
  val pat = parts.getOrNull(2)?.takeWhile { it.isDigit() }?.toIntOrNull() ?: 0
  maj * 10000 + min * 100 + pat
}

android {
  namespace = "com.crbrowser.mobile"
  compileSdk = 36

  defaultConfig {
    applicationId = "com.crbrowser.mobile"
    minSdk = 26
    targetSdk = 36
    versionCode = unifiedVersionCode
    versionName = unifiedVersion
  }

  buildTypes {
    release {
      isMinifyEnabled = true
      isShrinkResources = true
      signingConfig = signingConfigs.getByName("debug")
      proguardFiles(getDefaultProguardFile("proguard-android-optimize.txt"), "proguard-rules.pro")
    }
  }
  compileOptions {
    sourceCompatibility = JavaVersion.VERSION_17
    targetCompatibility = JavaVersion.VERSION_17
  }
  buildFeatures {
    compose = true
    aidl = false
    buildConfig = true
    shaders = false
  }

  packaging {
    resources {
      excludes += "/META-INF/{AL2.0,LGPL2.1}"
    }
  }
}

kotlin {
  jvmToolchain(17)
}

dependencies {
  val composeBom = platform(libs.androidx.compose.bom)
  implementation(composeBom)
  androidTestImplementation(composeBom)

  // Core Android
  implementation(libs.androidx.core.ktx)
  implementation(libs.androidx.lifecycle.runtime.ktx)
  implementation(libs.androidx.activity.compose)
  implementation(libs.androidx.lifecycle.runtime.compose)
  implementation(libs.androidx.lifecycle.viewmodel.compose)

  // WebView compat (Algorithmic Darkening, SafeBrowsing, etc.)
  implementation(libs.androidx.webkit)

  // Coroutines & JSON Serialization
  implementation(libs.kotlinx.coroutines.android)
  implementation(libs.kotlinx.serialization.json)

  // Jetpack Compose + Material3 + Vector Icons
  implementation(libs.androidx.compose.ui)
  implementation(libs.androidx.compose.ui.tooling.preview)
  implementation(libs.androidx.compose.material3)
  implementation(libs.androidx.compose.material.icons.extended)

  debugImplementation(libs.androidx.compose.ui.tooling)
  debugImplementation(libs.androidx.compose.ui.test.manifest)

  // Unit tests
  testImplementation(libs.junit)
  testImplementation(libs.kotlinx.coroutines.test)

  // Instrumented tests
  androidTestImplementation(libs.androidx.compose.ui.test.junit4)
  androidTestImplementation(libs.androidx.test.core)
  androidTestImplementation(libs.androidx.test.ext.junit)
  androidTestImplementation(libs.androidx.test.runner)
  androidTestImplementation(libs.androidx.test.espresso.core)
}
