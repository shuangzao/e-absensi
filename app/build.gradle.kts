plugins { alias(libs.plugins.android.application); alias(libs.plugins.kotlin.android); alias(libs.plugins.ksp); alias(libs.plugins.hilt) }
android {
    namespace = "app.nezha.absensi.mobile"
    compileSdk = 35
    defaultConfig {
        applicationId = "app.nezha.absensi.mobile"
        minSdk = 26; targetSdk = 35; versionCode = 43; versionName = "0.2.4"
        // APK universal: satu file untuk HP 32-bit (armeabi-v7a) dan 64-bit.
        ndk { abiFilters += listOf("armeabi-v7a", "arm64-v8a") }
        buildConfigField("String", "API_BASE", "\"https://api-neza-workforce.nurqalam.my.id/\"")
        buildConfigField("String", "UPDATE_URL",
            "\"https://raw.githubusercontent.com/shuangzao/e-absensi/main/update/version.json\"")
        // Web client ID dari Google Cloud Console; diisi lewat secret CI
        // GOOGLE_WEB_CLIENT_ID. Kosong = tombol Google menampilkan pesan jujur.
        buildConfigField("String", "GOOGLE_WEB_CLIENT_ID",
            "\"${System.getenv("GOOGLE_WEB_CLIENT_ID") ?: project.findProperty("GOOGLE_WEB_CLIENT_ID") ?: ""}\"")
        // Firebase FCM dari secret CI; kosong = push mati jujur,
        // aplikasi tetap jalan (lihat PushNotifications).
        listOf("FIREBASE_API_KEY", "FIREBASE_APP_ID",
            "FIREBASE_PROJECT_ID", "FIREBASE_SENDER_ID").forEach { name ->
            buildConfigField("String", name,
                "\"${System.getenv(name) ?: project.findProperty(name) ?: ""}\"")
        }
    }
    signingConfigs {
        create("release") {
            val ksPath = System.getenv("KEYSTORE_PATH")
            if (!ksPath.isNullOrBlank()) {
                storeFile = file(ksPath)
                storePassword = System.getenv("KEYSTORE_PASSWORD")
                keyAlias = System.getenv("KEY_ALIAS") ?: "e-absensi"
                keyPassword = System.getenv("KEY_PASSWORD") ?: System.getenv("KEYSTORE_PASSWORD")
            }
        }
    }
    buildTypes { release {
        // Keystore permanen dari secret CI; fallback debug hanya untuk build lokal.
        signingConfig = if (!System.getenv("KEYSTORE_PATH").isNullOrBlank())
            signingConfigs.getByName("release") else signingConfigs.getByName("debug")
        isMinifyEnabled = true; isShrinkResources = true
        proguardFiles(getDefaultProguardFile("proguard-android-optimize.txt"), "proguard-rules.pro") } }
    compileOptions { sourceCompatibility = JavaVersion.VERSION_17; targetCompatibility = JavaVersion.VERSION_17 }
    kotlinOptions { jvmTarget = "17" }
    buildFeatures { viewBinding = true; buildConfig = true }
    splits { abi { isEnable = false } }
    packaging { resources.excludes += "/META-INF/{AL2.0,LGPL2.1}" }
}
dependencies {
    implementation(libs.androidx.core.ktx); implementation(libs.androidx.appcompat); implementation(libs.material)
    implementation(libs.androidx.fragment.ktx); implementation(libs.androidx.lifecycle.viewmodel.ktx)
    implementation(libs.androidx.lifecycle.runtime.ktx); implementation(libs.kotlinx.coroutines.android)
    implementation(libs.hilt.android); ksp(libs.hilt.compiler)
    implementation(libs.datastore.preferences)
    implementation(libs.retrofit); implementation(libs.retrofit.gson); implementation(libs.okhttp)
    implementation(libs.sentry.android.core); implementation(libs.gson); implementation(libs.androidx.transition)
    implementation(libs.androidx.credentials); implementation(libs.androidx.credentials.play.services)
    implementation(libs.googleid); implementation(libs.androidx.splashscreen)
    implementation(libs.androidx.recyclerview); implementation(libs.androidx.swiperefreshlayout)
    implementation(libs.androidx.camera.core); implementation(libs.androidx.camera.camera2)
    implementation(libs.androidx.camera.lifecycle); implementation(libs.androidx.camera.view)
    implementation(libs.mlkit.face.detection)
    implementation(libs.osmdroid.android); implementation(libs.coil)
    implementation(libs.work.runtime.ktx)
    implementation(platform(libs.firebase.bom))
    implementation(libs.firebase.messaging)
    testImplementation(libs.junit)
}



