plugins {
    id("com.android.application")
    id("rust")
}

android {
    namespace="tv.segra.app"
    compileSdk = 35
    defaultConfig {
        applicationId = "tv.segra.app"
        minSdk = 24
        targetSdk = 35
        versionCode = 1
        versionName = "1.0.0"
    }
    buildTypes {
        getByName("debug") {
            isDebuggable = true
            isJniDebuggable = true
            isMinifyEnabled = false
            packaging { 
            }
        }
        getByName("release") {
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
    buildFeatures {
        buildConfig = true
    }
}

rust {
    rootDirRel = ".."
}

dependencies { 
}
